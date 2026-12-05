//! Diagnostics for loading, rendering and saving prompts.
use std::{
    error, fmt,
    path::{Path, PathBuf},
};

/// The stage and kind of a failure. Grammar and validation errors also have stable codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    Parse,
    Frontmatter,
    Semantic,
    Format,
    MissingMetadata,
    InvalidMetadata,
    MalformedHeader,
    MissingFile,
    MissingSection,
    InvalidUtf8,
    Io,
    Save,
}

/// A typed failure with optional source location, metadata field, and underlying cause.
#[derive(Debug)]
pub struct Error(Box<Diagnostic>);

#[derive(Debug)]
struct Diagnostic {
    kind: ErrorKind,
    code: Option<&'static str>,
    message: String,
    path: Option<PathBuf>,
    field: Option<String>,
    location: Option<(usize, usize)>,
    cause: Option<Box<dyn error::Error + Send + Sync>>,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self(Box::new(Diagnostic {
            kind,
            message: message.into(),
            code: None,
            path: None,
            field: None,
            location: None,
            cause: None,
        }))
    }
    pub(crate) fn coded(kind: ErrorKind, code: &'static str, message: impl Into<String>) -> Self {
        let mut err = Self::new(kind, message);
        err.0.code = Some(code);
        err
    }
    pub(crate) fn at(mut self, line: usize, column: usize) -> Self {
        self.0.location = Some((line, column));
        self
    }
    pub(crate) fn field(mut self, name: impl Into<String>) -> Self {
        self.0.field = Some(name.into());
        self
    }
    pub(crate) fn with_path(mut self, path: Option<&Path>) -> Self {
        self.0.path = path.map(Path::to_owned);
        self
    }
    pub(crate) fn caused_by(mut self, source: impl error::Error + Send + Sync + 'static) -> Self {
        self.0.cause = Some(Box::new(source));
        self
    }
    /// Kind of failure across the public library and file interfaces.
    pub fn kind(&self) -> ErrorKind {
        self.0.kind
    }
    /// Stable v2 diagnostic code where the format defines one.
    pub fn code(&self) -> Option<&'static str> {
        self.0.code
    }
    /// Path of the prompt file or the supplied in-memory source path.
    pub fn path(&self) -> Option<&Path> {
        self.0.path.as_deref()
    }
    /// Metadata field involved in a declaration error.
    pub fn field_path(&self) -> Option<&str> {
        self.0.field.as_deref()
    }
    /// One-based line and column in the prepared body, when known.
    pub fn location(&self) -> Option<(usize, usize)> {
        self.0.location
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(path) = self.path() {
            write!(f, "{}: ", path.display())?;
        }
        if let Some((line, col)) = self.location() {
            write!(f, "{line}:{col}: ")?;
        }
        if let Some(field) = self.field_path() {
            write!(f, "{field}: ")?;
        }
        f.write_str(&self.0.message)
    }
}
impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        self.0
            .cause
            .as_deref()
            .map(|cause| cause as &(dyn error::Error + 'static))
    }
}
