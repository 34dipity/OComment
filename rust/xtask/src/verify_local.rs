mod mutations;

use anyhow::{Context, Result, bail, ensure};
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use std::{
    ffi::OsStr,
    fs,
    io::Write,
    path::{Component, Path},
    process::{Command, Output},
};

const RUST: &str =
    "rust:1.99.1-bookworm@sha256:e6f2cff35d0f309acf8433b4f05878ed77092602c5065cc81801177da0bb3a9c";
const KANI: &str =
    "rust:1.99.1-trixie@sha256:8a4e90c7946b74626488b1446f712c0fe0ed1a596cbd3d871684bc9c5433ae07";
const GHC: &str =
    "haskell:9.14.1@sha256:e3770f8543907dba34cde285d487f9967c2c59cc54427d9d6ba32d827fa55263";
const FUZZ_NIGHTLY: &str = "nightly-2026-08-21";
const GIT_FILTERS: &[&str] = &[
    "atomic::tests",
    "git::tests",
    "staged_",
    "_staged",
    "_git_index",
];

struct Suite {
    name: &'static str,
    image: &'static str,
    prepare: Option<fn(&Sandbox) -> Result<()>>,
    run: fn(&Sandbox) -> Result<()>,
}

const SUITES: &[Suite] = &[
    Suite {
        name: "ghc",
        image: RUST,
        prepare: None,
        run: Sandbox::ghc,
    },
    Suite {
        name: "properties",
        image: RUST,
        prepare: None,
        run: Sandbox::properties,
    },
    Suite {
        name: "git",
        image: RUST,
        prepare: None,
        run: Sandbox::git,
    },
    Suite {
        name: "fuzz",
        image: RUST,
        prepare: Some(Sandbox::prepare_fuzz),
        run: Sandbox::fuzz,
    },
    Suite {
        name: "mutants",
        image: RUST,
        prepare: Some(mutations::prepare),
        run: mutations::run,
    },
    Suite {
        name: "proofs",
        image: KANI,
        prepare: Some(Sandbox::prepare_proofs),
        run: Sandbox::proofs,
    },
];

fn selection(args: &[String]) -> Result<&'static [Suite]> {
    match args {
        [] => Ok(SUITES),
        [name] => SUITES
            .iter()
            .find(|suite| suite.name == name)
            .map(std::slice::from_ref)
            .with_context(|| format!("unknown verification suite {name:?}\n{}", super::USAGE)),
        _ => bail!("select one suite or omit the suite to run all checks"),
    }
}

