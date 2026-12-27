//! What a server says of its own running, for the program's log.

use std::fmt;
use std::io::{self, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use lunarlight_mcp::{Ask, Error};
use lunarlight_secret::Secret;

/// Where notes go.
pub(crate) type Noting = Arc<dyn Fn(&Note) + Send + Sync>;

/// What went wrong with a request, of which its client reads no more than
/// that it failed.
///
/// None quotes an argument, a result or a resource's URI, as each may hold a
/// credential. A tool and a prompt are named, by the name the server lists.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Note {
    /// The work of a request panicked. Its client is told that it failed,
    /// and every other request goes on.
    Panicked {
        /// What was asked for, such as ``the tool `forecast` ``.
        what: String,
    },
    /// What the application gave is no answer to what was asked: it is off
    /// the tool's output schema, of another kind, or holds what the client's
    /// revision has no form for. Its client is told that it failed.
    Unanswered {
        /// What was asked for.
        what: String,
        /// Why it is no answer.
        why: Error,
    },
    /// What was asked for failed, and its client was told no more than that.
    Failed {
        /// What was asked for.
        what: String,
        /// The error's own words. They are a library's, which may quote a
        /// credential, so a log that says them redacts them.
        why: Secret<String>,
    },
    /// Requests still under way as the grace ended, which were stopped.
    Cut {
        /// How many.
        requests: usize,
    },
}

impl Note {
    /// The note's kind, in `snake_case`: `panicked`, `unanswered`, `failed` or
    /// `cut`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Panicked { .. } => "panicked",
            Self::Unanswered { .. } => "unanswered",
            Self::Failed { .. } => "failed",
            Self::Cut { .. } => "cut",
        }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Panicked { what } => write!(f, "{what} panicked"),
            Self::Unanswered { what, why } => write!(f, "what {what} gave is no answer: {why}"),
            Self::Failed { what, why } => write!(f, "{what} failed: {why}"),
            Self::Cut { requests } => write!(f, "requests stopped as the grace ended: {requests}"),
        }
    }
}

/// `ask` as a note names it.
pub(crate) fn named(ask: &Ask) -> String {
    match ask {
        Ask::Tool { name, .. } => format!("the tool `{name}`"),
        Ask::Prompt { name, .. } => format!("the prompt `{name}`"),
        _ => "a resource".to_owned(),
    }
}

/// Hands `note` to `noting`. Where the program panics on it the note is lost
/// and nothing else, as a request waits for its answer after it.
pub(crate) fn hand(noting: &Noting, note: &Note) {
    catch_unwind(AssertUnwindSafe(|| noting(note))).ok();
}

/// Writes `note` on the program's standard error. One that cannot be written
/// is lost, as there is nowhere else to say so.
pub(crate) fn logged(note: &Note) {
    writeln!(io::stderr(), "{note}").ok();
}

#[cfg(test)]
mod tests {
    use lunarlight_mcp::stdio;

    use super::*;

    #[test]
    fn a_note_says_what_failed_and_quotes_nothing_of_the_client() {
        let tool = named(&Ask::Tool {
            name: "forecast".to_owned(),
            arguments: "hunter2".to_owned(),
        });
        let prompt = named(&Ask::Prompt {
            name: "review".to_owned(),
            arguments: vec![("code".to_owned(), "hunter2".to_owned())],
        });
        let resource = named(&Ask::Resource {
            uri: "file:///hunter2".to_owned(),
        });
        let why = || stdio::line("a\nb").unwrap_err();
        let off = Note::Unanswered {
            what: prompt,
            why: why(),
        };
        let said = format!("what the prompt `review` gave is no answer: {}", why());
        assert_eq!((off.kind(), off.to_string()), ("unanswered", said));
        for (what, said) in [
            (tool, "the tool `forecast` panicked"),
            (resource, "a resource panicked"),
        ] {
            let note = Note::Panicked { what };
            assert_eq!((note.kind(), note.to_string().as_str()), ("panicked", said));
        }
        let failed = Note::Failed {
            what: "the tool `forecast`".to_owned(),
            why: Secret::new("hunter2"),
        };
        assert_eq!(failed.kind(), "failed");
        assert_eq!(failed.to_string(), "the tool `forecast` failed: [REDACTED]");
        assert!(!format!("{failed:?}").contains("hunter2"));
        let cut = Note::Cut { requests: 2 };
        assert_eq!(cut.kind(), "cut");
        assert_eq!(cut.to_string(), "requests stopped as the grace ended: 2");
    }
}
