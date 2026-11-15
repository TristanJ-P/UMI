//! Failures from the store and the pack generator.
//!
//! The short code is for the program. The detail is extra context from the
//! database or the catalog. Neither string is copy for the window.

use std::fmt;

/// What failed. The window can match on this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The database file could not be opened or created.
    Open,
    /// A read or write of a row failed.
    Query,
    /// Catalog JSON could not be read.
    Json,
    /// A catalog key the pack needs is missing.
    MissingPhrase,
    /// A phrase contains a line break, so it cannot sit on one header line.
    BadPhrase,
    /// No row has that id.
    MissingItem,
    /// The date or the time zone name cannot be put in the header.
    BadStamp,
    /// The version string cannot sit on one header line.
    BadVersion,
    /// A file could not be read.
    Io,
    /// The on-disk file could not be sealed or opened.
    ///
    /// The file is left as it was.
    Seal,
    /// An older unencrypted file could not be sealed.
    ///
    /// The older file is not deleted.
    Migrate,
}

impl ErrorKind {
    fn as_code(self) -> &'static str {
        match self {
            ErrorKind::Open => "open",
            ErrorKind::Query => "query",
            ErrorKind::Json => "json",
            ErrorKind::MissingPhrase => "missing_phrase",
            ErrorKind::BadPhrase => "bad_phrase",
            ErrorKind::MissingItem => "missing_item",
            ErrorKind::BadStamp => "bad_stamp",
            ErrorKind::BadVersion => "bad_version",
            ErrorKind::Io => "io",
            ErrorKind::Seal => "seal",
            ErrorKind::Migrate => "migrate",
        }
    }
}

/// A store or pack failure.
#[derive(Debug)]
pub struct Error {
    /// Which kind of failure this is.
    pub kind: ErrorKind,
    detail: String,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    pub(crate) fn bare(kind: ErrorKind) -> Self {
        Self::new(kind, "")
    }

    /// Extra context. This is not a sentence for the window.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// A short machine code. This is not a sentence for the window.
    pub fn code(&self) -> &'static str {
        self.kind.as_code()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind.as_code())?;
        if !self.detail.is_empty() {
            f.write_str(": ")?;
            f.write_str(&self.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}
