import sys
from docx import Document
from docx.enum.text import WD_BREAK
d = Document()
d.add_heading("Quarterly report", 0)
d.add_heading("Summary", level=1)
p = d.add_paragraph("Revenue grew ")
p.add_run("12%").bold = True
p.add_run(" while costs ")
p.add_run("fell").italic = True
p.add_run(".")
d.add_paragraph("First point", style="List Bullet")
d.add_paragraph("Second point", style="List Bullet")
d.add_paragraph("Nested point", style="List Bullet 2")
d.add_paragraph("Step one", style="List Number")
d.add_paragraph("Step two", style="List Number")
t = d.add_table(rows=3, cols=3)
for r, row in enumerate([["Region", "Q1", "Q2"], ["North", "10", "12"], ["South", "7", "9"]]):
    for c, v in enumerate(row):
        t.cell(r, c).text = v
d.add_paragraph().add_run().add_break(WD_BREAK.PAGE)
d.add_heading("Details", level=2)
d.add_paragraph("한글 문단과 special *chars* [x].")
d.save(sys.argv[1])
