//! docxleaf compiled to WebAssembly.
//!
//! Exposes two entry points to JavaScript:
//!
//! - [`docx_to_ast`]: parse a `.docx` byte blob into a Document AST as plain JS objects.
//! - [`docx_to_markdown`]: render a `.docx` byte blob to CommonMark text.
//!
//! Both take the file's bytes as a `Uint8Array` and never touch the filesystem, so documents
//! are parsed locally in the browser with no server round trip.

use docxleaf::{parse, to_markdown};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}

/// Parses DOCX bytes into a Document AST, returned as plain JS objects
/// (blocks, paragraphs, inlines, tables, lists, notes, comments, sections).
///
/// Returns a JS `Error` whose message describes why parsing failed (truncated file,
/// limit exceeded, unreadable part, ...).
#[wasm_bindgen]
pub fn docx_to_ast(bytes: &[u8]) -> Result<JsValue, JsValue> {
    let document = parse(bytes).map_err(|e| JsValue::from(format!("{e}")))?;
    serde_wasm_bindgen::to_value(&document).map_err(|e| JsValue::from(format!("{e}")))
}

/// Renders DOCX bytes as CommonMark with GitHub tables and footnotes.
#[wasm_bindgen]
pub fn docx_to_markdown(bytes: &[u8]) -> Result<String, JsValue> {
    to_markdown(bytes).map_err(|e| JsValue::from(format!("{e}")))
}

/// The crate version, for diagnostics.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}
