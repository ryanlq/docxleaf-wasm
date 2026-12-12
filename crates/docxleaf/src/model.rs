/// A parsed DOCX file: the blocks of its main body, then its footnotes and endnotes.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// The body in reading order.
    pub blocks: Vec<Block>,
    /// The footnotes and endnotes that the body refers to, in the order of their first reference.
    pub notes: Vec<Note>,
    /// The comments that the document shows, in the order of their first reference. A reply is
    /// inside the comment it answers.
    pub comments: Vec<Comment>,
    /// The content of every header and footer part, each read once.
    pub running: Vec<Vec<Block>>,
    /// The sections in order, each with the headers and footers it uses.
    pub sections: Vec<Section>,
    /// Whether even-numbered pages use their own headers and footers.
    pub even_and_odd_headers: bool,
    /// The pictures that [`ImageTarget::Embedded`] points at, each part once.
    pub pictures: Vec<Picture>,
}

/// A picture that the Markdown embeds as a data URI.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    /// Where its bytes are.
    pub source: PictureSource,
    /// The MIME type of its data URI.
    pub mime: &'static str,
}

/// Where the bytes of a [`Picture`] are.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PictureSource {
    /// A part in the package, by name, read when the Markdown is written.
    Part(String),
    /// The bytes themselves, as a `.doc` file stores them.
    Bytes(Vec<u8>),
}

/// Where an image's picture is.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ImageTarget {
    /// A URL outside the package.
    External(String),
    /// A part in the package, by name.
    Part(String),
    /// The picture at this index of [`Document::pictures`], which the Markdown embeds.
    Embedded(usize),
}

impl Document {
    /// Renders the document as CommonMark with GitHub tables and footnotes.
    pub(crate) fn to_markdown(
        &self,
        flags: crate::options::RenderFlags,
    ) -> crate::markdown::Rendered {
        crate::markdown::render(self, flags)
    }
}

/// A block of the body, a table cell, or a note.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Block {
    /// A paragraph, heading, or list item.
    Paragraph(Paragraph),
    /// A table.
    Table(Table),
    /// The start of a new page, where the file records one: a page break before a paragraph, a
    /// section that starts a new page, or a page boundary that the program which last saved the
    /// file laid out. It starts a page only when the page before it has content.
    PageBreak,
    /// A page break the author typed, which starts a page even when the page before it is empty.
    ManualPageBreak,
    /// A page break that starts a page only when the page before it has content, like
    /// [`Block::PageBreak`], and that the new page must show a number of the given parity, so a
    /// blank page comes first when the number it would show has the other parity.
    ParityBreak(Parity),
    /// The end of a section. The blocks after it belong to the next section.
    SectionEnd,
    /// The list label of the heading that the next paragraph is, at its heading level, which a
    /// page number can show as its chapter.
    Chapter {
        /// The heading level, 1 to 6.
        level: u8,
        /// The label without its trailing period, at most 64 characters.
        label: String,
    },
    /// A display equation, as LaTeX.
    Math(String),
}

/// Whether a page number is odd or even.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Parity {
    /// Odd page numbers.
    Odd,
    /// Even page numbers.
    Even,
}

impl Parity {
    /// Whether `number` has this parity.
    pub(crate) fn holds_for(self, number: u32) -> bool {
        match self {
            Parity::Odd => !number.is_multiple_of(2),
            Parity::Even => number.is_multiple_of(2),
        }
    }
}

/// A paragraph and the role its style or numbering gives it.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Paragraph {
    /// What the paragraph is.
    pub role: Role,
    /// Its content.
    pub inlines: Vec<Inline>,
    /// The horizontal alignment, from `w:jc` or the paragraph style.
    #[serde(default, skip_serializing_if = "crate::model::is_left_alignment")]
    pub alignment: Alignment,
    /// Space before the paragraph, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_before: Option<u32>,
    /// Space after the paragraph, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_after: Option<u32>,
    /// The line height, in twentieths of a point. `None` for single spacing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<u32>,
    /// The left indent, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent_left: Option<u32>,
    /// The right indent, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent_right: Option<u32>,
    /// The first-line indent, in twentieths of a point; negative for a hanging indent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent_first_line: Option<i32>,
}

/// The horizontal alignment of a paragraph.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    /// Flush left.
    #[default]
    Left,
    /// Centered.
    Center,
    /// Flush right.
    Right,
    /// Justified.
    Justify,
    /// Distributed across the line.
    Distribute,
}

pub(crate) fn is_left_alignment(alignment: &Alignment) -> bool {
    matches!(alignment, Alignment::Left)
}

impl Default for Paragraph {
    fn default() -> Self {
        Self {
            role: Role::Body,
            inlines: Vec::new(),
            alignment: Alignment::default(),
            space_before: None,
            space_after: None,
            line_height: None,
            indent_left: None,
            indent_right: None,
            indent_first_line: None,
        }
    }
}

