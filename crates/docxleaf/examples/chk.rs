fn main() {
    let bytes = std::fs::read("crates/docxleaf/tests/corpus/markitdown/equations.docx").unwrap();
    let _ = docxleaf::to_markdown_with(&bytes, &docxleaf::Options::default().emit_math_blocks(false)).unwrap();
}
