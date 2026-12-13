//! Guards that read this crate's own source text.

use std::collections::BTreeSet;

const GENERATOR_SOURCES: [(&str, &str); 2] = [
    ("src/incremental.rs", include_str!("../src/incremental.rs")),
    ("tests/properties.rs", include_str!("properties.rs")),
];

const SOURCE_GENERATORS: [&str; 2] = ["lexical_byte", "lexical_fragment"];

const OFFSET_GENERATORS: [&str; 1] = ["edit_endpoint"];

const POOL_PATHS: [&str; 2] = ["crate::lexical_pool::", "lexical_pool::"];

const POOLS: [&str; 2] = ["BYTES", "TOKENS"];

const NEWLINE_ARM: &str = "Just(b'\\n')";

const MACRO: &str = "prop_oneof!";

const MACRO_BRACKETS: [(char, char); 3] = [('[', ']'), ('(', ')'), ('{', '}')];

#[derive(Debug)]
struct Arm {
    file: &'static str,
    function: String,
    strategy: String,
}

#[test]
fn every_generated_source_byte_comes_from_the_shared_pool() {
    let mut offenders = Vec::new();
    let mut newline_arms = 0;
    let mut pool_arms = 0;
    for arm in source_generator_arms() {
        if arm.strategy == NEWLINE_ARM {
            newline_arms += 1;
            continue;
        }
        if arm.strategy.contains('\'') || arm.strategy.contains('"') {
            offenders.push(format!(
                "{}: `{}` in `{}` spells a literal of its own",
                arm.file, arm.strategy, arm.function
            ));
            continue;
        }
        if draws_from_pool(&arm.strategy) {
            pool_arms += 1;
            continue;
        }
        if arm.strategy.starts_with("any::<") || arm.strategy.starts_with("lexical_byte()") {
            continue;
        }
        offenders.push(format!(
            "{}: `{}` in `{}` draws from neither the pool nor `any`",
            arm.file, arm.strategy, arm.function
        ));
    }
    assert!(
        offenders.is_empty(),
        "these `prop_oneof!` arms build source bytes outside \
         `ocomment_core::lexical_pool`, so the two property suites no longer \
         generate from one alphabet: {offenders:?}"
    );
    assert_eq!(
        newline_arms,
        GENERATOR_SOURCES.len(),
        "each file reweights `\\n` exactly once, and the guard found {newline_arms} such arm(s)"
    );
    assert_eq!(
        pool_arms,
        GENERATOR_SOURCES.len() * POOLS.len(),
        "each file draws from both pools exactly once, and the guard found {pool_arms} such arm(s)"
    );
}

#[test]
fn both_files_draw_from_both_pools() {
    for (file, source) in GENERATOR_SOURCES {
        for pool in POOLS {
            assert!(
                POOL_PATHS
                    .iter()
                    .any(|path| source.contains(&format!("{path}{pool}"))),
                "{file} never names `lexical_pool::{pool}`"
            );
        }
    }
}

#[test]
fn the_guard_reads_every_prop_oneof() {
    let allowed: BTreeSet<&str> = SOURCE_GENERATORS
        .into_iter()
        .chain(OFFSET_GENERATORS)
        .collect();
    let mut found = 0;
    for (file, source) in GENERATOR_SOURCES {
        for at in macro_sites(source) {
            let function = enclosing_function(source, at);
            assert!(
                allowed.contains(function.as_str()),
                "{file}: `prop_oneof!` in `{function}`, which this guard does not read"
            );
            found += 1;
        }
    }
    assert!(
        found >= GENERATOR_SOURCES.len() * SOURCE_GENERATORS.len(),
        "only {found} `prop_oneof!` site(s) were found, fewer than the two generators \
         each of the two files declares"
    );
}

fn macro_sites(source: &str) -> Vec<usize> {
    source
        .match_indices(MACRO)
        .filter(|(at, _)| {
            source[at + MACRO.len()..]
                .trim_start()
                .starts_with(is_macro_opener)
        })
        .map(|(at, _)| at)
        .collect()
}

fn is_macro_opener(character: char) -> bool {
    MACRO_BRACKETS
        .iter()
        .any(|(opener, _)| *opener == character)
}

fn bracket_depth(character: char) -> i32 {
    if is_macro_opener(character) {
        1
    } else if MACRO_BRACKETS
        .iter()
        .any(|(_, closer)| *closer == character)
    {
        -1
    } else {
        0
    }
}

#[test]
fn the_guard_reads_every_bracket_a_prop_oneof_may_be_written_with() {
    for (opener, closer) in [('[', ']'), ('(', ')'), ('{', '}')] {
        let sample = format!(
            "fn forked() -> impl Strategy<Value = u8> {{\n    \
             prop_oneof!{opener}\n        1 => Just(b'%'),\n        \
             2 => any::<u8>(),\n    {closer}\n}}\n"
        );
        let sites = macro_sites(&sample);
        assert_eq!(
            sites,
            vec![sample.find(MACRO).expect("the sample invokes the macro")],
            "`prop_oneof!{opener}` was not read as an invocation"
        );
        assert_eq!(enclosing_function(&sample, sites[0]), "forked");
        assert_eq!(
            arm_strategies(&sample, sites[0]),
            vec!["Just(b'%')", "any::<u8>()"],
            "`prop_oneof!{opener}` arms were not read"
        );
    }
    assert!(macro_sites("/// A pool length as a `prop_oneof!` weight.\n").is_empty());
}

