//! What a client in Rust says of a body that is not JSON of its type.

/// What the error holds of a body that is not JSON of its type: the place and
/// the kind of the fault, and not the text of `serde_json`, which may quote a
/// value of the body. A place an answer names is shown by its lengths alike.
pub(super) const FAULT: &str = r#"impl ::std::fmt::Debug for InvalidPlace {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.debug_struct("InvalidPlace")
            .field("pointer", &self.pointer.len())
            .field("reason", &self.reason.len())
            .finish()
    }
}

/// Where and how a body is not JSON of its type. It says nothing of what the
/// body holds, which may be a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonFault {
    /// Whether it is no JSON, ends too soon or is not of its type.
    pub kind: ::serde_json::error::Category,
    /// The line it is in, from 1, or 0 where it has no place, as that of a
    /// body that was not written has none.
    pub line: usize,
    /// The column it is at, from 1, or 0 as its line is.
    pub column: usize,
}

impl ::std::fmt::Display for JsonFault {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.write_str(match self.kind {
            ::serde_json::error::Category::Io => "the body cannot be read",
            ::serde_json::error::Category::Syntax => "the body is no JSON",
            ::serde_json::error::Category::Data => "the body is not JSON of its type",
            ::serde_json::error::Category::Eof => "the body ends too soon",
        })?;
        if self.line == 0 {
            return Ok(());
        }
        write!(f, ", at line {} column {}", self.line, self.column)
    }
}

impl<E> From<::serde_json::Error> for Error<E> {
    fn from(error: ::serde_json::Error) -> Self {
        Self::Json(JsonFault {
            kind: error.classify(),
            line: error.line(),
            column: error.column(),
        })
    }
}"#;
