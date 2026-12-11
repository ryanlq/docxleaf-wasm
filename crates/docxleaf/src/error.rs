use std::fmt;

/// Why a DOCX file could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The bytes are not a ZIP archive.
    NotZip,
    /// The bytes are an OLE compound file that docxleaf cannot read: a password-protected DOCX or
    /// `.doc` file, a `.doc` file older than Word 6, or a damaged `.doc` file.
    CompoundFile,
    /// The ZIP archive is damaged, or uses a feature that DOCX files do not, such as encryption.
    BadZip,
    /// The archive lacks a part that every DOCX file has, such as the main document.
    MissingPart,
    /// A part is not well-formed XML.
    BadXml,
    /// The file passes one of the [`Limits`](crate::Limits).
    LimitExceeded,
}

/// An error reading a DOCX file: its [`ErrorKind`] and a message naming what failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The kind of failure.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
