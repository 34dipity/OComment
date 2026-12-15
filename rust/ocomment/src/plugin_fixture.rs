use std::path::Path;
use wit_component::{ComponentEncoder, StringEncoding, embed_component_metadata};
use wit_parser::{Resolve, UnresolvedPackage};

pub(crate) fn scanner_component(scan_body: &str, memory_pages: u32) -> Vec<u8> {
    let module_text = r#"(module
            (memory (export "memory") MEMORY_PAGES)
            (global $heap (mut i32) (i32.const 1024))
            (func (export "cabi_realloc")
                (param $old i32) (param $old-size i32) (param $align i32) (param $size i32)
                (result i32)
                (local $result i32)
                global.get $heap
                local.tee $result
                local.get $size
                i32.add
                global.set $heap
                local.get $result)
            (func (export "api-version") (result i32)
                i32.const 1)
            (func (export "scan")
                (param i32 i32 i32 i32 i32 i32 i32 i32) (result i32)
                SCAN_BODY)
            (func (export "cabi_post_scan") (param i32))
        )"#
    .replace("SCAN_BODY", scan_body)
    .replace("MEMORY_PAGES", &memory_pages.to_string());
    let mut module = wat::parse_str(module_text).unwrap();
    let mut resolve = Resolve::default();
    let package = resolve
        .push(
            UnresolvedPackage::parse(
                Path::new("ocomment-scanner.wit"),
                include_str!("../assets/ocomment-scanner.wit"),
            )
            .unwrap(),
        )
        .unwrap();
    let world = resolve.select_world(package, Some("scanner")).unwrap();
    embed_component_metadata(&mut module, &resolve, world, StringEncoding::UTF8).unwrap();
    ComponentEncoder::default()
        .module(&module)
        .unwrap()
        .validate(true)
        .encode()
        .unwrap()
}

pub(crate) fn comment_component(count: &str) -> Vec<u8> {
    span_component(count, 1..3, 0)
}

pub(crate) fn span_component(count: &str, span: std::ops::Range<usize>, kind: u8) -> Vec<u8> {
    let start = span.start;
    let end = span.end;
    scanner_component(
        &format!(
            r#"i32.const 512
            i32.const 0
            i32.store8
            i32.const 516
            i32.const 600
            i32.store
            i32.const 520
            {count}
            i32.store
            i32.const 600
            i64.const {start}
            i64.store
            i32.const 608
            i64.const {end}
            i64.store
            i32.const 616
            i32.const {kind}
            i32.store8
            i32.const 512"#
        ),
        1,
    )
}
