//! What the module throws.

use std::fmt;

/// Why an engine did not answer, as the host is told it.
///
/// `kind` is the engine's own kind, the name it has in every language, or
/// `request` where what was handed in is not what the module reads. The
/// message is the engine's, which names no secret it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The name of the kind in every language.
    pub kind: &'static str,
    /// What went wrong, in words.
    pub message: String,
}

impl Failure {
    /// The kind of a request that cannot be read: it is the caller's mistake,
    /// and no engine was asked anything.
    pub const REQUEST: &'static str = "request";

    /// A failure of `kind`, said with `message`.
    #[must_use]
    pub fn new(kind: &'static str, message: impl fmt::Display) -> Self {
        Self {
            kind,
            message: message.to_string(),
        }
    }

    /// A request that is not JSON of the shape the function reads. The
    /// message says where, and quotes nothing of what was given, since that
    /// may hold a secret.
    #[must_use]
    pub fn request(error: &serde_json::Error) -> Self {
        Self::new(
            Self::REQUEST,
            format_args!(
                "the request cannot be read, at line {} column {}",
                error.line(),
                error.column()
            ),
        )
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}

impl std::error::Error for Failure {}

/// The request `json` holds, read as `T`.
pub(crate) fn read<'a, T: serde::Deserialize<'a>>(json: &'a str) -> Result<T, Failure> {
    serde_json::from_str(json).map_err(|error| Failure::request(&error))
}

/// `value` as JSON. Nothing that is handed out here can fail to be written:
/// every type is a tree of strings, numbers and lists.
pub(crate) fn written(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_that_cannot_be_read_says_where_and_not_what() {
        let failure = read::<Vec<u8>>("[1, \"hunter2\"]").unwrap_err();
        assert_eq!(failure.kind, "request");
        assert_eq!(
            failure.to_string(),
            "request: the request cannot be read, at line 1 column 13"
        );
        assert!(!failure.message.contains("hunter2"));
    }

    #[test]
    fn what_is_read_is_what_was_written() {
        assert_eq!(read::<Vec<u8>>("[1,2]"), Ok(vec![1, 2]));
        assert_eq!(written(&vec![1, 2]), "[1,2]");
    }
}
