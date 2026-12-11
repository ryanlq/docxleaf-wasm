# Revision fixtures for the docx4j editor

*This document was built by docx4j (core-ts) for ED-005 section 13 and holds no revisions: Word makes them all. Do it twice, from this file each time: once in Word 2010, saved as revisions-word2010.docx, and once in Word 15, saved as revisions-word15.docx.*

*Before you start: File \> Options \> General, User name "Author A", Initials "AA" (in Word 15 also tick "Always use these values regardless of sign in to Office"). In Word 15, if the title bar says \[Compatibility Mode\], use File \> Info \> Convert first. Then Review \> Track Changes on, and in the change tracking options keep "Track moves" and "Track formatting" ticked.*

*Then do every step marked \[A\] in order; set the user name to "Author B" (initials "BB") and do every step marked \[B\]; set it back to "Author A" and do the steps marked \[A again\]. Revise only the black text, never a heading or these blue instructions. Accept and reject nothing. Save as a Word Document (.docx).*

## 1. Insertions and deletions by two authors

*\[A\] Type the word "very " before "lazy", and delete the word "old " with the space after it.*

*\[B\] Type the word "red " before "fox", and delete the words " at dawn" (keep the full stop).*

The quick brown fox jumps over the lazy dog near the old stone bridge at dawn.

## 2. An insertion deleted by another author

*\[A\] Type the word "green " before "field".*

*\[B\] Select the word "green " that Author A typed and delete it.*

Cows graze in the field beside the river.

## 3. A move

*\[A\] Triple-click the second paragraph below (it is selected with its paragraph mark), cut it (Ctrl+X), click at the start of the first paragraph below and paste (Ctrl+V). Word marks a move with a double strikethrough where the text was and a double underline where it went, in green. If it shows as an ordinary deletion and insertion, undo, check "Track moves", and try again, or drag the selected paragraph instead.*

The first paragraph of the move: it stays where it is.

The second paragraph of the move: it goes before the first.

The third paragraph of the move: it stays where it is.

## 4. Run formatting changed

*\[A\] Make the word "alpha" bold, the word "bravo" red (Font Color, Red), and the word "charlie" italic and underlined.*

The word alpha becomes bold, the word bravo becomes red, and the word charlie becomes italic and underlined.

## 5. Paragraph properties changed

*\[A\] Centre the first paragraph below (Ctrl+E), indent the second by one step (Increase Indent), and give the third the style Heading 2.*

Centre this paragraph.

Indent this paragraph by one step.

Give this paragraph the style Heading 2.

## 6. Paragraph marks inserted and deleted

*\[A\] Click right after the colon in the first paragraph below and press Enter. Then click at the very end of the second paragraph and press Delete, joining the third to it.*

Split this paragraph after the colon: the rest becomes a paragraph of its own.

Join this paragraph with the next one.

This is the paragraph it joins.

## 7. Table rows inserted and deleted

*\[A\] Click in the row "2", then Table Tools, Layout, Insert Below, and type "new" in each cell of the new row. Then click in the row "3" and use Layout, Delete, Delete Rows.*

| Row | Action | Note |
| --- | --- | --- |
| 1 | Keep | row one stays |
| 2 | Keep | a row is inserted below this one |
| 3 | Delete | this row is deleted |

The paragraph after the table of rows.

## 8. Table properties changed

*\[A\] Click in the table below and use Table Properties, Table, Alignment: Center. Then shade its top left cell yellow (Table Tools, Design, Shading).*

| Top left | Top right |
| --- | --- |
| Bottom left | Bottom right |

The paragraph after the table of properties.

## 9. Numbering changed

*\[A\] Select the three numbered items below and click Bullets, so the list becomes a bulleted one.*

1. The first numbered item.
2. The second numbered item.
3. The third numbered item.

The paragraph after the list.

## 10. Inline items inserted and deleted

*\[A\] Delete the tab between "Left" and "right". Put a line break (Shift+Enter) after the word "break". Insert a footnote at the end of the last sentence (References, Insert Footnote) and type "A tracked footnote." in it.*

Left	right: the tab between them is deleted. A line break goes after the word break here. The footnote goes at the end of this sentence.

## 11. Comments (Word 15; in Word 2010 only the two comments)

*\[A\] Select the first sentence below, Review, New Comment, and type "A: the first comment."*

*\[B\] Reply to Author A's comment (the Reply button in the comment, Word 15 only) with "B: the reply." Then select the second sentence, New Comment, and type "B: a comment of B's own."*

*\[A again\] Right-click Author B's reply and choose Mark Comment Done (Word 15 only).*

Author A comments on this sentence, and Author B answers. Author B comments on this sentence alone.

## 12. Section properties changed

*\[A\] Page Layout (Layout in Word 15), Margins, Narrow.*

The last paragraph of the document.
