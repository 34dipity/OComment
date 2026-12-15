//! Guards that read this crate's own source text.

use std::{collections::BTreeSet, fs, path::PathBuf};

const SOURCES: &[(&str, &str)] = &[
    ("advice.rs", include_str!("../src/advice.rs")),
    ("atomic.rs", include_str!("../src/atomic.rs")),
    ("cli.rs", include_str!("../src/cli.rs")),
    ("config.rs", include_str!("../src/config.rs")),
    ("coverage.rs", include_str!("../src/coverage.rs")),
    ("deadline.rs", include_str!("../src/deadline.rs")),
    ("files.rs", include_str!("../src/files.rs")),
    ("generated.rs", include_str!("../src/generated.rs")),
    ("git.rs", include_str!("../src/git.rs")),
    ("hook.rs", include_str!("../src/hook.rs")),
    ("interactive.rs", include_str!("../src/interactive.rs")),
    ("lsp.rs", include_str!("../src/lsp.rs")),
    ("main.rs", include_str!("../src/main.rs")),
    ("output.rs", include_str!("../src/output.rs")),
    ("plugin.rs", include_str!("../src/plugin.rs")),
    (
        "plugin_fixture.rs",
        include_str!("../src/plugin_fixture.rs"),
    ),
    ("ratchet.rs", include_str!("../src/ratchet.rs")),
    ("selftest.rs", include_str!("../src/selftest.rs")),
    ("tags.rs", include_str!("../src/tags.rs")),
    ("trace.rs", include_str!("../src/trace.rs")),
    ("values.rs", include_str!("../src/values.rs")),
];

const STDOUT_HANDLES: [&str; 2] = ["stdout", "output"];

const MACROS: [&str; 2] = ["write!(", "writeln!("];

const METHOD: &str = ".write_all(";

const WRAPPER: &str = "wrote(";

struct StdoutWrite {
    line: usize,
    wrapped: bool,
}

#[test]
fn every_write_to_standard_output_goes_through_wrote() {
    let mut wrapped = 0;
    let mut bare = Vec::new();
    for &(name, source) in SOURCES {
        for call in stdout_writes(source) {
            if call.wrapped {
                wrapped += 1;
            } else {
                bare.push(format!("src/{name}:{}", call.line));
            }
        }
    }
    assert!(
        bare.is_empty(),
        "these writes to standard output bypass `output::wrote`, so a reader \
         that closed the pipe would surface as an unrecognizable I/O failure: \
         {bare:?}"
    );
    assert!(
        wrapped >= 30,
        "the guard recognized only {wrapped} writes to standard output, far \
         fewer than the crate makes; the naming convention it reads must have \
         changed, and the guard with it"
    );
}

#[test]
fn standard_output_is_locked_in_exactly_one_place() {
    let mut offenders = Vec::new();
    for &(name, source) in SOURCES {
        if name == "output.rs" {
            continue;
        }
        for (at, _) in source.match_indices("stdout()") {
            let rest = &source[at + "stdout()".len()..];
            if [".lock()", ".write", ".flush"]
                .iter()
                .any(|call| rest.starts_with(call))
            {
                offenders.push(format!("src/{name}:{}", line_of(source, at)));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "standard output is written through a handle made outside \
         `output::stdout`, where the pipe guard cannot see it: {offenders:?}"
    );
}

#[test]
fn the_guard_reads_every_source() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut on_disk = BTreeSet::new();
    let mut pending = vec![(String::new(), root)];
    while let Some((prefix, directory)) = pending.pop() {
        for entry in fs::read_dir(&directory).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_str().unwrap().to_owned();
            let name = format!("{prefix}{name}");
            if entry.file_type().unwrap().is_dir() {
                if name == "runtime" {
                    continue;
                }
                pending.push((format!("{name}/"), entry.path()));
            } else if name.ends_with(".rs") {
                on_disk.insert(name);
            }
        }
    }
    let scanned: BTreeSet<String> = SOURCES.iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(
        scanned, on_disk,
        "the source list this file scans is not the source list on disk"
    );
}

#[test]
fn rust_sources_do_not_suppress_lints() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let mut pending = vec![root.clone()];
    let mut offenders = Vec::new();
    const SUPPRESSION_ALLOWED: [&str; 1] = ["src/runtime/mod.rs"];
    let excused_file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(SUPPRESSION_ALLOWED[0]);
    let excused_source = fs::read_to_string(&excused_file).unwrap();
    assert!(
        excused_source.contains(concat!("#![", "expect(")),
        "{} is excused from the suppression rule but does not use `expect`, \
         so nothing will say when the suppression stops being needed",
        SUPPRESSION_ALLOWED[0]
    );
    assert!(
        !excused_source.contains(concat!("#![", "allow(")),
        "{} uses `allow` where the exception requires `expect`",
        SUPPRESSION_ALLOWED[0]
    );
    let markers = [
        concat!("#[", "allow("),
        concat!("#![", "allow("),
        concat!("#[", "expect("),
        concat!("#![", "expect("),
    ];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                if entry.file_name() != "target" {
                    pending.push(path);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = fs::read_to_string(&path).unwrap();
                for (index, line) in source.lines().enumerate() {
                    let compact: String = line
                        .chars()
                        .filter(|character| !character.is_whitespace())
                        .collect();
                    let relative = path
                        .strip_prefix(&root)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    let excused = SUPPRESSION_ALLOWED
                        .iter()
                        .any(|allowed| relative.ends_with(allowed));
                    if !excused && markers.iter().any(|marker| compact.contains(marker)) {
                        offenders.push(format!(
                            "{}:{}",
                            path.strip_prefix(&root).unwrap().display(),
                            index + 1
                        ));
                    }
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "Rust lint suppressions must be fixed before release: {offenders:?}"
    );
}

