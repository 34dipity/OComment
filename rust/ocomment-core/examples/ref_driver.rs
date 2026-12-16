//! Drive the Rust side of the differential tests.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ocomment_core::{
    ByteSpan, CommentKind, DeclarativeProfile, Edit, Language, Layout, Policy, ScanOptions,
    TransformOptions, apply_edits, scan, scan_profile, transform, transform_profile,
    transform_spans,
};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde_json::{Value, json, value::RawValue};
use std::{
    io::{self, BufRead, Write},
    str::FromStr,
};

struct RequestValue(Value);

impl<'de> serde::Deserialize<'de> for RequestValue {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(RequestVisitor)
    }
}

struct RequestVisitor;

impl<'de> Visitor<'de> for RequestVisitor {
    type Value = RequestValue;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JSON with unique object keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Self::Value, A::Error> {
        let mut object = serde_json::Map::new();
        while let Some((key, value)) = fields.next_entry::<String, RequestValue>()? {
            if object.insert(key, value.0).is_some() {
                return Err(de::Error::custom("duplicate JSON field"));
            }
        }
        Ok(RequestValue(Value::Object(object)))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self::Value, A::Error> {
        let mut array = Vec::new();
        while let Some(value) = items.next_element::<RequestValue>()? {
            array.push(value.0);
        }
        Ok(RequestValue(Value::Array(array)))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(RequestValue(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(RequestValue(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(RequestValue(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E> {
        Ok(RequestValue(value.into()))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(RequestValue(value.into()))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(RequestValue(Value::Null))
    }
}

#[derive(serde::Deserialize)]
struct RequestId<'a> {
    #[serde(borrow)]
    id: &'a RawValue,
}

#[derive(serde::Serialize)]
struct Reply<'a> {
    id: Option<&'a RawValue>,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Ok(Value),
    Error(String),
}

fn reply(line: &mut [u8]) -> serde_json::Result<Reply<'_>> {
    let RequestValue(request) = serde_json::from_slice(line)?;
    let id = if request.get("id").is_some() {
        for byte in &mut *line {
            if *byte == b'\r' {
                *byte = b' ';
            }
        }
        Some(serde_json::from_slice::<RequestId>(line)?.id)
    } else {
        None
    };
    Ok(Reply {
        id,
        outcome: handle(&request).map_or_else(Outcome::Error, Outcome::Ok),
    })
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().split(b'\n') {
        let mut line = line?;
        if line.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\r')) {
            continue;
        }
        let response = reply(&mut line).unwrap_or_else(|error| Reply {
            id: None,
            outcome: Outcome::Error(error.to_string()),
        });
        serde_json::to_writer(&mut stdout, &response)?;
        writeln!(stdout)?;
        stdout.flush()?;
    }
    Ok(())
}

fn check_option_shapes(options: &Value) -> Result<(), String> {
    for name in ["policy", "layout", "dialect"] {
        if options.get(name).is_some_and(|value| !value.is_string()) {
            return Err(format!("{name} must be a string"));
        }
    }
    for name in ["style", "allow"] {
        if options.get(name).is_some_and(|value| !value.is_object()) {
            return Err(format!("{name} must be an object"));
        }
    }
    if options["style"]
        .get("wrap")
        .is_some_and(|value| !value.is_string())
    {
        return Err("wrap must be a string".into());
    }
    for name in ["keep_kinds", "remove_kinds"] {
        if let Some(kinds) = options[name].as_array()
            && !kinds.iter().all(Value::is_string)
        {
            return Err(format!("{name} must contain strings"));
        }
    }
    check_records(options, "protected", Some("tier"))
}

fn check_records(value: &Value, name: &str, enum_field: Option<&str>) -> Result<(), String> {
    if let Some(records) = value[name].as_array() {
        for record in records {
            if !record.is_object() {
                return Err(format!("{name} must contain objects"));
            }
            if let Some(field) = enum_field
                && record.get(field).is_some_and(|item| !item.is_string())
            {
                return Err(format!("{field} must be a string"));
            }
        }
    }
    Ok(())
}

fn parse_profile(request: &Value) -> Result<DeclarativeProfile, String> {
    let value = request
        .get("profile")
        .filter(|item| item.is_object())
        .ok_or("expected a profile object")?;
    check_records(value, "line_comments", Some("kind"))?;
    check_records(value, "block_comments", Some("kind"))?;
    check_records(value, "strings", None)?;
    check_records(value, "protected_patterns", Some("tier"))?;
    serde_json::from_value(value.clone()).map_err(|error| error.to_string())
}

fn handle(request: &Value) -> Result<Value, String> {
    let operation = request
        .get("operation")
        .and_then(Value::as_str)
        .ok_or("missing operation")?;
    let fields = request.as_object().ok_or("expected a request object")?;
    if !fields.contains_key("id") {
        return Err("missing id".into());
    }
    for name in fields.keys() {
        match name.as_str() {
            "id" | "language" | "operation" | "source_base64" | "options" => {}
            "spans" if operation == "transform-spans" => {}
            "profile" if matches!(operation, "scan-profile" | "transform-profile") => {}
            "edits" if operation == "apply_edits" => {}
            _ => return Err(format!("unexpected field {name} for {operation}")),
        }
    }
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
    let mut options = request.get("options").cloned().unwrap_or_else(|| json!({}));
    check_option_shapes(&options)?;
    let fields = options.as_object_mut().ok_or("options must be an object")?;
    fields
        .entry("policy")
        .or_insert_with(|| json!(Policy::Conservative));
    let layout = fields
        .remove("layout")
        .map_or(Ok(Layout::Lines), serde_json::from_value)
        .map_err(|error| error.to_string())?;
    let scan_options: ScanOptions =
        serde_json::from_value(options).map_err(|error| error.to_string())?;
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
                    require_fields(item, &["start", "end", "kind"])?;
                    let kind = item["kind"].as_str().ok_or("span kind")?;
                    let kind: CommentKind =
                        serde_json::from_value(json!(kind)).map_err(|error| error.to_string())?;
                    Ok((parse_span(item)?, kind))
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
            let profile = parse_profile(request)?;
            serde_json::to_value(
                scan_profile(&source, &profile, scan_options).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())
        }
        "transform-profile" => {
            let profile = parse_profile(request)?;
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

fn require_fields(value: &Value, names: &[&str]) -> Result<(), String> {
    let fields = value.as_object().ok_or("expected an object")?;
    if fields.len() != names.len() || !names.iter().all(|name| fields.contains_key(*name)) {
        return Err(format!("expected fields {}", names.join(", ")));
    }
    Ok(())
}

fn parse_span(value: &Value) -> Result<ByteSpan, String> {
    serde_json::from_value(value.clone()).map_err(|error| error.to_string())
}

fn parse_edit(value: &Value) -> Result<Edit, String> {
    require_fields(value, &["span", "replacement_base64"])?;
    let span = &value["span"];
    require_fields(span, &["start", "end"])?;
    let replacement = decode(
        value["replacement_base64"]
            .as_str()
            .ok_or("edit replacement_base64")?,
    )?;
    Ok(Edit {
        span: parse_span(span)?,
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

fn encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn decode(text: &str) -> Result<Vec<u8>, String> {
    STANDARD.decode(text).map_err(|error| error.to_string())
}
