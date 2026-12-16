//! Check the verification boundary of the core edit pipeline.

use std::collections::BTreeSet;
use syn::{ImplItem, Item, Type};

const MODULES: &[(&str, &str)] = &[
    ("edits", include_str!("../../ocomment-core/src/edits.rs")),
    (
        "transform",
        include_str!("../../ocomment-core/src/transform.rs"),
    ),
    ("style", include_str!("../../ocomment-core/src/style.rs")),
    ("reflow", include_str!("../../ocomment-core/src/reflow.rs")),
];

#[derive(Clone, Copy)]
enum Route {
    PositionMapping,
    SpanValue,
    Preservation,
    Bounds,
    TextFormatting,
    Delegates,
    VariableLayout,
    ExternalSpans,
}

impl Route {
    fn proof(self) -> Option<&'static str> {
        match self {
            Self::Bounds => Some("edit_validation_enforces_half_open_bounds"),
            Self::Preservation => Some("two_edits_preserve_untouched_bytes_up_to_eight"),
            Self::PositionMapping => Some("edits_on_both_sides_preserve_middle_offsets"),
            Self::SpanValue
            | Self::Delegates
            | Self::ExternalSpans
            | Self::VariableLayout
            | Self::TextFormatting => None,
        }
    }
}

const ROUTES: &[(Route, &[&str])] = &[
    (
        Route::PositionMapping,
        &[
            "edits::ByteSpan::contains",
            "edits::SourceMap::from_edits",
            "edits::SourceMap::original_to_output",
            "edits::SourceMap::output_to_original",
        ],
    ),
    (
        Route::SpanValue,
        &[
            "edits::ByteSpan::intersects",
            "edits::ByteSpan::is_empty",
            "edits::ByteSpan::len",
            "edits::ByteSpan::new",
        ],
    ),
    (
        Route::Preservation,
        &["edits::apply_batch", "edits::apply_edits"],
    ),
    (Route::Bounds, &["edits::validate_span"]),
    (
        Route::TextFormatting,
        &[
            "reflow::Marker::is_item",
            "reflow::Marker::none",
            "reflow::abbreviation_before",
            "reflow::continues_an_item",
            "reflow::ends_a_word",
            "reflow::ends_at_a_break",
            "reflow::ends_in_a_drawn_run",
            "reflow::fence_marker",
            "reflow::flush",
            "reflow::in_code_span",
            "reflow::is_aligned",
            "reflow::is_clause_ender",
            "reflow::is_closer",
            "reflow::is_rule",
            "reflow::is_sentence_ender",
            "reflow::join",
            "reflow::needs_a_space",
            "reflow::opens_a_link_reference",
            "reflow::opens_a_list_item",
            "reflow::opens_a_named_section",
            "reflow::opens_an_item",
            "reflow::reads_as_code",
            "reflow::reads_as_prose",
            "reflow::reflow",
            "reflow::sentences",
            "reflow::written_without_spaces",
            "style::RunMarker::line",
            "style::RunMarker::new",
            "style::continuation_prefix",
            "style::document_runs",
            "style::flush_block",
            "style::is_a_document",
            "style::is_block",
            "style::label",
            "style::line_start",
            "style::reflow_block",
            "style::reflow_run",
            "style::restyle",
            "style::run_terminator",
            "style::shared_tag",
            "style::space_after_marker",
            "style::take_apart",
            "style::trailing_whitespace",
            "style::trim_end",
        ],
    ),
    (
        Route::Delegates,
        &[
            "transform::PreparedScanner::scan_plugin_spans",
            "transform::PreparedScanner::scan_spans",
            "transform::PreparedScanner::transform",
            "transform::PreparedScanner::transform_plan",
            "transform::PreparedScanner::transform_spans_plan",
            "transform::TransformPlan::finish",
            "transform::TransformPlan::output",
            "transform::TransformPlan::source_map",
            "transform::plan_report",
            "transform::plan_rewrites",
            "transform::transform",
            "transform::transform_plan",
            "transform::transform_report",
            "transform::transform_spans",
        ],
    ),
    (
        Route::VariableLayout,
        &[
            "transform::advance_display_column",
            "transform::blank_start",
            "transform::collapse_created_blank_runs",
            "transform::column_edits",
            "transform::column_replacement",
            "transform::compact_edit",
            "transform::compact_edits",
            "transform::first_line_terminator",
            "transform::has_non_whitespace_neighbors",
            "transform::layout_edits",
            "transform::line_edits",
            "transform::line_is_blank",
            "transform::line_replacement",
            "transform::line_starts",
            "transform::line_tail",
            "transform::newline_sequence",
            "transform::ordinary_edits",
            "transform::plan_edits",
            "transform::preserve_documentation_gaps",
            "transform::preserve_gap",
            "transform::push_layout_edit",
            "transform::rewrite_edit",
            "transform::utf8_character",
        ],
    ),
    (Route::ExternalSpans, &["transform::external_report"]),
];

fn functions(module: &str, source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in syn::parse_file(source).unwrap().items {
        if let Item::Fn(function) = item {
            assert!(names.insert(format!("{module}::{}", function.sig.ident)));
        } else if let Item::Impl(block) = item {
            let Type::Path(receiver) = *block.self_ty else {
                panic!("unnamed receiver in {module}");
            };
            let ty = &receiver.path.segments.last().unwrap().ident;
            for member in block.items {
                if let ImplItem::Fn(method) = member {
                    assert!(names.insert(format!("{module}::{ty}::{}", method.sig.ident)));
                }
            }
        } else if let Item::Mod(child) = item {
            assert_eq!(child.ident, "tests");
        }
    }
    names
}

fn missing_proofs(inventory: &str) -> BTreeSet<&'static str> {
    let inventory: toml::Table = toml::from_str(inventory).unwrap();
    let proofs: BTreeSet<_> = inventory["harnesses"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["kind"].as_str() == Some("proof"))
        .map(|entry| entry["name"].as_str().unwrap())
        .collect();
    ROUTES
        .iter()
        .filter_map(|(route, _)| route.proof())
        .filter(|name| !proofs.contains(name))
        .collect()
}

#[test]
fn bounded_routes_require_a_current_proof() {
    let inventory = include_str!("../../../proofs/inventory.toml");
    assert!(missing_proofs(inventory).is_empty());
    let stale = "edit_validation_enforces_half_open_bounds";
    let changed = inventory.replace(stale, "removed_proof");
    assert_eq!(missing_proofs(&changed), BTreeSet::from([stale]));
    let probes = inventory.replace("kind = \"proof\"", "kind = \"counterexample\"");
    assert_eq!(missing_proofs(&probes).len(), 3);
}

#[test]
fn every_edit_function_has_one_verification_route() {
    let actual: BTreeSet<_> = MODULES
        .iter()
        .flat_map(|(module, source)| functions(module, source))
        .collect();
    let mut listed = BTreeSet::new();
    for (_, names) in ROUTES {
        for name in *names {
            assert!(listed.insert((*name).to_owned()), "duplicate entry {name}");
        }
    }
    assert_eq!(actual, listed);
}
