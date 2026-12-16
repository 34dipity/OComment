use super::Sandbox;
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::collections::BTreeSet;

const VERSION: &str = "27.1.0";

struct Group {
    name: &'static str,
    package: &'static str,
    files: &'static [&'static str],
    functions: &'static [&'static str],
    targets: &'static [&'static str],
    tests: &'static [&'static str],
}

const GROUPS: &[Group] = &[
    Group {
        name: "edits",
        package: "ocomment-core",
        files: &["edits.rs"],
        functions: &[
            "apply_edits",
            "apply_batch",
            "validate_span",
            "SourceMap::from_edits",
            "SourceMap::original_to_output",
            "SourceMap::output_to_original",
            "ByteSpan::contains",
        ],
        targets: &["--lib", "--test=edit_contract", "--test=spec_fixtures"],
        tests: &[
            "transform::tests",
            "adjacent_edits",
            "exact_tail",
            "invalid_batches",
            "every_recorded_expectation_still_holds",
        ],
    },
    Group {
        name: "protection",
        package: "ocomment-core",
        files: &["types.rs", "scanner.rs", "haskell.rs", "haskell_rules.rs"],
        functions: &[
            "ascii_symbol",
            "opens_comment",
            "Policy::keeps",
            "protected_reason",
            "directive",
            "script_directive",
            "line_marker",
            "guards_line_splice",
            "haddock",
        ],
        targets: &["--test=explain", "--test=names", "--test=spec_fixtures"],
        tests: &[],
    },
    Group {
        name: "Haskell options and line boundaries",
        package: "ocomment-core",
        files: &["haskell.rs"],
        functions: &[
            "LineEnding::end",
            "Scanner<'_>::check_spliced_lines",
            "splice_padding",
            "ghc_flag_takes_argument",
            "read_extensions",
        ],
        targets: &["--test=explain", "--test=names", "--test=spec_fixtures"],
        tests: &[],
    },
    Group {
        name: "proof language line boundaries",
        package: "ocomment-core",
        files: &["scanner.rs"],
        functions: &["lf_line_end", "agda_line_end", "non_ascii_line_break_width"],
        targets: &["--lib"],
        tests: &["proof_line_end"],
    },
    Group {
        name: "incremental scanning",
        package: "ocomment-core",
        files: &["incremental.rs"],
        functions: &["IncrementalDocument::apply_changes", "shift_tail_span"],
        targets: &["--lib", "--test=edit_contract"],
        tests: &["incremental::tests", "invalid_batches"],
    },
    Group {
        name: "writeback",
        package: "ocomment",
        files: &["git.rs", "atomic.rs"],
        functions: &[
            "apply_transaction",
            "commit_one",
            "rollback",
            "fix_index",
            "map_edits_uniquely",
        ],
        targets: &["--bins", "--test=cli"],
        tests: super::GIT_FILTERS,
    },
];

#[derive(Deserialize)]
struct Mutation {
    name: String,
    function: Function,
}

#[derive(Deserialize)]
struct Function {
    function_name: String,
}

#[derive(Deserialize)]
struct Report {
    cargo_mutants_version: String,
    end_time: String,
    total_mutants: usize,
    caught: usize,
    missed: usize,
    timeout: usize,
    unviable: usize,
    success: usize,
    outcomes: Vec<Outcome>,
}

#[derive(Deserialize)]
struct Outcome {
    scenario: Scenario,
    summary: String,
}

#[derive(Deserialize)]
enum Scenario {
    Baseline,
    Mutant { name: String },
}

fn validate(functions: &[&str], plan: &[u8], report: &[u8]) -> Result<usize> {
    let plan: Vec<Mutation> = serde_json::from_slice(plan)?;
    let report: Report = serde_json::from_slice(report)?;
    let count = plan.len();
    let names: BTreeSet<_> = plan.iter().map(|mutation| mutation.name.as_str()).collect();
    let selected: BTreeSet<_> = plan
        .iter()
        .map(|item| item.function.function_name.as_str())
        .collect();
    ensure!(
        count > 0 && names.len() == count && selected == functions.iter().copied().collect(),
        "mutation selection changed or omitted a function"
    );
    ensure!(
        report.cargo_mutants_version == VERSION
            && !report.end_time.is_empty()
            && report.total_mutants == count
            && report.caught == count
            && [
                report.missed,
                report.timeout,
                report.unviable,
                report.success
            ] == [0; 4],
        "incomplete mutation run, caught {} of {count}",
        report.caught
    );
    let mut baseline = false;
    let mut caught = BTreeSet::new();
    for outcome in &report.outcomes {
        match &outcome.scenario {
            Scenario::Baseline => {
                ensure!(
                    !baseline && outcome.summary == "Success",
                    "invalid mutation baseline"
                );
                baseline = true;
            }
            Scenario::Mutant { name } => ensure!(
                outcome.summary == "CaughtMutant" && caught.insert(name.as_str()),
                "unexpected or repeated mutant result for {name}"
            ),
        }
    }
    ensure!(
        baseline && caught == names,
        "missing baseline or mutant result"
    );
    Ok(count)
}

