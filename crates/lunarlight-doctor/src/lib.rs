//! Layer 4, proof: one report format for the checks a project runs on its
//! own setup.
//!
//! Every project grows a `doctor`: a command that looks at the config, the
//! store and the credentials before anything depends on them, and says what
//! it found. Each of ours invented its own finding and its own way to print
//! it, so a tool that reads one reads none of the others.
//!
//! Here a check answers a [`Finding`] that says what was found, what it
//! means and what to do, and a [`Report`] of findings renders as lines for
//! a person, as JSON against a published schema, or for a CI: as
//! annotations on a GitHub Actions run, as the summary of a step, as SARIF
//! for code scanning or as GitLab's Code Quality report.
//!
//! ```text
//! let checks: Vec<Box<dyn DynCheck>> = vec![Box::new(Config(&config)), Box::new(Store(&store))];
//! let report = Report::run("acme doctor", &checks).await;
//! println!("{}", report.text());
//! std::process::exit(report.exit_code(ExitCodes::FAILURES).into());
//! ```
//!
//! # What is here, and what is not
//!
//! - [`Check`], the port a doctor looks through, and [`DynCheck`], which is
//!   `Check` as a trait object for a list of different checks.
//! - [`Finding`], [`Status`], [`Evidence`] and [`Location`]: what one check
//!   found, what it saw and where it points. A warning or a failure says
//!   what it means and what to do apart from the fact, or, from a check
//!   written as sentences, in the one sentence of its fact
//!   ([`Finding::said`]).
//! - [`Report`], which runs checks and holds what they found, each check
//!   given a time to answer within where the caller names one, by the
//!   clock crate's timer port ([`Report::run_within`]), with its own
//!   status and the exit code a caller's [`ExitCodes`] give it, and an
//!   application's own JSON object beside them
//!   ([`Report::set_extension`]), which the JSON report and the SARIF log
//!   write as the application wrote it, so an application keeps a section
//!   of its own in the one report.
//! - Seven renderers, each a `Display`: [`Text`] for a person, [`Json`]
//!   for a program, and for a CI [`Github`] (annotations), [`Markdown`]
//!   (a step's summary, within the size a runner takes), [`Sarif`]
//!   (SARIF 2.1.0), [`CodeQuality`] (GitLab's Code Quality report) and
//!   [`Annotated`] (the annotations of a check run). Nothing here
//!   prints, reads the environment or ends the process.
//! - `Display` is a report's English. [`Text::translated`] and
//!   `Markdown::translated` put the words around the findings, such as the
//!   name of each part and the count, into a reader's language, by a function
//!   over the messages of [`MESSAGES`]. What a check found stays in the words
//!   it was written in.
//! - [`Annotated`] places each check that did not simply hold on the
//!   line its finding points at, or on line 1 of its file, and lists one
//!   that points at no file apart, or puts it at a file the caller names,
//!   so none is left out unsaid. It is written as JSON for a program in
//!   any language to send.
//! - A fingerprint for each finding in the SARIF log and the Code Quality
//!   report, the same in both, made of what the finding is and not of the
//!   line it is on, so a service that keeps findings across runs tells a
//!   new one from one it has seen.
//! - The five renderers for a CI, and the fingerprint, come with the `ci`
//!   feature, which is on by default. A caller that runs checks and writes
//!   the text or the JSON alone, such as a service answering its
//!   readiness, turns the default off and builds none of them, nor the
//!   CI's escapes, the digest and the URL encoder they are written with.
//! - [`Shown`] and [`ShownLines`], the rule [`Text`] writes every value by,
//!   for a tool that prints names or output it did not write itself: a
//!   control character, or one that shows as nothing, is written as its
//!   escape, so text from elsewhere can neither act on the terminal nor
//!   read as other text than it is.
//! - No checks. What is worth checking is a project's own business, and a
//!   check that ships here would be one project's decision made for all.
//! - No reader. This crate writes reports; the schema is what a reader in
//!   any language is written against.
//! - With the `problem` feature, which is off by default,
//!   `Finding::from_problem`, which reports a `lunarlight_problem::Problem`
//!   as a finding. A problem has the three sentences of a finding (`what`,
//!   `means`, `todo`), so a project that raises its errors as problems
//!   reports them here without writing them twice.
//! - With the `forge` feature, which is off by default,
//!   `Annotated::annotations`, which hands each annotation over as a
//!   `lunarlight_forge::Annotation`, as the forge crate writes one on a
//!   check run. It turns `ci` on, and brings in the client of a forge.
//! - With the `redact` feature, which is off by default,
//!   `Report::set_extension_checked`, which keeps an application's own
//!   object only once a `lunarlight_redact::Gate` finds none of the
//!   secrets it holds in it, and `ExtensionError`, why it did not.
//! - With the `testing` feature, which is off by default, `testing::Fixed`,
//!   a check that answers the finding it is made with and counts how often
//!   it was asked, and `testing::Never`, one that never answers, for a
//!   crate whose tests run checks through what it builds of them.
//!
//! # The format
//!
//! `schemas/doctor-report.schema.json`, at the root of the repository, is
//! the format's published description, and [`VERSION`] is the version it
//! describes. The schema is generated from the types that are serialised
//! and a test holds the file to them, so the two cannot differ.
//!
//! # Evidence and credentials
//!
//! A doctor prints configuration, which is where credentials live. The
//! value of a piece of [`Evidence`] is a `lunarlight_secret::SecretText`,
//! which keeps each secret apart from the plain text around it, and no
//! renderer here asks one for its values.
//!
//! A URL is shown with its host and without its password, and a value that
//! is a credential and nothing else is `null` in the JSON report. Every
//! renderer writes a value as its redacted text, the SARIF log and the Code
//! Quality report included. The sentences of a finding are plain text a
//! check writes itself, and a check does not write a credential into a
//! sentence.
//!
//! An application's own object ([`Report::set_extension`]) is written into the
//! JSON report and the SARIF log as the application wrote it, and a SARIF log
//! is uploaded to code scanning, where others read it. Nothing in the object is
//! redacted, so an application writes no credential into it.
//!
//! One that writes what it was configured with there keeps the object with
//! `Report::set_extension_checked`, with the `redact` feature, which refuses an
//! object a `lunarlight_redact::Gate` finds one of its secrets in.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

mod check;
mod evidence;
mod finding;
mod location;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod render;
mod report;
#[cfg(test)]
mod schema;
mod status;
#[cfg(test)]
mod tables;

#[cfg(feature = "testing")]
pub use check::testing;
pub use check::{Check, DynCheck};
pub use evidence::Evidence;
pub use finding::Finding;
pub use location::Location;
pub use lunarlight_port::Boxed;
pub use lunarlight_shown::{Shown, ShownLines};
#[cfg(feature = "ci")]
pub use render::{Annotated, CodeQuality, Github, Markdown, Placed, Sarif};
pub use render::{Json, Text, VERSION};
#[cfg(feature = "redact")]
pub use report::ExtensionError;
pub use report::{Checked, ExitCodes, Report};
pub use status::Status;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application says what a
/// report says around its findings in its reader's language, with
/// [`Text::translated`] and `Markdown::translated`.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