fn stdout_writes(source: &str) -> Vec<StdoutWrite> {
    let mut writes = Vec::new();
    for marker in MACROS {
        for (at, _) in source.match_indices(marker) {
            let target = handle(first_argument(&source[at + marker.len()..]));
            if STDOUT_HANDLES.contains(&target) {
                writes.push(StdoutWrite {
                    line: line_of(source, at),
                    wrapped: wraps(&source[..at]),
                });
            }
        }
    }
    for (at, _) in source.match_indices(METHOD) {
        let receiver = identifier_before(source, at);
        if STDOUT_HANDLES.contains(&receiver) {
            writes.push(StdoutWrite {
                line: line_of(source, at),
                wrapped: wraps(&source[..at - receiver.len()]),
            });
        }
    }
    writes
}

fn wraps(prefix: &str) -> bool {
    prefix.trim_end().ends_with(WRAPPER)
}

fn line_of(source: &str, at: usize) -> usize {
    source[..at].matches('\n').count() + 1
}

fn first_argument(rest: &str) -> &str {
    let end = rest.find([',', ')']).unwrap_or(rest.len());
    rest[..end].trim()
}

fn handle(target: &str) -> &str {
    let target = target.trim_start_matches('&').trim_start();
    target.strip_prefix("mut ").unwrap_or(target).trim()
}

fn identifier_before(source: &str, at: usize) -> &str {
    let start = source[..at]
        .char_indices()
        .rev()
        .take_while(|(_, character)| character.is_ascii_alphanumeric() || *character == '_')
        .last()
        .map_or(at, |(index, _)| index);
    &source[start..at]
}

#[test]
fn a_caller_cannot_ask_whether_the_run_is_quiet() {
    let output = SOURCES
        .iter()
        .find(|(name, _)| *name == "output.rs")
        .map(|(_, source)| *source)
        .expect("output.rs is in the source list");
    let declaration = output
        .lines()
        .position(|line| line.starts_with("pub struct Verbosity("))
        .expect("Verbosity is a newtype around a private level");
    let derive = output
        .lines()
        .nth(declaration.saturating_sub(1))
        .unwrap_or_default();
    assert!(
        !derive.contains("PartialEq"),
        "`Verbosity` derives PartialEq, so a caller can compare one against \
         another and decide for itself whether to speak. Suppression belongs \
         to `note`: give it a `Detail` instead. The derive line is: {derive}"
    );
    assert!(
        output.contains("enum Level {"),
        "the levels are no longer private, so a caller can match on one"
    );
    assert!(
        !output.contains("pub enum Level {"),
        "the levels were made public, which puts the decision back in reach"
    );
}

#[test]
fn the_embedded_list_is_every_source_file_in_the_crate() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let on_disk: BTreeSet<String> = fs::read_dir(&directory)
        .expect("the crate has a src directory")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| path.extension().is_some_and(|value| value == "rs"))
        .map(|path| {
            path.file_name()
                .expect("a file with an extension has a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let listed: BTreeSet<String> = SOURCES.iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(
        listed, on_disk,
        "`SOURCES` and `src/` disagree, so some module is outside every guard \
         in this file"
    );
}

#[test]
fn the_command_line_is_read_as_bytes() {
    let offenders: Vec<&str> = SOURCES
        .iter()
        .filter(|(_, text)| text.contains("env::args()"))
        .map(|(name, _)| *name)
        .collect();
    assert!(
        offenders.is_empty(),
        "these read the command line with `env::args()`, which panics on an \
         argument that is not UTF-8; `env::args_os()` and a lossy read answer \
         the same question without it: {offenders:?}"
    );
}

#[test]
fn what_was_skipped_is_never_counted_as_scanned() {
    const ADDITION: &str = "files.len() + skipped.len()";
    let mut offenders = Vec::new();
    for &(name, source) in SOURCES {
        for (number, line) in source.lines().enumerate() {
            if line.contains(ADDITION) && !line.contains("fn scanned_clause") {
                offenders.push(format!("{name}:{}: {}", number + 1, line.trim()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "these add the skipped files into a count of what was scanned; \
         `output::scanned_clause` is the one place that may put the two \
         numbers together, and it names the result:\n  {}",
        offenders.join("\n  ")
    );
}
