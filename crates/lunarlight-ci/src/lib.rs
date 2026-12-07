//! Layer 2, engines: which CI a job runs in, read from a map of its
//! variables, and what a job writes to its CI's log and step summary, with
//! nothing in it read as a command or as markup.
//!
//! A tool that runs in CI asks the same few things of every CI: which one
//! it is in, what it builds, for which pull request, and where its outputs
//! and its summary go. Each CI answers in variables of its own, and a tool
//! that reads them itself reads one or two CIs and guesses at the rest.
//! Then it writes to the run's log, where a line that starts with `::` is a
//! command, and quotes text from outside in it: a test's name, an
//! analyser's message, a branch's name, any of which can mask a value,
//! set an output or stop every command after it. Here both are values:
//!
//! - [`Job`], what a job's [`Variables`] say of its run on GitHub Actions,
//!   Forgejo and Gitea Actions, GitLab CI, Buildkite, `CircleCI`, Azure
//!   Pipelines, Bitbucket Pipelines and Jenkins: the [`Ci`], the
//!   repository, the ref and the commit, the default branch, the
//!   [`PullRequest`] and whether it comes from a fork, the link to the run
//!   and the files a step writes to. Nothing here reads the environment or
//!   a file: the caller hands over the variables, and the event a
//!   GitHub-style runner names ([`Job::with_event`]).
//! - Workflow commands written as the runner reads them: an
//!   [`Annotation`], the [`masks`] of a secret, and an [`output`] between
//!   delimiters, each of which nothing it holds can end early.
//! - [`inert`], [`continuing`] and [`LogLine`]: text for a log that starts
//!   no command, as GitHub, Forgejo, Gitea, Azure and `TeamCity` read them,
//!   however many writes make a line.
//! - [`Inline`] and [`Summary`]: text quoted in a step's summary that is no
//!   Markdown, and a summary that keeps within the size a runner takes
//!   ([`STEP_SUMMARY`]), saying what it left out.
//! - [`Shown`] and [`ShownLines`]: text from elsewhere written so that a
//!   terminal shows what it is, every control character and every one
//!   that shows as nothing written as its escape.
//!
//! Nothing here prints or decides what is worth printing: each is a
//! string or a `Display`, and the caller writes it where its CI reads it.
//!
//! The answers are in `vectors/ci/`, for every implementation that reads
//! them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod command;
mod job;
mod log;
mod shown;
mod summary;

pub use command::{Annotation, Level, OutputError, escape_message, escape_property, masks, output};
pub use job::{Ci, Job, PullRequest, Variables};
pub use log::{LogLine, continuing, inert};
pub use shown::{Shown, ShownLines};
pub use summary::{Inline, LeftOut, STEP_SUMMARY, Summary};

#[cfg(test)]
pub(crate) mod testing {
    //! What the tests of every writer here share.

    use std::fmt::{self, Display, Write};

    /// A writer with room for `left` more bytes, which fails past them.
    struct Room {
        left: usize,
    }

    impl Write for Room {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            self.left = self.left.checked_sub(text.len()).ok_or(fmt::Error)?;
            Ok(())
        }
    }

    /// Whether `written` fits a writer with room for `room` bytes: a
    /// writer here hands on the error of the writer it was given.
    pub(crate) fn fits(written: &impl Display, room: usize) -> bool {
        write!(Room { left: room }, "{written}").is_ok()
    }
}