/// What a paragraph is.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// Body text.
    Body,
    /// The document's title, from the `Title` style.
    Title,
    /// A block quotation, from the `Quote` or `Intense Quote` style.
    Quote,
    /// A line of code, from a code or preformatted style.
    Code,
    /// A heading of level 1 to 6, from `Heading 1` down.
    Heading {
        /// The level, 1 for the top.
        level: u8,
        /// The list label Word shows before it, such as `2.` or `Article I`.
        label: Option<String>,
    },
    /// A paragraph with no marker that continues the list item at a depth, as an unnumbered
    /// paragraph indented to that item's text does in Word.
    Continuation {
        /// The depth of the item it continues.
        depth: u8,
    },
    /// An item of a list, at a depth that counts from 0.
    ListItem {
        /// The nesting depth, 0 for the outermost list.
        depth: u8,
        /// The marker before the item.
        marker: Marker,
    },
}

/// The marker that Word shows before a list item.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Marker {
    /// A bullet.
    Bullet,
    /// A plain decimal number followed by a period, such as `3.`.
    Number(u32),
    /// Any other label, as Word shows it, such as `(a)`, `iv.`, or `1.2.`.
    Label(String),
}

/// A table, row by row.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    /// The rows from the top.
    pub rows: Vec<Row>,
    /// The width of the table, in twentieths of a point. `None` for the automatic width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The alignment of the table on the page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignment: Option<Alignment>,
    /// The default inner margin of a cell, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell_margin: Option<u32>,
}

/// A table row.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// The cells that start in this row, in grid order from the left. A grid slot that a cell
    /// from a row above covers through [`Cell::rows`] has no cell in this row.
    pub cells: Vec<Cell>,
    /// The height of the row, in twentieths of a point. `None` for the automatic height.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// A row that repeats as the header of every page the table spans.
    #[serde(skip_serializing_if = "crate::model::Row::is_not_header")]
    pub is_header: bool,
}

impl Row {
    pub(crate) fn is_not_header(value: &bool) -> bool {
        !*value
    }
}

/// A table cell.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Cell {
    /// The content, shown in every grid slot the cell covers.
    pub blocks: Vec<Block>,
    /// The grid columns the cell spans from its own first slot, at least 1, like HTML `colspan`.
    pub columns: u32,
    /// The rows the cell spans from the row that holds it, at least 1, like HTML `rowspan`. A
    /// cell that continues a vertical merge is not in [`Row::cells`]: the cell that starts the
    /// merge counts it here.
    pub rows: u32,
    /// The width of the cell, in twentieths of a point. `None` for the automatic width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The inner margin of the cell, in twentieths of a point. `None` for the table default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<u32>,
    /// The shading of the cell, as a hexadecimal color such as `"#FF0000"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shading: Option<String>,
    /// The vertical alignment of the cell's content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertical_align: Option<VerticalAlign>,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            blocks: Vec::new(),
            columns: 1,
            rows: 1,
            width: None,
            padding: None,
            shading: None,
            vertical_align: None,
        }
    }
}

/// The vertical alignment of a table cell's content.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum VerticalAlign {
    /// At the top.
    Top,
    /// In the middle.
    Center,
    /// At the bottom.
    Bottom,
}

/// Inline content of a paragraph.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Inline {
    /// A run of text in one style.
    Text {
        /// The text.
        text: String,
        /// Its emphasis.
        style: TextStyle,
    },
    /// A hyperlink to a URL or, for a target that starts with `#`, a bookmark.
    Link {
        /// The target.
        target: String,
        /// The linked content.
        inlines: Vec<Inline>,
    },
    /// The start of a bookmark that a link in the document points to.
    Anchor(String),
    /// Text with a reading guide above it, such as furigana.
    Ruby {
        /// The text the guide annotates.
        base: String,
        /// The guide.
        reading: String,
    },
    /// A line break inside the paragraph.
    LineBreak,
    /// A reference to the note at this index of [`Document::notes`].
    NoteRef(usize),
    /// A reference to the comment at this index of [`Document::comments`].
    CommentRef(usize),
    /// A page field: a page number or a page count, in a number format.
    Page(PageField),
    /// An equation as LaTeX, shown on its own lines when `display` is set.
    Math {
        /// The equation in LaTeX.
        latex: String,
        /// A display equation, from `m:oMathPara`, rather than one inside the text.
        display: bool,
    },
    /// A picture, chart, or shape, by its alternative text.
    Image {
        /// The alternative text the author gave it, or its title when it has none, or empty.
        alt: String,
        /// Its picture: a part name in the package, such as `word/media/image1.png`, or a URL when
        /// the file links to an external picture. `None` for a chart or shape with no picture.
        target: Option<ImageTarget>,
    },
}

