use crate::limits::Limits;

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
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) embed_images: bool,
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
}
