# Fixtures

Each `.docx` here was written by a real tool, and its `.md` is the Markdown `docxleaf` must produce for it.

| File | Made by | Command |
| --- | --- | --- |
| `report.docx` | python-docx | `python report.py report.docx` |
| `review.docx` | python-docx 1.2 or later, for `add_comment` | `python review.py review.docx` |
| `libreoffice.docx` | LibreOffice 24.2 | `soffice --headless --convert-to docx libreoffice.fodt` |

After regenerating a `.docx`, write its `.md` with `cargo run --example to_markdown -- <file>.docx > <file>.md` and review the difference by hand.
