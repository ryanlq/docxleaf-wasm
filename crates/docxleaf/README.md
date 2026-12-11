# docxleaf

[![CI](https://github.com/mathbook3948/docxleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/docxleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/docxleaf.svg)](https://crates.io/crates/docxleaf)
[![Documentation](https://docs.rs/docxleaf/badge.svg)](https://docs.rs/docxleaf)
[![License](https://img.shields.io/crates/l/docxleaf)](#license)

English | [한국어](https://github.com/mathbook3948/docxleaf/blob/main/README.ko.md)

A DOCX to Markdown converter in pure Rust.

docxleaf is for programs that need to know what a Word document says and how it is organized, such as a search index or a tool for a language model. It turns a `.docx` into CommonMark with GitHub tables and footnotes, keeping the structure you see in Word. It does not render or edit documents. It takes one function call, depends on two small crates (`quick-xml` and `miniz_oxide`), and has no unsafe code.

A section of a real Word document and the Markdown docxleaf gives for it, unedited:

<table>
<tr>
<th>Input DOCX</th>
<th>docxleaf output</th>
</tr>
<tr>
<td width="440" valign="top"><img src="https://raw.githubusercontent.com/mathbook3948/docxleaf/main/.github/assets/showcase.png" alt="The section A word about Jaxb of the docx4j Getting Started guide: a heading, two bulleted lists with an indented note, and a three-column table whose rows hold several lines, running onto a second page" width="420"></td>
<td width="420" valign="top">

## <a id="_Toc6203451051"></a>A word about Jaxb

docx4j uses JAXB to marshall and unmarshall the XML parts in a docx/pptx/xlsx.

Docx4j supports 2 major JAXB implementations:

- the Sun/Oracle/"Reference" implementation; to use this you need docx4j-JAXB-ReferenceImpl

  You can also use the JAXB reference implementation (eg v2.2.4).  If you want to use that in preference to the version included in the JDK, do so using the endorsed directory mechanism.

- Moxy.  To use this, you need docx4j-JAXB-MOXy.

There is also:

- the JAXB in Java 8 implementation; to use this, you need the docx4j-JAXB-Internal jar. You can also use this with Java 9.  But not Java 11, since Java 11 does not ship JAXB anymore.
- IBM's (in WebSphere).  By default, WebSphere uses com.ibm.xml.xlxp2.jaxb, which has the concept of fallback/ MarshallerProxy.  The actual implementation it uses is in com.ibm.jaxb.tools.jar.

This table shows which docx4j versions align with JAXB spec versions:

| **JAXB version** | **Namespace** | **Docx4j version** |
| --- | --- | --- |
| JAXB 4.0 | jakarta.xml.bind | Docx4j 17.0.x<br>Docx4j 11.5.x |
| JAXB 3.0 | jakarta.xml.bind | Docx4j 11.4.x |
| JAXB 2.x | javax.xml.bind | Docx4j to 11.3.2<br>Docx4j 8.x |

</td>
</tr>
</table>

The document is docx4j's own guide, [Docx4j - Getting Started](https://github.com/plutext/docx4j/blob/568acb417123/docs/Docx4j_GettingStarted.docx), under the [Apache License 2.0](https://github.com/plutext/docx4j/blob/568acb417123/LICENSE). The picture is LibreOffice's layout of the section, which runs over a page break. The file and the script that remakes this example are in [.github/assets](https://github.com/mathbook3948/docxleaf/tree/main/.github/assets).

```sh
cargo add docxleaf
```

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("report.docx")?;
    print!("{}", docxleaf::to_markdown(&bytes)?);
    Ok(())
}
```

docxleaf needs Rust 1.100 or newer. To try it on a file from a clone, run `cargo run --example to_markdown -- report.docx`.

## What it reads

A short review draft with a header, a comment, a quote, a nested numbered list, a merged table cell, and two pages comes out as:

```markdown
<!-- page 1 -->

<!-- header -->

Draft for review

<!-- /header -->

# Design review

The cache **must**[^c1] be cleared before each run.

> Keep it simple.

Superscript x<sup>2</sup> and caps NOTE

1. Open question
2. Second question
   1. A detail

| Wide |  |
| --- | --- |
| left | right |

<!-- page 2 -->

<!-- header -->

Appendix

<!-- /header -->

# Appendix

End.

[^c1]: **Mina**: Is this still true?
```

- **Text and structure:** headings and the document title, paragraphs, bold, italic, strikethrough, underline as `<u>`, highlight as `<mark>`, superscript and subscript, block quotes, and code blocks and inline code by style or monospace font.
- **Lists:** bulleted and numbered lists with the labels Word computes, such as `iii)` or `2.1`, nested by level and indentation.
- **Tables:** GitHub tables. A merged cell is shown once (a short row label repeats in each row it spans), lists inside a cell become inline `<ul>` and `<ol>`, and a nested table becomes inline HTML with `colspan` and `rowspan`.
- **Links and notes:** hyperlinks, links to bookmarks with `<a id>` anchors (so a table of contents still works), footnotes, endnotes, and comments as footnotes beside the text they mark.
- **Pages:** a marker where the file records a new page, with that page's header and footer and its `PAGE` and `NUMPAGES` numbers filled in.
- **Everything else:** equations as LaTeX, text boxes, SmartArt as a list, charts as a table of their data, images by their alt text and path, ruby (furigana), and `Symbol` and `Wingdings` characters as Unicode.
- **Tracked changes** read as if accepted, and hidden text is left out.
- **Older `.doc` files** from Word 97 to 2003 read through the same functions, and so do Word 6 and Word 95 files. For now that covers their text, headings, lists, tables, character formatting, footnotes, endnotes, comments, headers and footers, links and bookmarks, text boxes, pictures, equations as LaTeX, page and section breaks, and field results.

Colors, fonts, sizes, and layout are left out on purpose, and so are the image files unless you ask for them with `Options::embed_images(true)`. Each picture is then written once at the end as a `data:` URI that every use refers to, as `![alt][image-1]`. That is meant for language models and your own renderer: GitHub's preview does not show data URIs. The full list of what is read and how is in [docs/architecture/reading.md](https://github.com/mathbook3948/docxleaf/blob/main/docs/architecture/reading.md).

## Untrusted files

A DOCX file is untrusted input. docxleaf never panics on one, and its time and output grow linearly with the file, even for files built to blow up. `Limits` caps how much it decompresses, how much memory the parsed XML holds, and how deep that XML nests. Pass your own limits through `Options` to `to_markdown_with`. A failure is an `Error` whose `ErrorKind` says what went wrong, such as a password-protected file or a `.doc` older than Word 6. The `upload` example shows both, and its `--embed-images` flag turns on `Options::embed_images`:

```sh
cargo run --example upload -- report.docx
```

Every change is tested against the sample files of mammoth.js, python-docx, docx2python, Apache POI, docx4j, and markitdown with their expected Markdown, and CI reads all 1675 DOCX files and 174 `.doc` files from those projects for panics and timeouts on every change to the reader and once a week. See [tests/corpus](https://github.com/mathbook3948/docxleaf/tree/main/crates/docxleaf/tests/corpus).

docxleaf is in early development, and its API may change before 1.0.

## Performance

Converting the same generated files to Markdown on one machine. The first three rows are the median of repeated conversions in one warm process, with the peak memory of a separate process that converts once; pandoc cannot run in a loop, so it shows only memory there. The last three rows run every tool as a fresh process, so they include start-up time and are the like-for-like comparison.

| Input | docxleaf | mammoth.js | markitdown | pandoc | docx2python | docling |
| --- | --- | --- | --- | --- | --- | --- |
| One page | 3.8 ms, 3.9 MiB | 9.4 x slower, 75 MiB | 31 x slower, 107 MiB | n/a (whole process only), 116 MiB | 1.2 x slower, 24 MiB | 4.7 x slower, 653 MiB |
| 300-page report | 34.4 ms, 12.0 MiB | 13 x slower, 241 MiB | 87 x slower, 172 MiB | n/a (whole process only), 241 MiB | 54 x slower, 77 MiB | 98 x slower, 715 MiB |
| 200 tables | 110.6 ms, 39.1 MiB | 13 x slower, 738 MiB | 122 x slower, 391 MiB | n/a (whole process only), 523 MiB | 80 x slower, 245 MiB | 62 x slower, 786 MiB |
| One page, a fresh process | 5 ms | 147 ms, 28 x slower | 451 ms, 85 x slower | 103 ms, 19 x slower | 66 ms, 12 x slower | 3233 ms, 606 x slower |
| 300-page report, a fresh process | 38 ms | 641 ms, 17 x slower | 3312 ms, 86 x slower | 1743 ms, 45 x slower | 1907 ms, 50 x slower | 6397 ms, 166 x slower |
| 200 tables, a fresh process | 124 ms | 1765 ms, 14 x slower | 13443 ms, 109 x slower | 4316 ms, 35 x slower | 8887 ms, 72 x slower | 9872 ms, 80 x slower |

Pandoc cannot report its own memory, so a small launcher measures it, and the launcher's own peak of about 12 MiB is a floor under every launcher value.

Speed says nothing about whether the output is right, so the same run also converts one small file per feature, each with a known right answer, and checks every tool's Markdown. 19 features are the ones docxleaf was built for. The other 16 come from what other tools advertise (mainly the mammoth.js README and the pandoc manual) and from the ECMA-376 specification.

| Features passed | docxleaf | mammoth.js | markitdown | pandoc | python-docx | docx2python | docling |
| --- | --- | --- | --- | --- | --- | --- | --- |
| docxleaf's own 19 | 19 | 12 | 11 | 14 | 2 | 9 | 11 |
| 16 from other tools and the specification | 16 | 5 | 6 | 15 | 0 | 1 | 6 |
| All 35 | 35 | 17 | 17 | 29 | 2 | 10 | 17 |

Small caps, underline, and nested tables pass as inline HTML, and the embedded image passes only with `Options::embed_images(true)`. The python-docx column is a plain-text reader written for the benchmark, not a converter. docling writes heading level n as level n + 1, so its heading row fails on level alone. The feature set was chosen by the docxleaf authors, so read it as a map of what each tool handles, not a ranking.

The per-feature table, each tool's output, the machine, the versions, and how memory was measured are in [bench/results.md](https://github.com/mathbook3948/docxleaf/blob/main/bench/results.md) and [bench/README.md](https://github.com/mathbook3948/docxleaf/blob/main/bench/README.md). Rerun everything with `python3 bench/run.py`.

## Contributing

The most useful help is a bug report with a DOCX file that reads wrong. [CONTRIBUTING.md](https://github.com/mathbook3948/docxleaf/blob/main/.github/CONTRIBUTING.md) explains how to build and test. Report a file that crashes, hangs, or exhausts memory privately, as [SECURITY.md](https://github.com/mathbook3948/docxleaf/blob/main/.github/SECURITY.md) explains. Changes are listed in [CHANGELOG.md](https://github.com/mathbook3948/docxleaf/blob/main/CHANGELOG.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/docxleaf/blob/main/LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/docxleaf/blob/main/LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
