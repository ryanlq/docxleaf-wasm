import sys
from docx import Document
from docx.enum.section import WD_SECTION
d = Document()
sec = d.sections[0]
sec.header.paragraphs[0].text = "Draft for review"
d.add_heading("Design review", 1)
p = d.add_paragraph("The cache ")
r = p.add_run("must")
r.bold = True
p.add_run(" be cleared before each run.")
d.add_comment(r, text="Is this still true?", author="Mina", initials="M")
q = d.add_paragraph("Keep it simple.", style="Quote")
c = d.add_paragraph("Superscript x")
c.add_run("2").font.superscript = True
c.add_run(" and caps ")
c.add_run("note").font.all_caps = True
d.add_paragraph("Open question", style="List Number")
d.add_paragraph("Second question", style="List Number")
d.add_paragraph("A detail", style="List Number 2")
t = d.add_table(rows=2, cols=2)
t.cell(0, 0).merge(t.cell(0, 1)).text = "Wide"
t.cell(1, 0).text = "left"
t.cell(1, 1).text = "right"
new = d.add_section(WD_SECTION.NEW_PAGE)
new.header.is_linked_to_previous = False
new.header.paragraphs[0].text = "Appendix"
d.add_heading("Appendix", 1)
d.add_paragraph("End.")
d.save(sys.argv[1])