/// A `PAGE`, `NUMPAGES`, or `SECTIONPAGES` field.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PageField {
    /// What the field counts.
    pub value: PageValue,
    /// How it writes the number.
    pub format: PageFormat,
}

/// What a page field counts.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PageValue {
    /// The number of the page the field is on.
    Page,
    /// The number of pages in the document.
    Count,
    /// The number of pages in the section of the page the field is on.
    SectionPages,
}

/// The number format of a page field.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PageFormat {
    /// The format of the section of the page the field is on.
    Section,
    /// Arabic digits.
    Decimal,
    /// Lowercase roman numerals.
    LowerRoman,
    /// Uppercase roman numerals.
    UpperRoman,
    /// Lowercase letters.
    LowerLetter,
    /// Uppercase letters.
    UpperLetter,
}

/// The emphasis of a run of text.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Struck through.
    pub strike: bool,
    /// Underlined, other than a link's own underline.
    pub underline: bool,
    /// Marked with a highlight color, from `w:highlight` and never from shading.
    pub highlight: bool,
    /// Raised or lowered.
    pub vertical: Vertical,
    /// Shown in capital letters. The reader turns the text to capitals and clears this.
    pub caps: bool,
    /// Shown in small capital letters, unless `caps` is on, which wins and clears this.
    pub small_caps: bool,
    /// Inline code.
    pub code: bool,
    /// The size of the text, in half-points, such as 24 for 12 pt. `None` for the inherited
    /// size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<u32>,
    /// The font family, such as `"Calibri"`. `None` for the inherited family.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// The color of the text, as a hexadecimal color such as `"#FF0000"`. `None` for the
    /// inherited color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The background of the text, as a hexadecimal color. `None` for no shading.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shading: Option<String>,
    /// The extra space between letters, in twentieths of a point. `None` for the default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter_spacing: Option<i32>,
}

/// Where a run sits relative to the baseline.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Vertical {
    /// On the baseline.
    #[default]
    Baseline,
    /// Raised.
    Superscript,
    /// Lowered.
    Subscript,
}

/// A footnote or endnote.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// Footnote or endnote.
    pub kind: NoteKind,
    /// Its content.
    pub blocks: Vec<Block>,
}

/// Which kind of note a [`Note`] is.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum NoteKind {
    /// A note at the foot of a page.
    Footnote,
    /// A note at the end of the document or section.
    Endnote,
}

/// A comment and the replies to it.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    /// Who wrote it, or empty.
    pub author: String,
    /// Its content.
    pub blocks: Vec<Block>,
    /// Whether the thread is marked resolved.
    pub resolved: bool,
    /// The replies, in the order of the comments part.
    pub replies: Vec<Reply>,
}

/// A reply to a comment.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    /// Who wrote it, or empty.
    pub author: String,
    /// Its content.
    pub blocks: Vec<Block>,
}

/// The headers and footers that a section uses, as indices into [`Document::running`].
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// Whether the first page of the section uses its `first` header and footer.
    pub title_page: bool,
    /// The headers, after inheritance from the section before.
    pub headers: Slots,
    /// The footers, after inheritance from the section before.
    pub footers: Slots,
    /// The number format of the section's pages, from `w:pgNumType`, or `None` for decimal.
    pub number_format: Option<String>,
    /// The number of the section's first page, when the section restarts the count.
    pub number_start: Option<u32>,
    /// How the section starts relative to the section before.
    pub start: SectionStart,
    /// The heading level, 1 to 6, whose list label is the chapter number in the section's page
    /// numbers, from `w:chapStyle`.
    pub chapter_level: Option<u8>,
    /// The character between the chapter number and the page number, or `None` for a hyphen.
    pub chapter_separator: Option<char>,
    /// The width of the section's pages, in twentieths of a point. `None` for Letter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_width: Option<u32>,
    /// The height of the section's pages, in twentieths of a point. `None` for Letter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_height: Option<u32>,
    /// The top margin, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin_top: Option<u32>,
    /// The bottom margin, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin_bottom: Option<u32>,
    /// The left margin, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin_left: Option<u32>,
    /// The right margin, in twentieths of a point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin_right: Option<u32>,
    /// The orientation of the section's pages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<Orientation>,
}

/// The orientation of a section's pages.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Orientation {
    /// Portrait.
    Portrait,
    /// Landscape.
    Landscape,
}

/// Where a section starts relative to the section before.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SectionStart {
    /// On the next page.
    #[default]
    NextPage,
    /// On the same page.
    Continuous,
    /// On the next page with an odd number.
    OddPage,
    /// On the next page with an even number.
    EvenPage,
}

/// One part for each kind of page.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Slots {
    /// The part for pages that no other kind covers.
    pub default: Option<usize>,
    /// The part for the first page of a section.
    pub first: Option<usize>,
    /// The part for even-numbered pages.
    pub even: Option<usize>,
}
