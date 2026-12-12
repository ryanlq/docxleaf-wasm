//! Reads DOCX files into Markdown.
//!
//! [`to_markdown`] reads a DOCX file and renders its headings, paragraphs, lists, tables, links,
//! images, and notes as CommonMark with GitHub tables and footnotes. [`to_markdown_with`] does the
//! same within the [`Options`] it is given, which can also embed the pictures. Both also read the
//! binary `.doc` files of Word 97 to 2003.
//!
//! ```no_run
//! let bytes = std::fs::read("report.docx")?;
//! let text = docxleaf::to_markdown(&bytes)?;
//! println!("{text}");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A DOCX file is untrusted input. Reading one never panics, and [`Limits`] bounds the memory and
//! nesting it may take.

#![warn(missing_docs)]

mod anchors;
mod binding;
mod body;
mod cfb;
mod dates;
mod doc;
mod error;
#[cfg(test)]
mod fixture;
mod flat;
mod grid;
mod html;
mod limits;
mod lists;
mod markdown;
mod math;
pub mod model;
mod numbering;
mod options;
mod package;
mod pages;
mod pictures;
mod rtf;
mod styles;
mod symbols;
mod xml;
mod zip;

pub use error::Error;
pub use error::ErrorKind;
pub use limits::Limits;
pub use model::Document;
pub use options::{ImageStrategy, Options, RenderFlags};

/// Reads a DOCX file and returns its [`Document`] AST without rendering Markdown.
///
/// This is the entry point for consumers that want the structure of the document: blocks,
/// inlines, tables, lists, notes, comments, headers and footers, and sections. Pictures are
/// referenced by part name and are not embedded.
pub fn parse(bytes: &[u8]) -> Result<Document, Error> {
    parse_with(bytes, &Options::default())
}

/// The same as [`parse`] within `options`.
pub fn parse_with(bytes: &[u8], options: &Options) -> Result<Document, Error> {
    if doc::is_word_document(bytes) {
        return doc::read(bytes, &options.limits, options.embed_images);
    }
    let mut package = package::Package::open(bytes, &options.limits)?;
    body::read(&mut package)
}

/// Reads a DOCX file with the default [`Options`] and renders it as Markdown.
pub fn to_markdown(bytes: &[u8]) -> Result<String, Error> {
    to_markdown_with(bytes, &Options::default())
}

/// Reads a DOCX file and renders it as Markdown within `options`, failing with
/// [`ErrorKind::LimitExceeded`] once it passes their [`Limits`].
pub fn to_markdown_with(bytes: &[u8], options: &Options) -> Result<String, Error> {
    let flags = RenderFlags {
        emit_math_blocks: options.emit_math_blocks,
        image_strategy: options.image_strategy,
        include_styles: options.include_styles,
    };
    // The embed_images builder of the upstream project asks for the same thing as the
    // Embedded strategy.
    let embed = options.embed_images || options.image_strategy == ImageStrategy::Embedded;
    if doc::is_word_document(bytes) {
        let document = doc::read(bytes, &options.limits, embed)?;
        let rendered = document.to_markdown(flags);
        if embed {
            let definitions = pictures::definitions(None, &document.pictures, &rendered.pictures)?;
            return Ok(finalize(rendered.text, &definitions, options));
        }
        return Ok(finalize(rendered.text, "", options));
    }
    let mut package = package::Package::open(bytes, &options.limits)?;
    let mut document = body::read(&mut package)?;
    if embed {
        pictures::embed(&mut document, &mut package)?;
    }
    let rendered = document.to_markdown(flags);
    let definitions =
        pictures::definitions(Some(&mut package), &document.pictures, &rendered.pictures)?;
    Ok(finalize(rendered.text, &definitions, options))
}

/// Applies the text-level options to the rendered Markdown.
fn finalize(mut text: String, definitions: &str, options: &Options) -> String {
    if options.normalize_ligatures {
        text = normalize_ligatures(&text);
    }
    if options.trim {
        let trimmed = text.trim();
        text = if trimmed.is_empty() {
            String::new()
        } else {
            trimmed.to_string()
        };
    }
    if !definitions.is_empty() {
        text.push('\n');
        text.push_str(definitions);
    }
    text
}

/// Replaces typographic ligatures with the letters they stand for.
fn normalize_ligatures(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{fb00}' => out.push_str("fi"),
            '\u{fb01}' => out.push_str("fl"),
            '\u{fb02}' => out.push_str("ff"),
            '\u{fb03}' => out.push_str("ffi"),
            '\u{fb04}' => out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => out.push_str("st"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
#[path = "alt_chunks.test.rs"]
mod alt_chunks;

#[cfg(test)]
#[path = "embedded_equations.test.rs"]
mod embedded_equations;

#[cfg(test)]
#[path = "data_binding.test.rs"]
mod data_binding;

#[cfg(test)]
#[path = "broken_parts.test.rs"]
mod broken_parts;

#[cfg(test)]
#[path = "main_root.test.rs"]
mod main_root;

#[cfg(test)]
#[path = "unknown_elements.test.rs"]
mod unknown_elements;

#[cfg(test)]
#[path = "word_reading.test.rs"]
mod word_reading;

#[cfg(test)]
#[path = "lib.test.rs"]
mod tests;
