//! One shape for everything that goes wrong.

use std::fmt;

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

use crate::code::Code;
use crate::withheld::Quoted;

/// Something that went wrong, in the form its reader can act on.
///
/// What happened, what it means and what to do are required rather than a
/// convention, so a problem that explains nothing cannot be constructed. An
/// error without a remedy is a dead end, and "the remedy comes later" is how
/// an error model erodes, one message at a time. The wording is here because
/// every surface must say the same thing; colour, wrapping and placement are
/// the surface's business.
///
/// It serialises as a problem document (RFC 9457), to be answered with the
/// status [`status`](Self::status) gives as `application/problem+json`:
///
/// | Member | Holds |
/// |--------|-------|
/// | `type` | the code's place in the error index |
/// | `title` | the code's title, the same every time |
/// | `status` | the code's status |
/// | `detail` | what happened |
/// | `code`, `means`, `todo` | the rest of the explanation |
///
/// The technical [`detail`](Self::detail) is not in the document. It is for
/// whoever runs the service, in a log or on a terminal, and a document is
/// read by whoever called it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    code: Code,
    what: String,
    means: String,
    todo: String,
    detail: Option<Quoted>,
}

impl Problem {
    /// The problem `code`: `what` happened, in one plain sentence, what it
    /// `means` for the reader, and `todo`, phrased as something to do rather
    /// than something to know.
    #[must_use]
    pub fn new(
        code: Code,
        what: impl Into<String>,
        means: impl Into<String>,
        todo: impl Into<String>,
    ) -> Self {
        Self {
            code,
            what: what.into(),
            means: means.into(),
            todo: todo.into(),
            detail: None,
        }
    }

    /// The problem with the underlying technical detail, any credential in it
    /// withheld.
    ///
    /// Detail is where a service's own words are quoted, and a service that
    /// echoes its configuration back in an error message is an ordinary thing
    /// rather than an exotic one. So the withholding happens here rather than
    /// at each place that quotes one: a rule to remember at every one of them
    /// is a rule that holds until somebody is in a hurry.
    #[must_use]
    pub fn with_detail(mut self, detail: &str) -> Self {
        self.detail = Some(Quoted::new(detail));
        self
    }

    /// The kind of problem it is.
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// What happened.
    #[must_use]
    pub fn what(&self) -> &str {
        &self.what
    }

    /// What it means for the reader.
    #[must_use]
    pub fn means(&self) -> &str {
        &self.means
    }

    /// What to do about it.
    #[must_use]
    pub fn todo(&self) -> &str {
        &self.todo
    }

    /// The underlying technical detail, available but never leading.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_ref().map(Quoted::as_str)
    }

    /// The HTTP status a surface answering requests says it with: the one its
    /// code is declared with.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.code.declaration().status
    }
}

/// The code and what happened, on one line, for a log. A surface with room
/// for it shows the rest too.
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.what)
    }
}

impl std::error::Error for Problem {}

impl Serialize for Problem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let declared = self.code.declaration();
        let mut document = serializer.serialize_struct("Problem", 7)?;
        document.serialize_field("type", declared.uri().as_str())?;
        document.serialize_field("title", declared.title)?;
        document.serialize_field("status", &declared.status)?;
        document.serialize_field("detail", self.what())?;
        document.serialize_field("code", declared.code)?;
        document.serialize_field("means", self.means())?;
        document.serialize_field("todo", self.todo())?;
        document.end()
    }
}

/// Turns a typed error into the problem its reader sees.
///
/// The code is the caller's, because a component's error arises in many
/// projects and each has its own codes. A caller that gives different failures
/// different codes asks the error which one it is first.
pub trait Explain {
    /// This error, explained, as the problem `code`.
    #[must_use]
    fn explain(&self, code: Code) -> Problem;
}

#[cfg(test)]
mod tests;