fn source_generator_arms() -> Vec<Arm> {
    let mut arms = Vec::new();
    for (file, source) in GENERATOR_SOURCES {
        for at in macro_sites(source) {
            let function = enclosing_function(source, at);
            if !SOURCE_GENERATORS.contains(&function.as_str()) {
                continue;
            }
            for strategy in arm_strategies(source, at) {
                arms.push(Arm {
                    file,
                    function: function.clone(),
                    strategy,
                });
            }
        }
    }
    assert!(!arms.is_empty(), "no `prop_oneof!` arm was read at all");
    arms
}

fn draws_from_pool(strategy: &str) -> bool {
    POOL_PATHS.iter().any(|path| {
        POOLS
            .iter()
            .any(|pool| strategy.starts_with(&format!("select({path}{pool})")))
    })
}

fn enclosing_function(source: &str, at: usize) -> String {
    let mut name = String::new();
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        if offset > at {
            break;
        }
        if let Some(rest) = line.trim_start().strip_prefix("fn ") {
            name = rest
                .split(['(', '<'])
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
        }
        offset += line.len();
    }
    name
}

fn arm_strategies(source: &str, at: usize) -> Vec<String> {
    let open = at
        + source[at..]
            .find(is_macro_opener)
            .expect("`prop_oneof!` is written with a bracket");
    let mut depth = 0;
    let mut end = open;
    for (index, character) in source[open..].char_indices() {
        depth += bracket_depth(character);
        if depth == 0 && bracket_depth(character) < 0 {
            end = open + index;
            break;
        }
    }
    assert!(end > open, "the `prop_oneof!` at {at} is never closed");
    let mut strategies = Vec::new();
    for arm in split_top_level(&source[open + 1..end]) {
        let arm = arm.trim();
        if arm.is_empty() {
            continue;
        }
        let strategy = arm
            .split_once("=>")
            .unwrap_or_else(|| panic!("`{arm}` is not a `weight => strategy` arm"))
            .1;
        strategies.push(collapsed(strategy));
    }
    assert!(!strategies.is_empty(), "the `prop_oneof!` at {at} is empty");
    strategies
}

fn split_top_level(body: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (index, character) in body.char_indices() {
        depth += bracket_depth(character);
        if character == ',' && depth == 0 {
            parts.push(&body[start..index]);
            start = index + 1;
        }
    }
    parts.push(&body[start..]);
    parts
}

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

const ERROR_SOURCES: [(&str, &str); 2] = [
    ("src/scanner.rs", include_str!("../src/scanner.rs")),
    ("src/profile.rs", include_str!("../src/profile.rs")),
];

const CODE_MARKERS: [&str; 2] = ["self.error(", "code: "];

fn codes_raised() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (_, text) in ERROR_SOURCES {
        for marker in CODE_MARKERS {
            let mut rest = text;
            while let Some(at) = rest.find(marker) {
                rest = &rest[at + marker.len()..];
                let Some(open) = rest.find('"') else { break };
                if rest[..open].matches('\n').count() > 1 {
                    continue;
                }
                let literal = &rest[open + 1..];
                let Some(close) = literal.find('"') else {
                    break;
                };
                found.insert(literal[..close].to_owned());
            }
        }
    }
    found
}

#[test]
fn error_codes_are_all_classified() {
    let raised = codes_raised();
    let classified: BTreeSet<String> = ocomment_core::ERROR_CODES
        .iter()
        .map(|&(code, _)| code.to_owned())
        .collect();
    let unclassified: Vec<_> = raised.difference(&classified).collect();
    assert!(
        unclassified.is_empty(),
        "these errors are raised but `ERROR_CODES` does not say how far their damage \
         reaches, so `--force-invalid` would decline to edit anything after them \
         without anyone having decided that: {unclassified:?}"
    );
    let unraised: Vec<_> = classified.difference(&raised).collect();
    assert!(
        unraised.is_empty(),
        "`ERROR_CODES` classifies errors no scanner raises: {unraised:?}"
    );
}

#[test]
fn the_severities_are_declared_most_severe_first() {
    use ocomment_core::Severity;
    let mut sorted = Severity::ALL;
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        Severity::ALL,
        "`ALL` and the derived ordering disagree about which severity is worse"
    );
    assert!(Severity::Error.is_failure());
    for severity in Severity::ALL.into_iter().filter(|s| *s != Severity::Error) {
        assert!(
            !severity.is_failure(),
            "{severity} is not an error and was read as one"
        );
    }
}

#[test]
fn a_severity_is_asked_about_rather_than_named() {
    let offenders: Vec<&str> = ERROR_SOURCES
        .iter()
        .filter(|(_, text)| text.contains("== Severity::") || text.contains("!= Severity::"))
        .map(|(name, _)| *name)
        .collect();
    assert!(
        offenders.is_empty(),
        "these compare a severity by name; `is_failure()` asks the question \
         they mean, in one place: {offenders:?}"
    );
}
