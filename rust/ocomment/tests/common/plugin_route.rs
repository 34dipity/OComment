#[path = "../../src/plugin_fixture.rs"]
mod plugin_fixture;

use std::{fs, path::Path};

fn add(root: &Path, bytes: Vec<u8>) {
    fs::write(root.join("one.wasm"), bytes).unwrap();
    let added = crate::common::isolated(env!("CARGO_BIN_EXE_ocomment"))
        .current_dir(root)
        .env("XDG_CONFIG_HOME", root)
        .args(["plugin", "add", "one.wasm", "--name", "one"])
        .output()
        .unwrap();
    assert!(added.status.success(), "{added:?}");
}

pub fn install(root: &Path) {
    add(
        root,
        plugin_fixture::comment_component(
            "local.get 0 i32.load16_u offset=1 i32.const 0x2323 i32.eq",
        ),
    );
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[lsp]
on_save = true
[languages.rust]
keep_regex = ['^##$']
[plugins]
enabled = ["one"]
routes = { lean = "one", wit = "one", sql = "one", rs = "one", custom = "one" }
[profiles.project]
filenames = ["Profile.lean"]
line_comments = [{ start = ";;" }]
[[overrides]]
paths = ["Explicit.lean"]
language = "lean"
[[overrides]]
paths = ["*.sql"]
dialect = "postgresql"
"#,
    )
    .unwrap();
}

pub fn block(root: &Path, span: std::ops::Range<usize>) {
    let count = format!(
        "local.get 1 i32.const {} i32.ge_u local.get 0 i32.load8_u offset={} i32.const 32 i32.ne i32.and",
        span.end, span.start
    );
    add(root, plugin_fixture::span_component(&count, span, 1));
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[lsp]
on_save = true
[plugins]
enabled = ["one"]
routes = { hs = "one", lhs = "one", rs = "one", custom = "one" }
"#,
    )
    .unwrap();
}

pub fn route_disabled_rust(root: &Path) {
    install(root);
    fs::write(
        root.join(".ocomment.toml"),
        r#"version = 1
[lsp]
on_save = true
[languages.rust]
enabled = false
[plugins]
enabled = ["one"]
routes = { rs = "one", lean = "one", custom = "one" }
"#,
    )
    .unwrap();
}
