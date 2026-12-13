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
