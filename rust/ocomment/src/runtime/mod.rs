//! Internal WebAssembly component runtime.

#![expect(
    clippy::wildcard_enum_match_arm,
    reason = "upstream-derived; a rule about this program's own decisions does not reach it"
)]

#[path = "wasm_component_layer/lib.rs"]
pub mod wasm_component_layer;
#[path = "wasm_runtime_layer/lib.rs"]
pub mod wasm_runtime_layer;
#[path = "wasmi_runtime_layer/lib.rs"]
pub mod wasmi_runtime_layer;
