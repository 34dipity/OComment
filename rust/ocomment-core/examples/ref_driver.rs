//! Test tooling: the driver `tools/differential.py` speaks to.
//!
//! It reads one JSON request per line on standard input and answers on standard output, so the OCaml reference implementation and this one can be compared byte for byte.
//! It is not an example of how to use the library;
//! `strip.rs` is.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ocomment_core::{
    ByteSpan, CommentKind, DeclarativeProfile, Dialect, Edit, Language, Layout, Policy,
    ScanOptions, TransformOptions, apply_edits, scan, scan_profile, transform, transform_profile,
    transform_spans,
};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    str::FromStr,
};

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) if !line.trim().is_empty() => line,
            _ => continue,
        };
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(error) => {
                writeln!(
                    stdout,
                    "{}",
                    json!({"id": Value::Null, "error": error.to_string()})
                )
                .ok();
                continue;
            }
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let response = handle(&request).map_or_else(
            |error| json!({"id": id, "error": error}),
            |ok| json!({"id": id, "ok": ok}),
        );
        serde_json::to_writer(&mut stdout, &response).unwrap();
        writeln!(stdout).unwrap();
        stdout.flush().unwrap();
    }
}

fn handle(request: &Value) -> Result<Value, String> {
    let operation = request
        .get("operation")
        .and_then(Value::as_str)
        .ok_or("missing operation")?;
    let language = Language::from_str(
        request
            .get("language")
            .and_then(Value::as_str)
            .ok_or("missing language")?,
    )?;
    let source = decode(
        request
            .get("source_base64")
            .and_then(Value::as_str)
            .ok_or("missing source_base64")?,
    )?;
    let options_value = request.get("options").unwrap_or(&Value::Null);
    /* NOTE: Read through the enums' own deserializers rather than matched here.
     * The hand-written match had a `_` arm, so a spelling it did not list became the default instead of an error, and the driver went on to compare the reference against a policy the fixture never asked for. */
    let policy = option_enum::<Policy>(options_value, "policy")?.unwrap_or_default();
    let layout = option_enum::<Layout>(options_value, "layout")?.unwrap_or_default();
    let dialect = option_enum::<Dialect>(options_value, "dialect")?.unwrap_or_default();
    let keep_kinds = option_list::<CommentKind>(options_value, "keep_kinds")?;
    let remove_kinds = option_list::<CommentKind>(options_value, "remove_kinds")?;
    let keep_regex = option_strings(options_value, "keep_regex")?;
    let remove_regex = option_strings(options_value, "remove_regex")?;
    let scan_options = ScanOptions {
        policy,
        dialect,
        force_invalid: options_value
            .get("force_invalid")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        force_protected: options_value
            .get("force_protected")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        keep_kinds,
        remove_kinds,
        keep_regex,
        remove_regex,
        /* NOTE: Read through the type's own deserializer, so a fixture can ask for these and the OCaml reference is held to the same answer. */
        allow: option_enum(options_value, "allow")?.unwrap_or_default(),
        style: option_enum(options_value, "style")?.unwrap_or_default(),
        protected: option_enum(options_value, "protected")?.unwrap_or_default(),
    };
    match operation {
        "apply_edits" => {
            let edits = request
                .get("edits")
                .and_then(Value::as_array)
                .ok_or("missing edits")?
                .iter()
                .map(parse_edit)
                .collect::<Result<Vec<_>, _>>()?;
            validate_edits(source.len(), &edits)?;
            Ok(json!({"output_base64": encode(&apply_edits(&source, &edits))}))
        }
        "scan" => serde_json::to_value(scan(&source, language, scan_options))
            .map_err(|error| error.to_string()),
        "transform" => {
            let result = transform(
                &source,
                language,
                TransformOptions {
                    scan: scan_options,
                    layout,
                },
            );
            Ok(transform_json(&result))
        }
        "transform-spans" => {
            let spans = request
                .get("spans")
                .and_then(Value::as_array)
                .ok_or("missing spans")?
                .iter()
                .map(|item| {
                    let start = item
                        .get("start")
                        .and_then(Value::as_u64)
                        .ok_or("span start")?;
                    let end = item.get("end").and_then(Value::as_u64).ok_or("span end")?;
                    let kind: CommentKind =
                        serde_json::from_value(item.get("kind").cloned().ok_or("span kind")?)
                            .map_err(|error| error.to_string())?;
                    Ok((
                        ByteSpan::new(
                            usize::try_from(start).map_err(|error| error.to_string())?,
                            usize::try_from(end).map_err(|error| error.to_string())?,
                        ),
                        kind,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let result = transform_spans(
                &source,
                language,
                &spans,
                TransformOptions {
                    scan: scan_options,
                    layout,
                },
            )
            .map_err(|error| error.to_string())?;
            Ok(transform_json(&result))
        }
        "scan-profile" => {
            let profile: DeclarativeProfile =
                serde_json::from_value(request.get("profile").cloned().ok_or("missing profile")?)
                    .map_err(|error| error.to_string())?;
            serde_json::to_value(
                scan_profile(&source, &profile, scan_options).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())
        }
        "transform-profile" => {
            let profile: DeclarativeProfile =
                serde_json::from_value(request.get("profile").cloned().ok_or("missing profile")?)
                    .map_err(|error| error.to_string())?;
            let result = transform_profile(
                &source,
                &profile,
                TransformOptions {
                    scan: scan_options,
                    layout,
                },
            )
            .map_err(|error| error.to_string())?;
            Ok(transform_json(&result))
        }
        other => Err(format!("unsupported operation `{other}`")),
    }
}

fn parse_edit(value: &Value) -> Result<Edit, String> {
    let span = value.get("span").ok_or("edit span")?;
    let start = span
        .get("start")
        .and_then(Value::as_u64)
        .ok_or("edit start")?;
    let end = span.get("end").and_then(Value::as_u64).ok_or("edit end")?;
    let replacement = decode(
        value
            .get("replacement_base64")
            .and_then(Value::as_str)
            .ok_or("edit replacement_base64")?,
    )?;
    Ok(Edit {
        span: ByteSpan::new(
            usize::try_from(start).map_err(|error| error.to_string())?,
            usize::try_from(end).map_err(|error| error.to_string())?,
        ),
        replacement,
    })
}

fn validate_edits(source_len: usize, edits: &[Edit]) -> Result<(), String> {
    let mut cursor = 0;
    for (index, edit) in edits.iter().enumerate() {
        if edit.span.start > edit.span.end || edit.span.start < cursor || edit.span.end > source_len
        {
            return Err(format!("invalid edit contract at edit {index}"));
        }
        cursor = edit.span.end;
    }
    Ok(())
}

fn transform_json(result: &ocomment_core::TransformResult) -> Value {
    json!({
        "output_base64": encode(&result.output),
        "edits": result.edits.iter().map(|edit| json!({"span": edit.span, "replacement_base64": encode(&edit.replacement)})).collect::<Vec<_>>(),
        "report": result.report,
        "source_map": result.source_map.segments,
    })
}

fn option_enum<T>(value: &Value, name: &str) -> Result<Option<T>, String>
where
    T: for<'de> serde::Deserialize<'de>,
{
    value
        .get(name)
        .map(|item| serde_json::from_value(item.clone()).map_err(|error| error.to_string()))
        .transpose()
}

fn option_list<T>(value: &Value, name: &str) -> Result<Vec<T>, String>
where
    T: for<'de> serde::Deserialize<'de>,
{
    value.get(name).map_or_else(
        || Ok(Vec::new()),
        |item| serde_json::from_value(item.clone()).map_err(|error| error.to_string()),
    )
}

fn option_strings(value: &Value, name: &str) -> Result<Vec<String>, String> {
    option_list(value, name)
}

fn encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn decode(text: &str) -> Result<Vec<u8>, String> {
    STANDARD.decode(text).map_err(|error| error.to_string())
}