fn capture(command: &mut Command) -> Result<Output> {
    let output = command
        .output()
        .with_context(|| format!("start {command:?}"))?;
    ensure!(
        output.status.success(),
        "{command:?} failed with {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output)
}

fn tracked_file(root: &Dir, path: &Path) -> Result<fs::File> {
    let mut parts = path.components();
    let Some(Component::Normal(name)) = parts.next_back() else {
        bail!("missing file name");
    };
    let mut parent = root.try_clone()?;
    for part in parts {
        let Component::Normal(directory) = part else {
            bail!("expected a relative path");
        };
        parent = parent.open_dir_nofollow(directory)?;
    }
    ensure!(
        parent.symlink_metadata(name)?.is_file(),
        "expected a regular file"
    );
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let source = parent.open_with(name, &options)?.into_std();
    ensure!(source.metadata()?.is_file(), "expected a regular file");
    Ok(source)
}

fn snapshot(root: &Path, destination: &Path) -> Result<()> {
    let mut git = Command::new("git");
    for key in super::GIT_REPOSITORY_ENVIRONMENT {
        git.env_remove(key);
    }
    let files = capture(git.current_dir(root).args(["ls-files", "--cached", "-z"]))?;
    let paths = std::str::from_utf8(&files.stdout)?.split_terminator('\0');
    ensure!(!files.stdout.is_empty(), "no tracked sources");
    let root = Dir::open_ambient_dir(root, cap_std::ambient_authority())?;
    for name in paths {
        let path = Path::new(name);
        let mut source = tracked_file(&root, path).with_context(|| format!("open {name}"))?;
        let copy = destination.join(path);
        fs::create_dir_all(copy.parent().context("path has no parent")?)?;
        let mut output = fs::File::create_new(copy)?;
        std::io::copy(&mut source, &mut output).with_context(|| format!("snapshot {name}"))?;
        output.set_permissions(source.metadata()?.permissions())?;
    }
    Ok(())
}

const VOLUME_LABEL: &str = "io.github.p4suta.ocomment.verify-local";

struct Volume(String);

impl Volume {
    fn create_command(run: &str) -> Command {
        let mut command = Command::new("docker");
        command.args([
            "volume",
            "create",
            "--label",
            &format!("{VOLUME_LABEL}={run}"),
        ]);
        command
    }

    fn new(run: &str) -> Result<Self> {
        let result = capture(&mut Self::create_command(run))?;
        let id = std::str::from_utf8(&result.stdout)?.trim();
        ensure!(
            id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "unexpected volume name"
        );
        Ok(Self(id.to_owned()))
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        if let Err(error) = capture(Command::new("docker").args(["volume", "rm", &self.0])) {
            eprintln!("Could not remove verification volume {}: {error:#}", self.0);
        }
    }
}

fn container(image: &str, network: bool) -> Vec<&'static str> {
    let mut args = vec![
        "run",
        "--rm",
        "--cpus",
        "2",
        "--memory",
        "2048m",
        "--memory-swap",
        "2048m",
        "--pids-limit",
        "256",
    ];
    if image == KANI {
        args.extend(["--platform", "linux/amd64"]);
    }
    if !network {
        args.extend(["--network", "none", "-e", "CARGO_NET_OFFLINE=true"]);
    }
    args
}

struct Sandbox {
    image: &'static str,
    home: Volume,
    rustup: Volume,
}

impl Sandbox {
    fn new(image: &'static str, source: &Path) -> Result<Self> {
        let run = source
            .file_name()
            .and_then(OsStr::to_str)
            .context("missing verification run name")?;
        println!("Using verification volumes with label {VOLUME_LABEL}={run}");
        let sandbox = Self {
            image,
            home: Volume::new(run)?,
            rustup: Volume::new(run)?,
        };
        let mount = format!(
            "type=bind,source={},target=/snapshot,readonly",
            source.display()
        );
        sandbox.execute(
            image,
            false,
            &["--mount", &mount],
            &["cp", "-a", "/snapshot/.", "."],
        )?;
        sandbox.prepare(&["rustup", "set", "auto-self-update", "disable"])?;
        sandbox.prepare(&[
            "cargo",
            "fetch",
            "--locked",
            "--manifest-path",
            "rust/Cargo.toml",
        ])?;
        Ok(sandbox)
    }

    fn command(&self, image: &str, network: bool, options: &[&str]) -> Command {
        let mut docker = Command::new("docker");
        docker
            .args(container(image, network))
            .arg("--volume")
            .arg(format!("{}:/root", self.home.0))
            .args(["--workdir", "/root/src"]);
        if image != GHC {
            docker
                .arg("--volume")
                .arg(format!("{}:/usr/local/rustup", self.rustup.0))
                .args([
                    "-e",
                    "CARGO_HOME=/root/.cargo",
                    "-e",
                    "PATH=/root/.cargo/bin:/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin",
                    "-e",
                    "CARGO_BUILD_JOBS=2",
                    "-e",
                    "CARGO_PROFILE_DEV_DEBUG=0",
                    "-e",
                    "CARGO_PROFILE_TEST_DEBUG=0",
                    "-e",
                    "RUST_TEST_THREADS=2",
                ]);
        }
        docker
            .args(options)
            .args([image, "timeout", "-s", "KILL", "900s"]);
        docker
    }

