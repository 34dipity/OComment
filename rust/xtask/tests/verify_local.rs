//! Verify suite selection at the xtask command boundary.

use std::process::Command;

#[test]
fn reject_unknown_and_multiple_suites_before_preparing_a_container() {
    let empty = tempfile::tempdir().unwrap();
    for (arguments, message) in [
        (&["missing"][..], "unknown verification suite"),
        (&["git", "ghc"][..], "select one suite"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .current_dir(empty.path())
            .args(["verify-local"])
            .args(arguments)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{error}");
        assert!(error.contains(message), "{error}");
        assert!(output.stdout.is_empty());
    }
}

#[cfg(unix)]
#[test]
fn prepare_shared_tools_before_the_first_build() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let tools = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("git", r"printf 'spec/fixtures/v1/haskell.json\000'"),
        (
            "docker",
            r#"case "$*" in
  "volume create "*) printf '%064d\n' 1 ;;
  "volume rm "*) ;;
  "run "*)
    printf '%s\n' "$*"
    case " $* " in
      *" cargo build "*) exit 42 ;;
    esac ;;
  *) exit 2 ;;
esac"#,
        ),
    ] {
        let file = tools.path().join(name);
        fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    for args in [&[][..], &["ghc"][..]] {
        let result = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .env("PATH", tools.path())
            .arg("verify-local")
            .args(args)
            .output()
            .unwrap();
        let trace = String::from_utf8(result.stdout).unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("42"), "{trace}\n{error}");
        let build = trace
            .lines()
            .find(|line| line.contains(" cargo build "))
            .unwrap();
        assert!(build.contains("--network none"), "{build}");
        for tool in ["cargo-fuzz", "rust/fuzz/Cargo.toml", "cargo-mutants"] {
            assert_eq!(
                trace.contains(tool),
                args.is_empty(),
                "{tool} before build\n{trace}"
            );
        }
    }
}