pub(super) fn prepare(sandbox: &Sandbox) -> Result<()> {
    sandbox.prepare(&[
        "cargo",
        "install",
        "--locked",
        "--debug",
        "--version",
        VERSION,
        "cargo-mutants",
    ])
}

pub(super) fn run(sandbox: &Sandbox) -> Result<()> {
    let mut total = 0;
    for group in GROUPS {
        println!("Testing mutations in {}", group.name);
        let filter = format!(" ({})( |$)", group.functions.join("|"));
        let targets = group
            .targets
            .iter()
            .map(|arg| format!("--cargo-arg={arg}"))
            .collect::<Vec<_>>();
        let mut args = vec![
            "cargo",
            "mutants",
            "--dir",
            "rust",
            "--in-place",
            "--no-shuffle",
            "--build-timeout",
            "150",
            "--timeout",
            "90",
            "-p",
            group.package,
            "--re",
            &filter,
            "--cargo-arg=--locked",
        ];
        for file in group.files {
            args.extend(["-f", file]);
        }
        args.extend(targets.iter().map(String::as_str));
        args.extend(["--", "--"]);
        args.extend_from_slice(group.tests);
        sandbox.check(&args)?;
        let plan = sandbox.read("rust/mutants.out/mutants.json")?;
        let outcomes = sandbox.read("rust/mutants.out/outcomes.json")?;
        total += validate(group.functions, &plan, &outcomes)?;
    }
    println!("Caught all {total} selected mutants");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mutation_checks_include_the_line_boundaries_used_by_proof_scanners() {
        for name in ["lf_line_end", "agda_line_end", "non_ascii_line_break_width"] {
            assert!(
                GROUPS.iter().any(|group| group.package == "ocomment-core"
                    && group.files.contains(&"scanner.rs")
                    && group.functions.contains(&name)),
                "no mutation coverage for {name}"
            );
        }
    }

    #[test]
    fn a_mutation_run_requires_the_baseline_and_every_selected_mutant() {
        let plan = json!([{"name":"a","function":{"function_name":"edit"}}]);
        let good = json!({
            "cargo_mutants_version": VERSION, "total_mutants":1, "caught":1,
            "unviable":0,"missed":0,"timeout":0,"success":0,
            "end_time":"2026-01-01T00:00:00Z",
            "outcomes":[
                {"scenario":"Baseline","summary":"Success"},
                {"scenario":{"Mutant":{"name":"a"}},"summary":"CaughtMutant"}
            ]
        });
        let check = |planned: &serde_json::Value, report: &serde_json::Value| {
            validate(
                &["edit"],
                planned.to_string().as_bytes(),
                report.to_string().as_bytes(),
            )
            .is_ok()
        };
        assert!(check(&plan, &good));
        assert!(!check(&json!([]), &good));
        assert!(!check(&json!([plan[0], plan[0]]), &good));
        let mut changed = plan.clone();
        changed[0]["function"]["function_name"] = json!("other");
        assert!(!check(&changed, &good));
        for field in ["missed", "timeout", "unviable", "success"] {
            let mut bad = good.clone();
            bad[field] = json!(1);
            assert!(!check(&plan, &bad));
        }
        for (path, value) in [
            ("/caught", json!(0)),
            ("/total_mutants", json!(2)),
            ("/end_time", json!(null)),
            ("/cargo_mutants_version", json!("unknown")),
            ("/outcomes/0/summary", json!("Failure")),
            ("/outcomes/1/scenario/Mutant/name", json!("other")),
            ("/outcomes/1/summary", json!("MissedMutant")),
            ("/outcomes", json!([good["outcomes"][1]])),
            (
                "/outcomes",
                json!([
                    good["outcomes"][0],
                    good["outcomes"][1],
                    good["outcomes"][1]
                ]),
            ),
        ] {
            let mut bad = good.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(!check(&plan, &bad), "{path}");
        }
    }
}
