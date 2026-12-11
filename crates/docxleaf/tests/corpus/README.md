# Reference corpus

Each `.docx` or `.doc` here is a test file of another DOCX library, copied unchanged under that library's license. Its `.md` is the Markdown `docxleaf` produces for it, reviewed by hand, and its `.error` is the error kind it reads as instead. The `corpus` test reads every file and compares.

After a change to the output, write the `.md` again with `cargo run --example to_markdown -- <file> > <file>.md` and review the difference by hand.

`sweep.sh` clones every library below at its commit and reads every `.docx` and `.doc` in it, failing on a panic or a run past ten seconds. The `corpus` workflow runs it in CI.

## Libraries

| Folder | Library | Commit | License |
| --- | --- | --- | --- |
| `mammoth` | [mammoth.js](https://github.com/mwilliamson/mammoth.js) | `46b90953765e` | BSD-2-Clause, in `licenses/mammoth.js-LICENSE` |
| `markitdown` | [markitdown](https://github.com/microsoft/markitdown) | `06dd724d5ea9` | MIT, in `licenses/markitdown-LICENSE` |
| `python-docx` | [python-docx](https://github.com/python-openxml/python-docx) | `e45454602b53` | MIT, in `licenses/python-docx-LICENSE` |
| `docx2python` | [docx2python](https://github.com/ShayHill/docx2python) | `66b1ae3e24ff` | MIT, in `licenses/docx2python-LICENSE` |
| `poi` | [Apache POI](https://github.com/apache/poi) | `2e87c6f045a2` | Apache-2.0, in `licenses/poi-LICENSE`, `licenses/poi-NOTICE` |
| `docx4j` | [docx4j](https://github.com/plutext/docx4j) | `568acb417123` | Apache-2.0, in `licenses/docx4j-LICENSE` |

## Files

| File | Path in the library |
| --- | --- |
| `mammoth/comments.docx` | `test/test-data/comments.docx` |
| `mammoth/embedded-style-map.docx` | `test/test-data/embedded-style-map.docx` |
| `mammoth/empty.docx` | `test/test-data/empty.docx` |
| `mammoth/endnotes.docx` | `test/test-data/endnotes.docx` |
| `mammoth/external-picture.docx` | `test/test-data/external-picture.docx` |
| `mammoth/footnote-hyperlink.docx` | `test/test-data/footnote-hyperlink.docx` |
| `mammoth/footnotes.docx` | `test/test-data/footnotes.docx` |
| `mammoth/simple-list.docx` | `test/test-data/simple-list.docx` |
| `mammoth/single-paragraph.docx` | `test/test-data/single-paragraph.docx` |
| `mammoth/strict-format.docx` | `test/test-data/strict-format.docx` |
| `mammoth/strikethrough.docx` | `test/test-data/strikethrough.docx` |
| `mammoth/tables.docx` | `test/test-data/tables.docx` |
| `mammoth/text-box.docx` | `test/test-data/text-box.docx` |
| `mammoth/tiny-picture-target-base-relative.docx` | `test/test-data/tiny-picture-target-base-relative.docx` |
| `mammoth/tiny-picture.docx` | `test/test-data/tiny-picture.docx` |
| `mammoth/underline.docx` | `test/test-data/underline.docx` |
| `mammoth/utf8-bom.docx` | `test/test-data/utf8-bom.docx` |
| `markitdown/equations.docx` | `packages/markitdown/tests/test_files/equations.docx` |
| `markitdown/rlink.docx` | `packages/markitdown/tests/test_files/rlink.docx` |
| `markitdown/test.docx` | `packages/markitdown/tests/test_files/test.docx` |
| `markitdown/test_with_comment.docx` | `packages/markitdown/tests/test_files/test_with_comment.docx` |
| `python-docx/blk-paras-and-tables.docx` | `features/steps/test_files/blk-paras-and-tables.docx` |
| `python-docx/comments-rich-para.docx` | `features/steps/test_files/comments-rich-para.docx` |
| `python-docx/doc-odd-even-hdrs.docx` | `features/steps/test_files/doc-odd-even-hdrs.docx` |
| `python-docx/par-hyperlinks.docx` | `features/steps/test_files/par-hyperlinks.docx` |
| `python-docx/par-rendered-page-breaks.docx` | `features/steps/test_files/par-rendered-page-breaks.docx` |
| `python-docx/sct-first-page-hdrftr.docx` | `features/steps/test_files/sct-first-page-hdrftr.docx` |
| `python-docx/tbl-having-tables.docx` | `features/steps/test_files/tbl-having-tables.docx` |
| `python-docx/txt-font-highlight-color.docx` | `features/steps/test_files/txt-font-highlight-color.docx` |
| `docx2python/check_drop_my.docx` | `tests/resources/check_drop_my.docx` |
| `docx2python/checked-true-false.docx` | `tests/resources/checked-true-false.docx` |
| `docx2python/created-in-pages-bulleted-lists.docx` | `tests/resources/created-in-pages-bulleted-lists.docx` |
| `docx2python/created-in-pages-paragraphs-only.docx` | `tests/resources/created-in-pages-paragraphs-only.docx` |
| `docx2python/pic_alt_text.docx` | `tests/resources/pic_alt_text.docx` |
| `docx2python/test-docx2python-conversion-google_docs.docx` | `tests/resources/test-docx2python-conversion-google_docs.docx` |
| `poi/55733.docx` | `test-data/document/55733.docx` |
| `poi/58618.docx` | `test-data/document/58618.docx` |
| `poi/61470.docx` | `test-data/document/61470.docx` |
| `poi/61787.docx` | `test-data/document/61787.docx` |
| `poi/Bug60341.docx` | `test-data/document/Bug60341.docx` |
| `poi/Bug66988.docx` | `test-data/document/Bug66988.docx` |
| `poi/NoHeadFoot.docx` | `test-data/document/NoHeadFoot.docx` |
| `poi/bug66312.docx` | `test-data/document/bug66312.docx` |
| `poi/bug69628.docx` | `test-data/document/bug69628.docx` |
| `poi/checkboxes.docx` | `test-data/document/checkboxes.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-4791943399604224.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-4791943399604224.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-4959857092198400.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-4959857092198400.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-4961551840247808.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-4961551840247808.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5166796835258368.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5166796835258368.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5313273089884160.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5313273089884160.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5564805011079168.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5564805011079168.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5569740188549120.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-5569740188549120.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6061520554164224.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6061520554164224.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6120975439364096.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6120975439364096.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6442791109263360.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6442791109263360.docx` |
| `poi/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6733884933668864.docx` | `test-data/document/clusterfuzz-testcase-minimized-POIXWPFFuzzer-6733884933668864.docx` |
| `poi/crash-517626e815e0afa9decd0ebb6d1dee63fb9907dd.docx` | `test-data/document/crash-517626e815e0afa9decd0ebb6d1dee63fb9907dd.docx` |
| `poi/Bug44431.doc` | `test-data/document/Bug44431.doc` |
| `poi/Bug45877.doc` | `test-data/document/Bug45877.doc` |
| `poi/endingnote.doc` | `test-data/document/endingnote.doc` |
| `poi/footnote.doc` | `test-data/document/footnote.doc` |
| `poi/Lists.doc` | `test-data/document/Lists.doc` |
| `poi/PasswordProtected.doc` | `test-data/document/PasswordProtected.doc` |
| `poi/TestChineseProperties.doc` | `test-data/hpsf/TestChineseProperties.doc` |
| `poi/Word6.doc` | `test-data/document/Word6.doc` |
| `poi/innertable.doc` | `test-data/document/innertable.doc` |
| `poi/page-break.doc` | `test-data/document/page-break.doc` |
| `docx4j/2010-mcAlternateContent-MDP.docx` | `docx4j-core-tests/src/test/resources/2010/2010-mcAlternateContent-MDP.docx` |
| `docx4j/bind-props.docx` | `docx4j-core-tests/src/test/resources/text-extraction/bind-props.docx` |
| `docx4j/br-5-hyperlink.docx` | `docx4j-core-tests/src/test/resources/br-placement/br-5-hyperlink.docx` |
| `docx4j/br-6-cell.docx` | `docx4j-core-tests/src/test/resources/br-placement/br-6-cell.docx` |
| `docx4j/comment-cards.docx` | `docx4j-core-tests/src/test/resources/revisions/cr068/comment-cards.docx` |
| `docx4j/emphasis-marks.docx` | `docx4j-core-tests/src/test/resources/runprops/word365/emphasis-marks.docx` |
| `docx4j/extraction-probe-html.docx` | `docx4j-core-tests/src/test/resources/text-extraction/phase0/extraction-probe-html.docx` |
| `docx4j/mc-txbx-block.docx` | `docx4j-core-tests/src/test/resources/mc-fun/mc-txbx-block.docx` |
| `docx4j/revisions-base.docx` | `docx4j-core-tests/src/test/resources/revisions/editor/revisions/revisions-base.docx` |
| `docx4j/store-not-read-intact.docx` | `docx4j-core-tests/src/test/resources/text-extraction/broken-part/store-not-read-intact.docx` |
| `docx4j/text-control-multiline.docx` | `docx4j-core-tests/src/test/resources/OpenDoPE/text-control-multiline.docx` |
| `docx4j/tg1-styles.docx` | `docx4j-core-tests/src/test/resources/styles/toggle-w1/tg1-styles.docx` |
| `docx4j/tg2-defaults.docx` | `docx4j-core-tests/src/test/resources/styles/toggle-w1/tg2-defaults.docx` |