    fn execute(&self, image: &str, network: bool, options: &[&str], args: &[&str]) -> Result<()> {
        let status = self.command(image, network, options).args(args).status()?;
        ensure!(status.success(), "{args:?} failed with {status}");
        Ok(())
    }

    fn prepare(&self, args: &[&str]) -> Result<()> {
        self.execute(self.image, true, &[], args)
    }

    fn check(&self, args: &[&str]) -> Result<()> {
        self.execute(self.image, false, &[], args)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>> {
        Ok(capture(
            self.command(self.image, false, &[])
                .args(["head", "-c", "67108864", path]),
        )?
        .stdout)
    }

    fn tests(&self, args: &[&str], required: &[&str]) -> Result<()> {
        let output = capture(
            self.command(RUST, false, &["-e", "PROPTEST_CASES=5000"])
                .args(args),
        )?;
        test_results(std::str::from_utf8(&output.stdout)?, required)
    }

    fn prepare_proofs(&self) -> Result<()> {
        let version = super::proofs::verifier_version(&self.read(super::proofs::TOOL_CONFIG)?)?;
        self.prepare(&["rustup", "component", "add", "rustfmt"])?;
        self.prepare(&[
            "cargo",
            "install",
            "--locked",
            "--version",
            &version,
            "kani-verifier",
        ])?;
        self.prepare(&["cargo", "kani", "setup"])
    }

    fn proofs(&self) -> Result<()> {
        self.check(&[
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            "rust/Cargo.toml",
            "-p",
            "xtask",
        ])?;
        self.check(&["rust/target/debug/xtask", "proofs"])
    }

    fn ghc(&self) -> Result<()> {
        self.check(&[
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            "rust/Cargo.toml",
            "-p",
            "ocomment",
        ])?;
        self.execute(
            GHC,
            false,
            &[],
            &[
                "ghc",
                "-v0",
                "-Wall",
                "-Werror",
                "-package",
                "ghc",
                "-outputdir",
                "/root/ghc",
                "-o",
                "/root/verify-ghc",
                "tools/verify_haskell.hs",
            ],
        )?;
        let output = capture(
            self.command(GHC, false, &[])
                .args(["/root/verify-ghc", "rust/target/debug/ocomment"]),
        )?;
        let text = std::str::from_utf8(&output.stdout)?;
        ghc_results(text)?;
        print!("{text}");
        Ok(())
    }

    fn properties(&self) -> Result<()> {
        for pass in 1..=5 {
            println!("Incremental property pass {pass} of 5");
            self.tests(
                &[
                    "cargo",
                    "test",
                    "--manifest-path",
                    "rust/Cargo.toml",
                    "--locked",
                    "-p",
                    "ocomment-core",
                    "--lib",
                    "--test",
                    "properties",
                    "--test",
                    "edit_contract",
                    "--",
                    "incremental",
                    "arbitrary_incremental",
                    "safe_checkpoints",
                    "arbitrary_edits",
                ],
                &[
                    "safe_checkpoints_restart_every_builtin_scan_exactly",
                    "arbitrary_edits_leave_every_builtin_document_equal_to_a_full_scan",
                    "arbitrary_incremental_edits_match_full_scans_for_every_builtin",
                    "arbitrary_edits_keep_the_untouched_bytes_and_both_positions",
                ],
            )?;
        }
        Ok(())
    }

    fn git(&self) -> Result<()> {
        let mut args = vec![
            "cargo",
            "test",
            "--manifest-path",
            "rust/Cargo.toml",
            "--locked",
            "-p",
            "ocomment",
            "--bins",
            "--test",
            "cli",
            "--",
        ];
        args.extend_from_slice(GIT_FILTERS);
        self.tests(
            &args,
            &[
                "rollback_restores_the_batch_and_allows_a_retry",
                "staged_fix_does_not_stage_unrelated_working_tree_changes",
                "staged_haskell_retry_preserves_changes_outside_the_edit_context",
                "a_locked_git_index_says_what_to_do_about_the_lock",
            ],
        )
    }

    fn prepare_fuzz(&self) -> Result<()> {
        let toolchain = format!("+{FUZZ_NIGHTLY}");
        self.prepare(&["rustup", "component", "add", "clippy", "rustfmt"])?;
        self.prepare(&[
            "rustup",
            "toolchain",
            "install",
            FUZZ_NIGHTLY,
            "--profile",
            "minimal",
            "--component",
            "rust-src",
        ])?;
        self.prepare(&[
            "cargo",
            "install",
            "--locked",
            "--debug",
            "--version",
            "0.13.2",
            "cargo-fuzz",
        ])?;
        self.prepare(&[
            "cargo",
            &toolchain,
            "fetch",
            "--locked",
            "--manifest-path",
            "rust/fuzz/Cargo.toml",
        ])
    }

    fn fuzz(&self) -> Result<()> {
        let toolchain = format!("+{FUZZ_NIGHTLY}");
        self.check(&[
            "cargo",
            "fmt",
            "--manifest-path",
            "rust/fuzz/Cargo.toml",
            "--",
            "--check",
        ])?;
        self.check(&[
            "cargo",
            "clippy",
            "--manifest-path",
            "rust/fuzz/Cargo.toml",
            "--locked",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ])?;
        let args = [
            "--fuzz-dir",
            "rust/fuzz",
            "--codegen-units",
            "16",
            "incremental_matches_full",
        ];
        let mut build = vec!["cargo", &toolchain, "fuzz", "build"];
        build.extend(args);
        self.check(&build)?;
        let output = capture(
            self.command(RUST, false, &[])
                .args(["cargo", &toolchain, "fuzz", "run"])
                .args(args)
                .args([
                    "inputs",
                    "--",
                    "-runs=4096",
                    "-seed=1",
                    "-max_len=192",
                    "-timeout=20",
                    "-rss_limit_mb=1400",
                    "-print_final_stats=1",
                ]),
        )?;
        fuzz_complete(std::str::from_utf8(&output.stderr)?)?;
        println!("Completed 4096 incremental fuzz inputs");
        Ok(())
    }
}

const GHC_MODULES: &[&str] = &[
    "Layout.hs",
    "LineMarkers.hs",
    "Splice.hs",
    "Joined.hs",
    "Symbols.hs",
    "Strings.hs",
    "StringFlags.hs",
    "Mixed.hs",
    "Forward.hs",
    "CommentEnds.hs",
    "Adjacent.hs",
    "External.hs",
    "ExternalQuote.hs",
    "Quotation.hs",
    "QuotesOnly.hs",
    "BareReturn.lhs",
    "Brackets.hs",
    "Bindings.hs",
    "Bird.lhs",
    "Latex.lhs",
];

fn ghc_results(text: &str) -> Result<()> {
    let mut remaining = std::collections::BTreeSet::new();
    for module in GHC_MODULES {
        for layout in ["lines", "columns", "compact"] {
            remaining.insert(format!("Checked {module} ({layout})"));
        }
    }
    for line in text.lines().filter(|line| line.starts_with("Checked ")) {
        ensure!(
            remaining.remove(line),
            "unexpected or duplicate GHC result: {line}"
        );
    }
    ensure!(remaining.is_empty(), "missing GHC results: {remaining:?}");
    Ok(())
}

fn test_results(output: &str, required: &[&str]) -> Result<()> {
    for name in required {
        let passed = output
            .lines()
            .filter_map(|line| line.strip_prefix("test ")?.strip_suffix(" ... ok"))
            .filter(|test| test.rsplit("::").next() == Some(name))
            .count();
        ensure!(passed == 1, "missing or duplicate test result for {name}");
    }
    Ok(())
}

fn fuzz_complete(output: &str) -> Result<()> {
    let totals = output
        .lines()
        .filter_map(|line| line.strip_prefix("stat::number_of_executed_units:"))
        .map(str::trim)
        .collect::<Vec<_>>();
    ensure!(totals == ["4096"], "incomplete fuzz run: {totals:?}");
    Ok(())
}

fn seeds(source: &Path) -> Result<()> {
    let inputs = source.join("inputs");
    fs::create_dir(&inputs)?;
    let mut fixtures = fs::read_dir(source.join("spec/fixtures/v1"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    fixtures.sort();
    let mut count = 0;
    for path in fixtures {
        if path.extension() != Some(OsStr::new("json")) {
            continue;
        }
        let spec: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
        let cases = spec["cases"].as_array().context("missing fixture cases")?;
        for case in cases {
            let Some(text) = case["source_utf8"].as_str() else {
                continue;
            };
            if text.is_empty() || text.len() > 160 {
                continue;
            }
            let length = u8::try_from(text.len())?;
            let mut data = vec![length, length / 2, length / 2];
            data.extend_from_slice(text.as_bytes());
            data.extend_from_slice(b"\n-- ");
            fs::write(inputs.join(format!("case-{count}")), data)?;
            count += 1;
        }
    }
    ensure!(
        (1..4096).contains(&count),
        "unexpected fuzz seed count: {count}"
    );
    Ok(())
}

pub(crate) fn run(root: &Path, args: &[String]) -> Result<()> {
    let suites = selection(args)?;
    let source = tempfile::Builder::new()
        .prefix("ocomment-verify-")
        .tempdir()?;
    writeln!(
        std::io::stderr().lock(),
        "Copying tracked files to {}",
        source.path().display()
    )?;
    snapshot(root, source.path())?;
    if suites.iter().any(|suite| suite.name == "fuzz") {
        seeds(source.path())?;
    }
    for group in suites.chunk_by(|a, b| a.image == b.image) {
        let sandbox = Sandbox::new(group[0].image, source.path())?;
        for prepare in group.iter().filter_map(|suite| suite.prepare) {
            prepare(&sandbox)?;
        }
        for suite in group {
            println!("Running {}", suite.name);
            (suite.run)(&sandbox)?;
            println!("Passed {}", suite.name);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracked_directory() -> Result<tempfile::TempDir> {
        let root = tempfile::tempdir()?;
        let git = |args: &[&str]| {
            let mut command = Command::new("git");
            for key in super::super::GIT_REPOSITORY_ENVIRONMENT {
                command.env_remove(key);
            }
            capture(command.current_dir(root.path()).args(args))
        };
        git(&["init", "--quiet"])?;
        fs::create_dir_all(root.path().join("src/nested"))?;
        fs::write(root.path().join("src/nested/file"), b"index")?;
        git(&["add", "--force", "--", "src/nested/file"])?;
        Ok(root)
    }

    #[test]
    fn snapshot_reads_working_bytes_for_tracked_paths_only() -> Result<()> {
        let root = tracked_directory()?;
        let destination = tempfile::tempdir()?;
        let name = "src/nested/file";
        fs::write(root.path().join(name), b"working")?;
        fs::write(root.path().join("untracked"), b"extra")?;
        snapshot(root.path(), destination.path())?;
        assert_eq!(fs::read(destination.path().join(name))?, b"working");
        assert!(!destination.path().join("untracked").exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn snapshot_rejects_links_at_every_depth() -> Result<()> {
        for name in ["src/nested/file", "src/nested", "src"] {
            let root = tracked_directory()?;
            let outside = tempfile::tempdir()?;
            let destination = tempfile::tempdir()?;
            let source = root.path().join(name);
            let target = outside.path().join("target");
            fs::rename(&source, &target)?;
            std::os::unix::fs::symlink(&target, &source)?;
            assert!(snapshot(root.path(), destination.path()).is_err(), "{name}");
            assert!(!destination.path().join("src/nested/file").exists());
        }
        Ok(())
    }

    #[test]
    fn only_the_complete_selection_counts_as_local_verification() {
        let names = |args: &[String]| {
            selection(args)
                .unwrap()
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&[]),
            ["ghc", "properties", "git", "fuzz", "mutants", "proofs"]
        );
        for suite in SUITES {
            assert_eq!(names(&[suite.name.to_owned()]), [suite.name]);
            assert!(super::super::USAGE.contains(suite.name));
        }
        assert!(selection(&["unused".to_owned()]).is_err());
        assert!(selection(&["ghc".to_owned(), "other".to_owned()]).is_err());
    }

    #[test]
    fn ghc_checks_each_sample_in_every_layout_once() {
        let mut output = String::new();
        assert!(GHC_MODULES.contains(&"BareReturn.lhs"));
        assert!(GHC_MODULES.contains(&"QuotesOnly.hs"));
        assert!(GHC_MODULES.contains(&"Brackets.hs"));
        assert!(GHC_MODULES.contains(&"Adjacent.hs"));
        assert!(GHC_MODULES.contains(&"External.hs"));
        assert!(GHC_MODULES.contains(&"ExternalQuote.hs"));
        assert!(GHC_MODULES.contains(&"Mixed.hs"));
        assert!(GHC_MODULES.contains(&"Forward.hs"));
        assert!(GHC_MODULES.contains(&"CommentEnds.hs"));
        assert!(GHC_MODULES.contains(&"StringFlags.hs"));
        assert!(GHC_MODULES.contains(&"LineMarkers.hs"));
        assert!(GHC_MODULES.contains(&"Splice.hs"));
        assert!(GHC_MODULES.contains(&"Joined.hs"));
        for sample in GHC_MODULES {
            for layout in ["lines", "columns", "compact"] {
                output.push_str(&format!("Checked {sample} ({layout})\n"));
            }
        }
        assert!(ghc_results(&output).is_ok());
        for record in output.lines() {
            assert!(
                ghc_results(&output.replace(record, "")).is_err(),
                "missing {record}"
            );
            assert!(
                ghc_results(&format!("{output}{record}\n")).is_err(),
                "duplicate {record}"
            );
        }
        assert!(ghc_results(&format!("{output}Checked Extra.hs (lines)\n")).is_err());
    }

    #[test]
    fn missing_runs_do_not_pass() {
        let full = "stat::number_of_executed_units: 4096\n";
        assert!(fuzz_complete(full).is_ok());
        for partial in ["", "stat::number_of_executed_units: 409", "4096"] {
            assert!(fuzz_complete(partial).is_err());
        }
        let output = "test module::required ... ok\ntest ignored ... ignored\n";
        assert!(test_results(output, &["required"]).is_ok());
        assert!(test_results(output, &["other"]).is_err());
        assert!(test_results(output, &["ignored"]).is_err());
    }

    #[test]
    fn interrupted_runs_can_be_identified_by_volume_label() {
        let create = Volume::create_command("check123");
        assert_eq!(create.get_program(), "docker");
        assert_eq!(
            create.get_args().collect::<Vec<_>>(),
            [
                "volume",
                "create",
                "--label",
                "io.github.p4suta.ocomment.verify-local=check123"
            ]
        );
    }

    #[test]
    fn verification_runs_offline_with_limits() {
        for image in [RUST, KANI, GHC] {
            let flags = container(image, false);
            for pair in [
                ["--cpus", "2"],
                ["--memory", "2048m"],
                ["--memory-swap", "2048m"],
                ["--pids-limit", "256"],
                ["--network", "none"],
            ] {
                assert!(flags.windows(2).any(|args| args == pair));
            }
            assert!(flags.contains(&"--rm"));
            assert!(image.contains("@sha256:"));
        }
    }
}
