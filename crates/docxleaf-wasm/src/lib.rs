//! docxleaf compiled to WebAssembly.
//!
//! Exposes three entry points to JavaScript:
//!
//! - [`docx_to_ast`]: parse a `.docx` byte blob into a Document AST as plain JS objects.
//! - [`docx_to_markdown`]: render a `.docx` byte blob to CommonMark text (upstream defaults).
//! - [`docx_to_markdown_with_options`]: the same, with the output-shaping options below.
//!
//! Both take the file's bytes as a `Uint8Array` and never touch the filesystem, so documents
//! are parsed locally in the browser with no server round trip.
//!
//! # MarkdownOptions (JS object, all fields optional)
//!
//! - `imageStrategy`: `"embedded"` (default) | `"relativePath"` | `"omit"`
//!   - `embedded`: pictures are written as base64 data URIs, so the Markdown shows them on
//!     its own (`![alt][image-1]` + `[image-1]: data:image/png;base64,...`).
//!   - `relativePath`: the path inside the DOCX package, such as `word/media/image1.png`.
//!   - `omit`: pictures are skipped.
//! - `emitMathBlocks`: `false` (default) — a display equation is degraded to readable plain
//!   text (`\frac{a}{b}` renders as `a/b`) instead of a `$$…$$` block.
//! - `trim`: `true` (default) — strip leading and trailing blank lines.
//! - `normalizeLigatures`: `true` (default) — `ﬁ` is written as `fi`, `ﬂ` as `fl`, and so on.
//! - `keepPageMarkers`: accepted for forward compatibility; page markers are not emitted yet.

use docxleaf::{ImageStrategy, Options, to_markdown, to_markdown_with};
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
    let document = docxleaf::parse(bytes).map_err(|e| JsValue::from(format!("{e}")))?;
    serde_wasm_bindgen::to_value(&document).map_err(|e| JsValue::from(format!("{e}")))
}

/// Renders DOCX bytes as CommonMark with GitHub tables and footnotes.
///
/// Uses the upstream defaults: pictures as package paths, math blocks emitted, no trim,
/// no ligature normalization. Use [`docx_to_markdown_with_options`] to shape the output.
#[wasm_bindgen]
pub fn docx_to_markdown(bytes: &[u8]) -> Result<String, JsValue> {
    to_markdown(bytes).map_err(|e| JsValue::from(format!("{e}")))
}

/// Renders DOCX bytes as Markdown within the options of a JS object.
///
/// Missing fields take the defaults of [`docx_to_markdown_with_options`]'s documentation:
/// images embedded as base64, math blocks degraded to plain text, trimmed, ligatures
/// normalized.
#[wasm_bindgen]
pub fn docx_to_markdown_with_options(bytes: &[u8], options: JsValue) -> Result<String, JsValue> {
    let options = MarkdownOptions::from_js(&options)?;
    let rust_options = Options::default()
        .image_strategy(options.image_strategy)
        .emit_math_blocks(options.emit_math_blocks)
        .trim(options.trim)
        .normalize_ligatures(options.normalize_ligatures)
        .include_styles(options.include_styles);
    to_markdown_with(bytes, &rust_options).map_err(|e| JsValue::from(format!("{e}")))
}

/// The options accepted by [`docx_to_markdown_with_options`].
#[derive(Clone, Debug)]
pub struct MarkdownOptions {
    /// `"embedded"` (default) | `"relativePath"` | `"omit"`.
    pub image_strategy: ImageStrategy,
    /// Whether a display equation is written as a `$$…$$` block. Default `false`.
    pub emit_math_blocks: bool,
    /// Whether the output is trimmed of leading and trailing blank lines. Default `true`.
    pub trim: bool,
    /// Whether typographic ligatures are written as their plain letters. Default `true`.
    pub normalize_ligatures: bool,
    /// Whether styled text is written as inline HTML, such as
    /// `<span style="color:#FF0000">text</span>`. Default `false`.
    pub include_styles: bool,
}

impl MarkdownOptions {
    /// The defaults a consumer gets when it passes no options at all.
    fn default_js() -> Self {
        MarkdownOptions {
            image_strategy: ImageStrategy::Embedded,
            emit_math_blocks: false,
            trim: true,
            normalize_ligatures: true,
            include_styles: false,
        }
    }

    /// Reads the fields of a JS object; a missing or malformed field keeps the default.
    fn from_js(options: &JsValue) -> Result<Self, JsValue> {
        let mut out = Self::default_js();
        let Some(obj) = options.dyn_ref::<js_sys::Object>() else {
            return Ok(out);
        };
        // Read each field with an explicit closure so the borrow checker stays happy.
        if let Some(v) = js_field(obj, "imageStrategy") {
            if let Some(name) = v.as_string() {
                out.image_strategy = match name.as_str() {
                    "relativePath" => ImageStrategy::RelativePath,
                    "omit" => ImageStrategy::Omit,
                    _ => ImageStrategy::Embedded,
                };
            }
        }
        if let Some(v) = js_field(obj, "emitMathBlocks") {
            if let Some(emit) = v.as_bool() {
                out.emit_math_blocks = emit;
            }
        }
        if let Some(v) = js_field(obj, "trim") {
            if let Some(trim) = v.as_bool() {
                out.trim = trim;
            }
        }
        if let Some(v) = js_field(obj, "includeStyles") {
            if let Some(include) = v.as_bool() {
                out.include_styles = include;
            }
        }
        if let Some(v) = js_field(obj, "normalizeLigatures") {
            if let Some(normalize) = v.as_bool() {
                out.normalize_ligatures = normalize;
            }
        }
        Ok(out)
    }
}

/// Reads one field of a JS object as a `JsValue`, or `None` when it is absent.
fn js_field(obj: &js_sys::Object, key: &str) -> Option<JsValue> {
    js_sys::Reflect::get(obj, &JsValue::from_str(key))
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
}

/// The crate version, for diagnostics.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}
