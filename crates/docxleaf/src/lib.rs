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
pub use options::Options;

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
    if doc::is_word_document(bytes) {
        let document = doc::read(bytes, &options.limits, options.embed_images)?;
        let rendered = document.to_markdown();
        let definitions = pictures::definitions(None, &document.pictures, &rendered.pictures)?;
        return Ok(with_definitions(rendered.text, &definitions));
    }
    let mut package = package::Package::open(bytes, &options.limits)?;
    let mut document = body::read(&mut package)?;
    if options.embed_images {
        pictures::embed(&mut document, &mut package)?;
    }
    let rendered = document.to_markdown();
    let definitions =
        pictures::definitions(Some(&mut package), &document.pictures, &rendered.pictures)?;
    Ok(with_definitions(rendered.text, &definitions))
}

fn with_definitions(mut text: String, definitions: &str) -> String {
    if !definitions.is_empty() {
        text.push('\n');
        text.push_str(definitions);
    }
    text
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
