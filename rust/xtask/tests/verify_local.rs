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

#[cfg(unix)]
#[test]
fn properties_require_the_edit_batch_check_on_every_pass() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let tools = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("git", r"printf 'spec/fixtures/v1/haskell.json\000'"),
        (
            "docker",
            r#"case "$*" in
  "volume create "*) printf '%064d\n' 1 ;;
  *" cargo test "*)
    printf '%s\n' \
      'test safe_checkpoints_restart_every_builtin_scan_exactly ... ok' \
      'test arbitrary_edits_leave_every_builtin_document_equal_to_a_full_scan ... ok' \
      'test arbitrary_incremental_edits_match_full_scans_for_every_builtin ... ok'
    case " $* " in
      *" --test edit_contract "*)
        if [ "$BATCH" = yes ]; then
          printf '%s\n' 'test arbitrary_edits_keep_the_untouched_bytes_and_both_positions ... ok'
        fi ;;
    esac ;;
esac"#,
        ),
    ] {
        let file = tools.path().join(name);
        fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    for (batch, passes) in [("no", false), ("yes", true)] {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .env("PATH", tools.path())
            .env("BATCH", batch)
            .args(["verify-local", "properties"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), passes, "{stderr}");
        if passes {
            assert!(String::from_utf8_lossy(&output.stdout).contains("pass 5 of 5"));
        } else {
            assert!(
                stderr.contains("arbitrary_edits_keep_the_untouched_bytes_and_both_positions"),
                "{stderr}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn identify_and_clean_the_host_copy_when_snapshot_fails_before_docker() {
    use std::{fs, os::unix::fs::PermissionsExt, path::Path};

    let tools = tempfile::tempdir().unwrap();
    let git = tools.path().join("git");
    fs::write(
        &git,
        b"#!/bin/sh\nprintf 'spec/fixtures/v1/haskell.json\\000spec/fixtures/v1/haskell.json/child\\000'\n",
    )
    .unwrap();
    fs::set_permissions(git, fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .env("PATH", tools.path())
        .env("TMPDIR", tools.path())
        .arg("verify-local")
        .output()
        .unwrap();
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        error.contains("open spec/fixtures/v1/haskell.json/child"),
        "{error}"
    );
    assert!(output.stdout.is_empty());
    let notice = error.lines().next().unwrap();
    let path = Path::new(
        notice
            .strip_prefix("Copying tracked files to ")
            .unwrap_or_else(|| panic!("{error}")),
    );
    assert_eq!(path.parent(), Some(tools.path()));
    assert!(
        path.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("ocomment-verify-")
    );
    assert!(!path.try_exists().unwrap());
}
