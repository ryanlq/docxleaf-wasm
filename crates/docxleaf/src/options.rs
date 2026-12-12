use crate::limits::Limits;

/// How a picture is written into the rendered Markdown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageStrategy {
    /// The path or URL of the picture, as the package holds it, such as
    /// `word/media/image1.png`.
    #[default]
    RelativePath,
    /// A base64 data URI, written once at the end of the Markdown as a reference definition, so
    /// the document shows its pictures on its own.
    Embedded,
    /// No picture at all: the image is skipped.
    Omit,
}

/// Flags that shape the rendered Markdown without changing what is read.
///
/// The defaults keep the rendering of the upstream project: math blocks are emitted and
/// pictures keep their path.
#[derive(Clone, Copy, Debug)]
pub struct RenderFlags {
    /// Whether a display equation is written as a `$$…$$` block rather than plain text.
    pub emit_math_blocks: bool,
    /// How pictures are written.
    pub image_strategy: ImageStrategy,
    /// Whether styled text is written as inline HTML, such as
    /// `<span style="color:#FF0000;font-size:14pt">text</span>`.
    pub include_styles: bool,
}

impl Default for RenderFlags {
    fn default() -> Self {
        RenderFlags {
            emit_math_blocks: true,
            image_strategy: ImageStrategy::RelativePath,
            include_styles: false,
        }
    }
}

/// Settings for reading one DOCX file.
///
/// Start from [`Options::default`] and set what you need with the builder methods, so that a
/// setting added later keeps its default:
///
/// ```
/// let options = docxleaf::Options::default()
///     .limits(docxleaf::Limits::default())
///     .embed_images(true);
/// # let _ = options;
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) embed_images: bool,
    pub(crate) image_strategy: ImageStrategy,
    pub(crate) emit_math_blocks: bool,
    pub(crate) trim: bool,
    pub(crate) normalize_ligatures: bool,
    pub(crate) include_styles: bool,
}

impl Default for Options {
    /// The defaults keep the behavior of the upstream project: pictures keep their path,
    /// display equations are written as `$$…$$` blocks, and the text is neither trimmed nor
    /// ligature-normalized.
    fn default() -> Self {
        Options {
            limits: Limits::default(),
            embed_images: false,
            image_strategy: ImageStrategy::RelativePath,
            emit_math_blocks: true,
            trim: false,
            normalize_ligatures: false,
            include_styles: false,
        }
    }
}

impl Options {
    /// Reads within `limits` instead of the default [`Limits`].
    #[must_use]
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Whether to embed each picture as a data URI, which is off by default.
    ///
    /// Off, an image is its alternative text and the path or URL of its picture. On, a picture
    /// part of a known image type is written once at the end of the Markdown as a
    /// `[image-1]: data:image/png;base64,...` definition, and every use of it is
    /// `![alt][image-1]`. The bytes of every embedded picture count against the decompressed
    /// bytes in [`Limits`].
    ///
    /// Data URIs are meant for language models and your own renderer, and GitHub's Markdown
    /// preview does not show them.
    #[must_use]
    pub fn embed_images(mut self, embed: bool) -> Self {
        self.embed_images = embed;
        self
    }

    /// How pictures are written into the Markdown.
    ///
    /// [`ImageStrategy::Embedded`] embeds each picture as a base64 data URI, like
    /// [`Options::embed_images`] does.
    #[must_use]
    pub fn image_strategy(mut self, strategy: ImageStrategy) -> Self {
        self.image_strategy = strategy;
        self
    }

    /// Whether a display equation is written as a `$$…$$` block (the default) or degraded to
    /// plain text.
    #[must_use]
    pub fn emit_math_blocks(mut self, emit: bool) -> Self {
        self.emit_math_blocks = emit;
        self
    }

    /// Whether the rendered Markdown is trimmed of leading and trailing whitespace.
    #[must_use]
    pub fn trim(mut self, trim: bool) -> Self {
        self.trim = trim;
        self
    }

    /// Whether typographic ligatures in the text, such as `ﬁ` for `fi`, are written as their
    /// plain letters.
    #[must_use]
    pub fn normalize_ligatures(mut self, normalize: bool) -> Self {
        self.normalize_ligatures = normalize;
        self
    }

    /// Whether styled text is written as inline HTML, such as
    /// `<span style="color:#FF0000;font-size:14pt">text</span>`. Off by default, which keeps
    /// the plain Markdown rendering.
    #[must_use]
    pub fn include_styles(mut self, include: bool) -> Self {
        self.include_styles = include;
        self
    }
}
