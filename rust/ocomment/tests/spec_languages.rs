//! The shared language table, the detector, and the command that prints it.

mod common;

use ocomment_core::{CommentKind, Dialect, Language, Policy, detect_language};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
    process::{Output, Stdio},
};

const SPEC: &str = include_str!("../../../spec/languages.toml");

const EMBEDDED: &str = include_str!("../assets/languages.toml");

#[test]
fn configuration_lists_every_bundled_profile_once() {
    let spec: toml::Table = toml::from_str(include_str!("../../../spec/profiles.toml")).unwrap();
    let mut expected = spec["profiles"]
        .as_table()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let section = include_str!("../../../docs/configuration.md")
        .split_once("### The profiles OComment ships with")
        .unwrap()
        .1
        .split("\n### ")
        .next()
        .unwrap();
    let mut documented = section
        .lines()
        .filter_map(|line| {
            line.strip_prefix("- **`")?
                .split_once("`**")
                .map(|(name, _)| name)
        })
        .collect::<Vec<_>>();
    documented.sort_unstable();
    expected.sort_unstable();
    assert_eq!(documented, expected);
}

#[test]
fn published_policies_match_scanner_decisions() {
    let spec: toml::Table = toml::from_str(include_str!("../../../spec/directives.toml")).unwrap();
    let rules = spec["policy"].as_table().unwrap();
    assert_eq!(rules.len(), Policy::ALL.len());
    for policy in Policy::ALL {
        let row = &rules[policy.as_str()];
        let keep = if policy == Policy::All {
            "keep_without_force_protected"
        } else {
            "keep"
        };
        for (key, kept) in [(keep, true), ("remove", false)] {
            let mut published: Vec<_> = row[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|name| name.as_str().unwrap())
                .collect();
            let mut expected: Vec<_> = CommentKind::ALL
                .into_iter()
                .filter(|kind| {
                    (policy.keeps(*kind) || kind.protection().reason().is_some()) == kept
                })
                .map(CommentKind::as_str)
                .collect();
            published.sort_unstable();
            expected.sort_unstable();
            assert_eq!(published, expected, "{policy} {key}");
        }
    }
}

const DETECT: &str = include_str!("../../ocomment-core/src/detect.rs");

const COMPARISON: &str = include_str!("../../../docs/comparison.md");
const EDITORS: &str = include_str!("../../../docs/editors.md");
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");
const VSCODE_PACKAGE: &str = include_str!("../../../editors/vscode/package.json");
const VSCODE_README: &str = include_str!("../../../editors/vscode/README.md");
const VSCODE_CHANGELOG: &str = include_str!("../../../editors/vscode/CHANGELOG.md");

const UNPUBLISHED_EXTENSIONS: [&str; 0] = [];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    editor_ids: Vec<String>,
    extensions: Vec<String>,
    dialects: Vec<String>,
    #[serde(default)]
    extension_dialects: BTreeMap<String, String>,
    #[serde(default)]
    reserved_names: Vec<String>,
    #[serde(default)]
    shebangs: Vec<String>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    version: u32,
    languages: Vec<Entry>,
}

fn test_path() -> std::ffi::OsString {
    if cfg!(unix) {
        std::ffi::OsString::from("/usr/bin:/bin")
    } else {
        std::env::var_os("PATH").unwrap_or_default()
    }
}

fn table() -> Table {
    let parsed: Table = toml::from_str(SPEC).expect("spec/languages.toml is valid TOML");
    assert_eq!(parsed.version, 1, "unknown spec/languages.toml version");
    parsed
}

fn claimed_dialect(entry: &Entry, extension: &str) -> Dialect {
    let name = entry
        .extension_dialects
        .get(extension)
        .map_or("standard", String::as_str);
    name.parse()
        .unwrap_or_else(|error| panic!("`{name}` is not a dialect: {error}"))
}

fn language(name: &str) -> Language {
    name.parse()
        .unwrap_or_else(|error| panic!("`{name}` is not a language: {error}"))
}

