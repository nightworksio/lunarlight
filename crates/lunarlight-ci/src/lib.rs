//! Layer 2, engines: which CI a job runs in, read from a map of its
//! variables; what a job writes to its CI's log and step summary, with
//! nothing in it read as a command or as markup; the run's own ID token;
//! GitHub Actions' cache and artifacts; and a workflow file read.
//!
//! A tool that runs in CI asks the same few things of every CI: which one
//! it is in, what it builds, for which pull request, and where its outputs
//! and its summary go. Each CI answers in variables of its own, and a tool
//! that reads them itself reads one or two CIs and guesses at the rest.
//!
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
//!   and the files a step writes to; the forge's API, the
//!   [`WorkflowRef`], the run's id and attempt, the job's own id on
//!   GitLab, and what started it. A caller that knows its CI reads the
//!   variables as that CI's ([`Job::of`]), and [`Variables::required`]
//!   names a variable it cannot go on without. Nothing here reads the
//!   environment or a file: the caller hands over the variables, its own
//!   text lent or given, and the event a GitHub-style runner names
//!   ([`Job::with_event`]).
//! - Workflow commands written as the runner reads them: an
//!   [`Annotation`], the [`masks`] of a secret, and an [`output`] between
//!   delimiters, each of which nothing it holds can end early.
//! - [`inert`], [`continuing`] and [`LogLine`]: text for a log that starts
//!   no command, as GitHub, Forgejo, Gitea, Azure and `TeamCity` read them,
//!   however many writes make a line; and [`inert_json`], JSON on one line
//!   of a log that starts none and reads back as the same value, each
//!   number as it was written, within `json`'s limits or a caller's
//!   ([`inert_json_within`]).
//! - [`Inline`] and [`Summary`]: text quoted in a step's summary that is no
//!   Markdown, and a summary that keeps within the size a runner takes
//!   ([`MOST_STEP_SUMMARY_BYTES`]), saying what it left out.
//! - [`id_token`], the run's own OIDC ID token from what its CI hands the
//!   job: held in a variable on GitLab CI, which a job's `id_tokens`
//!   names, on `CircleCI` and on Bitbucket Pipelines, or the [`Asking`]
//!   request GitHub Actions and Azure Pipelines answer one to. The token is a
//!   [`Secret`](lunarlight_secret::Secret), which a caller hands to `oauth`
//!   as a client assertion or the subject of a token exchange, for a cloud
//!   that trusts the CI in place of a stored key.
//! - [`results`], GitHub Actions' results service, which its toolkit
//!   reaches and nothing documents: the requests that look up, reserve and
//!   keep a cache entry and make, keep, list and delete an artifact, the
//!   answers read, and the upload to the signed address the service gives.
//! - [`workflow`], a GitHub Actions workflow read through `lunarlight-yaml`
//!   within its bounds: its triggers, its permissions, its jobs, and each
//!   `uses:` with what it names by the runner's grammar, whether it is
//!   pinned to a full commit, and the line it is on, for a check to name;
//!   each container image a job runs in or beside it, and whether that is
//!   pinned to a digest; each `env` and `with` as the text the runner
//!   reads, and each line of a `run` with the line it is on, its shell and
//!   its directory.
//!   An expression is kept as text and never evaluated. A composite
//!   action's `action.yml` runs steps as a job does, and is read the same
//!   way.
//!
//! Every token, and every address that grants what it names, is held as a
//! `Secret`: no `Debug`, `Display` or error shows one.
//!
//! Nothing here prints or decides what is worth printing, and nothing
//! sends a request: each is a string, a `Display` or a request as a value,
//! and the caller writes it where its CI reads it, or sends it.
//!
//! The answers are in `vectors/ci/`, for every implementation that reads
//! them.
//!
//! With the `problem` feature, which is off by default, [`OutputError`],
//! [`Unset`], [`IdTokenError`], [`ResultsError`](results::ResultsError),
//! [`UsesError`](workflow::UsesError) and
//! [`WorkflowError`](workflow::WorkflowError) each explain themselves as a
//! `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod answered;
mod command;
mod id_token;
mod job;
mod log;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
pub mod results;
mod summary;
#[cfg(test)]
mod tables;
pub mod workflow;

pub use command::{Annotation, Level, OutputError, escape_message, escape_property, masks, output};
pub use id_token::{
    AZURE_ACCESS_TOKEN, AZURE_API_VERSION, AZURE_REQUEST_URL, AZURE_SERVICE_CONNECTION, Ask,
    Asking, BITBUCKET_TOKEN, CIRCLECI_TOKENS, Found, GITHUB_REQUEST_TOKEN, GITHUB_REQUEST_URL,
    IdTokenError, IdTokenKind, MOST_ID_TOKEN_BYTES, id_token,
};
pub use job::{Ci, Job, MOST_EVENT_BYTES, PullRequest, Unset, Variables, WorkflowRef};
pub use log::{LogLine, continuing, inert, inert_json, inert_json_within};
pub use summary::{Inline, LeftOut, MOST_STEP_SUMMARY_BYTES, Summary};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why an
/// output is not written, or an ID token not had into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
