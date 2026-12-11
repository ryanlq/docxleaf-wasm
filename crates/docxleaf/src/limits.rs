/// Bounds on the resources that reading one DOCX or `.doc` file may take.
///
/// A file that passes a bound fails with [`ErrorKind::LimitExceeded`](crate::ErrorKind::LimitExceeded)
/// rather than taking more.
///
/// Start from [`Limits::default`] and change the fields you need, so that a bound added later
/// keeps its default:
///
/// ```
/// let mut limits = docxleaf::Limits::default();
/// limits.max_part_bytes = 64 * 1024 * 1024;
/// # let _ = limits;
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// The most entries the ZIP archive may list.
    pub max_entries: usize,
    /// The most bytes one part may decompress to, or one stream of a `.doc` file may hold.
    pub max_part_bytes: u64,
    /// The most bytes all the parts read may decompress to together, or the streams of a `.doc`
    /// file read may hold together.
    pub max_total_bytes: u64,
    /// The most bytes the parsed XML of all the parts read may hold in memory together, counted
    /// as the size of each element, attribute, and text node with its strings.
    ///
    /// The document model and its Markdown are built from that XML, so their size follows it.
    pub max_tree_bytes: u64,
    /// The deepest an XML element may nest, which also bounds how deep the tables of a `.doc`
    /// file nest.
    pub max_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 10_000,
            max_part_bytes: 256 * 1024 * 1024,
            max_total_bytes: 512 * 1024 * 1024,
            max_tree_bytes: 1024 * 1024 * 1024,
            max_depth: 256,
        }
    }
}