fn run(arguments: &[&str], input: &[u8]) -> Output {
    let home = tempfile::tempdir().unwrap();
    let mut child = common::isolated(env!("CARGO_BIN_EXE_ocomment"))
        .current_dir(home.path())
        .env("PATH", test_path())
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("NO_COLOR", "1")
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .expect("standard input was piped")
        .write_all(input)
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn the_spec_lists_every_built_in_language() {
    let listed: Vec<String> = table()
        .languages
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    let built_in: Vec<String> = Language::ALL
        .iter()
        .map(|value| value.as_str().to_owned())
        .collect();
    assert_eq!(
        listed, built_in,
        "spec/languages.toml and `Language::ALL` disagree"
    );
}

#[test]
fn every_listed_extension_detects_its_language() {
    for entry in table().languages {
        let expected = language(&entry.name);
        for extension in &entry.extensions {
            let name = format!("sample.{extension}");
            let found = detect_language(Some(Path::new(&name)), b"")
                .unwrap_or_else(|| panic!("`{name}` is detected as nothing"));
            let dialect = claimed_dialect(&entry, extension);
            assert_eq!(
                (found.language, found.dialect, found.reason),
                (expected, dialect, "extension"),
                "`{name}` is not what spec/languages.toml says it is"
            );
            assert!(
                entry.dialects.contains(&dialect.as_str().to_owned()),
                "`.{extension}` selects `{dialect}`, which `{}` does not list",
                entry.name
            );
        }
        for extension in entry.extension_dialects.keys() {
            assert!(
                entry.extensions.contains(extension),
                "`{}` names a dialect for `.{extension}`, which it does not list",
                entry.name
            );
        }
    }
}

#[test]
fn shell_startup_files_select_their_interpreter() {
    for (name, dialect) in [
        (".profile", Dialect::PosixSh),
        (".xprofile", Dialect::PosixSh),
        (".bashrc", Dialect::Bash53),
        (".envrc", Dialect::Bash53),
        (".bash_profile", Dialect::Bash53),
        (".bash_login", Dialect::Bash53),
        (".bash_logout", Dialect::Bash53),
        ("PKGBUILD", Dialect::Bash53),
        (".zshrc", Dialect::Zsh),
        (".zshenv", Dialect::Zsh),
        (".zprofile", Dialect::Zsh),
        (".zlogin", Dialect::Zsh),
        (".zlogout", Dialect::Zsh),
    ] {
        let detected = detect_language(Some(Path::new(name)), b"").expect(name);
        assert_eq!(
            (detected.language, detected.dialect),
            (Language::Shell, dialect),
            "{name}"
        );
    }
}

#[test]
fn every_listed_reserved_name_detects_its_language() {
    let mut checked = 0;
    for entry in table().languages {
        let expected = language(&entry.name);
        for reserved in &entry.reserved_names {
            let found = detect_language(Some(Path::new(reserved)), b"")
                .unwrap_or_else(|| panic!("`{reserved}` is detected as nothing"));
            assert_eq!(
                (found.language, found.reason),
                (expected, "reserved-filename"),
                "`{reserved}` is not what spec/languages.toml says it is"
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "the spec claims no reserved file names");
}

#[test]
fn every_listed_shebang_detects_its_language() {
    let mut checked = 0;
    for entry in table().languages {
        let expected = language(&entry.name);
        for interpreter in &entry.shebangs {
            let line = format!("#!/usr/bin/env {interpreter}\n");
            let found = detect_language(None, line.as_bytes())
                .unwrap_or_else(|| panic!("`{line:?}` is detected as nothing"));
            assert_eq!(
                (found.language, found.reason),
                (expected, "shebang"),
                "`{interpreter}` is not what spec/languages.toml says it is"
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "the spec claims no shebangs");
}

#[test]
fn the_incremental_test_pool_covers_every_language_and_dialect_once() {
    let mut actual: Vec<_> = ocomment_core::lexical_pool::language_dialects()
        .map(|(language, dialect)| (language.to_string(), dialect.to_string()))
        .collect();
    let mut expected = Vec::new();
    for entry in table().languages {
        for dialect in entry.dialects {
            expected.push((entry.name.clone(), dialect));
        }
    }
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected);
}

#[test]
fn every_language_lists_its_dialects_in_specification_order() {
    for entry in table().languages {
        let language = entry.name.parse::<Language>().unwrap();
        let dialects: Vec<_> = language.dialects().iter().map(|d| d.as_str()).collect();
        assert_eq!(dialects, entry.dialects, "{}", entry.name);
        assert_eq!(language.dialects().first(), Some(&Dialect::Standard));
    }
    assert_eq!(Language::Unknown.dialects(), &[Dialect::Standard]);
}

#[test]
fn the_listed_dialects_are_the_dialects_the_binary_accepts() {
    for entry in table().languages {
        let listed: BTreeSet<&str> = entry.dialects.iter().map(String::as_str).collect();
        let absent = Dialect::ALL
            .iter()
            .find(|value| !listed.contains(value.as_str()))
            .expect("no language accepts every dialect");
        let refused = run(
            &[
                "strip",
                "--language",
                &entry.name,
                "--dialect",
                absent.as_str(),
            ],
            b"",
        );
        assert_eq!(
            refused.status.code(),
            Some(2),
            "`--dialect {absent}` was accepted for {}",
            entry.name
        );
        let error = String::from_utf8_lossy(&refused.stderr);
        let supported = error
            .split_once("supported: ")
            .unwrap_or_else(|| panic!("{} refused `{absent}` with: {error}", entry.name))
            .1
            .trim_end()
            .to_owned();
        assert_eq!(
            supported,
            entry.dialects.join(", "),
            "spec/languages.toml lists the wrong dialects for {}",
            entry.name
        );
        for dialect in &entry.dialects {
            let accepted = run(
                &["strip", "--language", &entry.name, "--dialect", dialect],
                b"",
            );
            assert_eq!(
                accepted.status.code(),
                Some(0),
                "`--language {} --dialect {dialect}` was refused: {}",
                entry.name,
                String::from_utf8_lossy(&accepted.stderr)
            );
        }
    }
}

#[test]
fn the_schemas_enumerate_the_same_vocabulary() {
    let config: Value = serde_json::from_str(include_str!("../../../spec/config.schema.json"))
        .expect("spec/config.schema.json is valid JSON");
    let result: Value = serde_json::from_str(include_str!("../../../spec/result.schema.json"))
        .expect("spec/result.schema.json is valid JSON");
    let names = |schema: &Value, definition: &str| -> Vec<String> {
        schema["$defs"][definition]["enum"]
            .as_array()
            .unwrap_or_else(|| panic!("`{definition}` has no enum"))
            .iter()
            .map(|value| value.as_str().expect("enum values are strings").to_owned())
            .collect()
    };
    let spec = table();
    let languages: Vec<String> = spec
        .languages
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    assert_eq!(
        names(&config, "language"),
        languages,
        "spec/config.schema.json and spec/languages.toml disagree"
    );
    let mut reported = languages.clone();
    reported.push(Language::Unknown.as_str().to_owned());
    assert_eq!(
        names(&result, "language"),
        reported,
        "spec/result.schema.json and spec/languages.toml disagree"
    );
    let dialects: BTreeSet<String> = spec
        .languages
        .iter()
        .flat_map(|entry| entry.dialects.iter().cloned())
        .collect();
    assert_eq!(
        names(&config, "dialect")
            .into_iter()
            .collect::<BTreeSet<_>>(),
        dialects,
        "spec/config.schema.json and spec/languages.toml disagree about dialects"
    );
    assert_eq!(
        names(&config, "dialect"),
        Dialect::ALL
            .iter()
            .map(|value| value.as_str().to_owned())
            .collect::<Vec<_>>(),
        "spec/config.schema.json and `Dialect::ALL` disagree"
    );
}

#[test]
fn editor_language_identifiers_match_the_vscode_manifest() {
    let identifiers: Vec<String> = table()
        .languages
        .iter()
        .flat_map(|entry| entry.editor_ids.iter().cloned())
        .collect();
    assert_eq!(identifiers.len(), 154, "the v0.1 editor ID set changed");
    assert_eq!(
        identifiers.iter().collect::<BTreeSet<_>>().len(),
        identifiers.len(),
        "an editor ID belongs to more than one language"
    );
    let manifest: Value =
        serde_json::from_str(VSCODE_PACKAGE).expect("editors/vscode/package.json parses");
    let configured: Vec<String> =
        manifest["contributes"]["configuration"]["properties"]["ocomment.languages"]["default"]
            .as_array()
            .expect("`ocomment.languages` has an array default")
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .expect("an editor language identifier is a string")
                    .to_owned()
            })
            .collect();
    let activated: Vec<String> = manifest["activationEvents"]
        .as_array()
        .expect("activationEvents is an array")
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|event| event.strip_prefix("onLanguage:"))
        .map(str::to_owned)
        .collect();
    let canonical: BTreeSet<&String> = identifiers.iter().collect();
    assert_eq!(
        configured.iter().collect::<BTreeSet<_>>(),
        canonical,
        "VS Code attachment IDs drifted"
    );
    assert_eq!(
        activated.iter().collect::<BTreeSet<_>>(),
        canonical,
        "VS Code activation IDs drifted"
    );
    assert_eq!(
        configured, activated,
        "VS Code attachment and activation orders drifted"
    );
}

#[test]
fn the_embedded_table_is_the_spec_table() {
    assert_eq!(
        EMBEDDED, SPEC,
        "rust/ocomment/assets/languages.toml differs from spec/languages.toml"
    );
}

#[test]
fn the_json_listing_is_the_spec_table() {
    let listed = run(&["languages", "--format", "json"], b"");
    assert_eq!(
        listed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let printed: Value =
        serde_json::from_slice(&listed.stdout).expect("`languages --format json` writes JSON");
    let expected: Vec<Value> = table()
        .languages
        .iter()
        .map(|entry| {
            let mut object = Map::new();
            object.insert("name".to_owned(), json!(entry.name));
            object.insert("editor_ids".to_owned(), json!(entry.editor_ids));
            object.insert("extensions".to_owned(), json!(entry.extensions));
            object.insert("dialects".to_owned(), json!(entry.dialects));
            if !entry.extension_dialects.is_empty() {
                object.insert(
                    "extension_dialects".to_owned(),
                    json!(entry.extension_dialects),
                );
            }
            if !entry.reserved_names.is_empty() {
                object.insert("reserved_names".to_owned(), json!(entry.reserved_names));
            }
            if !entry.shebangs.is_empty() {
                object.insert("shebangs".to_owned(), json!(entry.shebangs));
            }
            if let Some(notes) = &entry.notes {
                object.insert("notes".to_owned(), json!(notes));
            }
            Value::Object(object)
        })
        .collect();
    assert_eq!(
        printed,
        Value::Array(expected),
        "`ocomment languages --format json` is not spec/languages.toml"
    );
}

#[test]
fn the_human_listing_is_the_spec_table() {
    let listed = run(&["languages"], b"");
    assert_eq!(listed.status.code(), Some(0));
    let text = String::from_utf8(listed.stdout).expect("the listing is text");
    let mut rows = text.lines();
    assert_eq!(
        rows.next(),
        Some("language\textensions\tdialects\tnotes"),
        "the listing has no header"
    );
    for entry in table().languages {
        let row = rows
            .next()
            .unwrap_or_else(|| panic!("`{}` has no row", entry.name));
        let columns: Vec<&str> = row.split('\t').collect();
        assert_eq!(columns[0], entry.name, "rows are out of spec order: {row}");
        assert_eq!(
            columns[1],
            entry.extensions.join(","),
            "wrong extensions for `{}`",
            entry.name
        );
        assert_eq!(
            columns[2],
            entry.dialects.join(","),
            "wrong dialects for `{}`",
            entry.name
        );
        assert_eq!(
            columns.get(3).copied(),
            entry.notes.as_deref(),
            "wrong notes for `{}`",
            entry.name
        );
    }
    assert_eq!(rows.next(), None, "the listing has a row the spec does not");
}

fn match_keys(header: &str) -> BTreeSet<String> {
    let opened = DETECT
        .split_once(header)
        .unwrap_or_else(|| panic!("detect.rs no longer contains `{header}`"))
        .1;
    let body = opened
        .split_once("\n        };")
        .unwrap_or_else(|| panic!("the block opened by `{header}` is not closed as expected"))
        .0;
    let mut keys = BTreeSet::new();
    let mut rest = body;
    while let Some((_, after)) = rest.split_once('"') {
        let (key, tail) = after
            .split_once('"')
            .unwrap_or_else(|| panic!("an unterminated literal follows `{header}`"));
        assert!(
            !key.contains('\\'),
            "`{key}` is escaped, which this reader cannot undo"
        );
        keys.insert(key.to_owned());
        rest = tail;
    }
    assert!(!keys.is_empty(), "`{header}` matches on nothing");
    keys
}

#[test]
fn the_detector_knows_no_unrecorded_extension() {
    let published: BTreeSet<String> = table()
        .languages
        .iter()
        .flat_map(|entry| entry.extensions.iter().cloned())
        .collect();
    let known = match_keys("let from_extension = |suffix: &str| match suffix {");
    let missing: BTreeSet<&str> = known
        .iter()
        .map(String::as_str)
        .filter(|extension| !published.contains(*extension))
        .collect();
    assert_eq!(
        missing,
        UNPUBLISHED_EXTENSIONS.into_iter().collect::<BTreeSet<_>>(),
        "the detector and spec/languages.toml disagree about which extensions exist"
    );
    let unknown: Vec<&String> = published.difference(&known).collect();
    assert!(
        unknown.is_empty(),
        "spec/languages.toml publishes extensions the detector does not know: {unknown:?}"
    );
}

#[test]
fn the_detector_knows_no_unrecorded_shebang() {
    let published: BTreeSet<String> = table()
        .languages
        .iter()
        .flat_map(|entry| entry.shebangs.iter().cloned())
        .collect();
    let known: BTreeSet<String> = ocomment_core::shebang_interpreters()
        .map(ToOwned::to_owned)
        .collect();
    assert_eq!(
        known, published,
        "the detector and spec/languages.toml disagree about which interpreters exist"
    );
}

#[test]
fn the_detector_knows_no_unrecorded_file_name() {
    let published: BTreeSet<String> = table()
        .languages
        .iter()
        .flat_map(|entry| entry.reserved_names.iter())
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let known = match_keys("let reserved = match lower.as_str() {");
    assert_eq!(
        known, published,
        "the detector and spec/languages.toml disagree about which file names are reserved"
    );
}

fn unwrapped(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn vscode_language_identifiers() -> Vec<String> {
    let manifest: Value = serde_json::from_str(VSCODE_PACKAGE).expect("package.json parses");
    manifest["contributes"]["configuration"]["properties"]["ocomment.languages"]["default"]
        .as_array()
        .expect("`ocomment.languages` has an array default")
        .iter()
        .map(|value| {
            value
                .as_str()
                .expect("a language identifier is a string")
                .to_owned()
        })
        .collect()
}

#[test]
fn the_vscode_activation_events_are_the_languages_it_attaches_to() {
    let manifest: Value = serde_json::from_str(VSCODE_PACKAGE).expect("package.json parses");
    let activated: Vec<String> = manifest["activationEvents"]
        .as_array()
        .expect("`activationEvents` is an array")
        .iter()
        .filter_map(|value| value.as_str()?.strip_prefix("onLanguage:"))
        .map(ToOwned::to_owned)
        .collect();
    assert_eq!(
        activated,
        vscode_language_identifiers(),
        "editors/vscode/package.json activates on a different set of languages than it attaches to"
    );
}

#[test]
fn documented_editor_identifiers_match_the_extension_defaults() {
    let section = EDITORS
        .split_once("## VS Code\n")
        .expect("VS Code section")
        .1;
    let example = section
        .split_once("```json\n")
        .expect("workspace settings")
        .1
        .split_once("\n```")
        .expect("closed JSON sample")
        .0;
    let settings: Value = serde_json::from_str(example).expect("valid workspace settings");
    assert_eq!(
        settings["ocomment.languages"],
        json!(vscode_language_identifiers())
    );
}

fn coverage_entry(text: &str) -> &str {
    text.split("\n## ")
        .skip(1)
        .find(|section| unwrapped(section).contains("language identifiers"))
        .expect("a changelog entry records editor coverage")
}

#[test]
fn published_coverage_stays_at_the_tagged_counts() {
    for changelog in [CHANGELOG, VSCODE_CHANGELOG] {
        let published = changelog.split_once("\n## 0.1.0\n").unwrap().1;
        assert!(unwrapped(published).contains("thirty-five language identifiers"));
    }
    let cli = CHANGELOG.split_once("\n## 0.1.0\n").unwrap().1;
    assert!(unwrapped(cli).contains("30 built-in languages"));
}

#[test]
fn every_written_language_count_matches_what_it_counts() {
    let languages = Language::ALL.len();
    let dialects = Dialect::ALL.len();
    let identifiers = vscode_language_identifiers().len();
    let claims = [
        (
            "docs/comparison.md",
            COMPARISON,
            format!("[{languages} languages and {dialects} dialects](languages.md)"),
        ),
        (
            "editors/vscode/package.json",
            VSCODE_PACKAGE,
            format!("comment checker and remover for {languages} languages."),
        ),
        (
            "editors/vscode/README.md",
            VSCODE_README,
            format!(
                "[{identifiers} language identifiers](https://github.com/34dipity/OComment/blob/main/docs/editors.md#vs-code)"
            ),
        ),
        (
            "docs/editors.md",
            EDITORS,
            format!("It attaches to {identifiers} language identifiers"),
        ),
        (
            "editors/vscode/CHANGELOG.md",
            coverage_entry(VSCODE_CHANGELOG),
            format!("recognizes {identifiers} language identifiers"),
        ),
        (
            "CHANGELOG.md",
            coverage_entry(CHANGELOG),
            format!("recognizes {identifiers} language identifiers"),
        ),
        (
            "CHANGELOG.md",
            coverage_entry(CHANGELOG),
            format!("scans {languages} built-in languages"),
        ),
    ];
    for (name, text, claim) in claims {
        assert!(
            unwrapped(text).contains(&claim),
            "{name} does not say `{claim}`; \
             {languages} language(s) and {identifiers} editor language identifier(s) are what \
             `Language::ALL` and editors/vscode/package.json hold"
        );
    }
}
