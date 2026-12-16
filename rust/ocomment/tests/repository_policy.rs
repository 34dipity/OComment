//! Check the comment rules applied to the project.

mod common;

use std::fs;

#[test]
fn staged_tidy_blocks_optional_prose_without_deleting_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join(".ocomment.toml"),
        include_bytes!("../../../.ocomment.toml"),
    )
    .unwrap();
    let git = |args: &[&str]| {
        let output = common::isolated("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        output.stdout
    };
    git(&["init", "--quiet"]);
    let input = b"// NOTE: optional\nfn f() {}\n";
    let path = root.join("demo.rs");
    fs::write(&path, input).unwrap();
    git(&["add", "demo.rs"]);
    fs::write(&path, b"fn f() {}\n").unwrap();
    let result = common::isolated(env!("CARGO_BIN_EXE_ocomment"))
        .current_dir(root)
        .args(["fix", "--tidy", "--staged"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert_eq!(git(&["show", ":demo.rs"]), input);
    assert_eq!(fs::read(&path).unwrap(), b"fn f() {}\n");
}

#[test]
fn project_policy_rejects_optional_comments_and_keeps_required_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join(".ocomment.toml"),
        include_bytes!("../../../.ocomment.toml"),
    )
    .unwrap();
    for (path, source, code) in [
        (
            ".github/workflows/ci.yml",
            "uses: dtolnay/rust-toolchain@4360b52568e2003a75bf9bc1d59f33a8e3fc893c # stable\n",
            0,
        ),
        (
            ".github/workflows/ci.yml",
            "# NOTE: stable toolchain action\nname: CI\n",
            1,
        ),
        (
            "rust/ocomment/src/runtime/wasm_component_layer/mod.rs",
            "// optional\nfn f() {}\n",
            0,
        ),
        (
            "rust/ocomment/src/runtime/wasm_runtime_layer/mod.rs",
            "// optional\nfn f() {}\n",
            0,
        ),
        (
            "rust/ocomment/src/runtime/wasmi_runtime_layer/mod.rs",
            "// optional\nfn f() {}\n",
            0,
        ),
        (
            "rust/ocomment/src/runtime/wasm_host_layer/mod.rs",
            "// optional\nfn f() {}\n",
            1,
        ),
        (
            "rust/ocomment/src/wasm_component_layer/mod.rs",
            "// optional\nfn f() {}\n",
            1,
        ),
        ("demo.rs", "// NOTE: optional\nfn f() {}\n", 1),
        ("demo.rs", "/* INVARIANT: optional */\nfn f() {}\n", 1),
        ("demo.rs", "// SAFETY: optional\nfn f() {}\n", 1),
        ("demo.rs", "// PERF: optional\nfn f() {}\n", 1),
        ("demo.rs", "// TODO: optional\nfn f() {}\n", 1),
        ("demo.rs", "/// private prose\nfn f() {}\n", 1),
        ("demo.rs", "// SPDX-License-Identifier: MIT\nfn f() {}\n", 0),
        (
            "demo.rs",
            "// NOTE: the word copyright is ordinary\nfn f() {}\n",
            1,
        ),
        (
            "demo.rs",
            "// NOTE: SPDX-License-Identifier: MIT (example)\nfn f() {}\n",
            1,
        ),
        ("demo.hs", "-- NOTE: optional\nf = 1\n", 1),
        ("demo.hs", "{-# LANGUAGE LambdaCase #-}\nf = 1\n", 0),
        ("demo.ml", "(** private prose *)\nlet f = 1\n", 1),
        ("demo.py", "#!/usr/bin/env python3\nprint(1)\n", 0),
        ("demo.py", "# NOTE: optional\nprint(1)\n", 1),
        (
            "tools/check_action_pins.py",
            "from check_ci_contracts import PINS  # noqa: E402\n",
            1,
        ),
        ("demo.toml", "# NOTE: optional\nkey = 1\n", 1),
        ("demo.yml", "# NOTE: optional\nkey: 1\n", 1),
        ("demo.md", "<!-- optional -->\n", 1),
        (
            "rust/ocomment-core/src/lib.rs",
            "/// Public API.\npub fn f() {}\n",
            0,
        ),
        (
            "rust/ocomment/tests/sample.rs",
            "/// optional\nfn test() {}\n",
            1,
        ),
        (
            "rust/ocomment/tests/sample.rs",
            "const INPUT: &str = \"// NOTE: fixture\";\n",
            0,
        ),
        (
            "ocaml/lib/ocomment_ref.mli",
            "(** Public API. *)\nval f : int\n",
            0,
        ),
        ("Dockerfile", "# hadolint ignore=DL3018\nRUN true\n", 0),
        (
            ".github/workflows/ci.yml",
            "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n",
            0,
        ),
    ] {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, source).unwrap();
        let result = common::isolated(env!("CARGO_BIN_EXE_ocomment"))
            .current_dir(root)
            .args(["check", path])
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(code),
            "{path}: {source:?} {result:?}"
        );
    }
}
