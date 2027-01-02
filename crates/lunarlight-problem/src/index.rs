//! The error index: every code a project declares, as a file and as a page,
//! and the check that no published code is removed, reused, moved or
//! answered otherwise.
//!
//! The file is JSON, committed beside the code. It is what the next version of
//! the registry is checked against, so a code cannot quietly leave it or come
//! to mean something else. A project holds it in a test:
//!
//! ```text
//! let published = Index::read(include_str!("../errors.json"))?;
//! let index = Index::of(errors::CODES).after(&published)?;
//! assert_eq!(index.to_string(), include_str!("../errors.json"));
//! assert_eq!(index.page(), include_str!("../errors.md"));
//! ```
//!
//! The page is Markdown, with a heading for each code. Published at the
//! registry's `index` URL, its headings are where each problem's `type`
//! points. `lunarlight-problem-index` does the same outside Rust, over
//! standard input and output: see [`filter`].
//!
//! A code that names the ids of its title and its docs in the project's
//! catalog has them in the file too, so that whoever publishes the page in
//! another language finds each there. The page is the English.
//!
//! `schemas/problem-index.schema.json`, at the root of the repository, is the
//! file's published description. It is generated from the types here and a
//! test holds it to them, so the two cannot differ.

use std::fmt;
use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

use crate::code::{Declaration, FAILURE, Severity, exits_with, explained, means_something};

mod refused;

pub use refused::{IndexError, Refusal};

/// The version of the file's format. A change that a reader of the file would
/// have to know about raises it.
pub const VERSION: u32 = 1;

/// Every code of a project, with what is published about each, in order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(title = "problem index"))]
pub struct Index {
    /// The version of this format the index is written in. A reader that
    /// finds another version does not guess.
    #[serde(rename = "version")]
    #[cfg_attr(test, schemars(with = "u32", extend("const" = VERSION)))]
    _version: Version,
    /// Every code there is or has been, by family and then by number.
    codes: Vec<Entry>,
}

/// One code as it is published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct Entry {
    /// The code.
    pub code: String,
    /// The URI that identifies it, which a problem document gives as its
    /// `type`.
    #[serde(rename = "type")]
    pub uri: String,
    /// The HTTP status it is answered with.
    #[cfg_attr(test, schemars(range(min = 400, max = 599)))]
    pub status: u16,
    /// How much a problem with it matters. Nothing where it is an error, as a
    /// code is unless it says otherwise, so an index of codes that say
    /// nothing of it is written without it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub severity: Option<Severity>,
    /// What a process that ends on it exits with. Nothing where it is 1, as a
    /// code's is unless it says otherwise.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    #[cfg_attr(test, schemars(range(min = 1, max = 125)))]
    pub exit: Option<u8>,
    /// What kind of problem it is, in a few words.
    pub title: String,
    /// The id of its title in the project's catalog of messages, for
    /// whoever publishes the page in another language. Nothing where the
    /// title is told in English alone.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub title_id: Option<String>,
    /// What it means and what to do about it, in Markdown.
    pub docs: String,
    /// The id of its docs in the project's catalog of messages, as of its
    /// title. Nothing where the docs are told in English alone.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub docs_id: Option<String>,
    /// What a problem with it means for its reader, whatever happened in
    /// particular. Nothing where its docs alone say it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub means: Option<String>,
    /// When it stopped being raised. Nothing while it is raised.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub retired: Option<String>,
}

/// The version of a file that is read, which is [`VERSION`] and no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(try_from = "u32")]
struct Version;

impl TryFrom<u32> for Version {
    type Error = String;

    fn try_from(version: u32) -> Result<Self, String> {
        if version == VERSION {
            Ok(Self)
        } else {
            Err(format!(
                "an index of version {version} is not read here, only version {VERSION}"
            ))
        }
    }
}

impl Entry {
    /// What sorts it: its family, then its number, so a family that reaches
    /// ten is extended rather than reshuffled.
    fn place(&self) -> (&str, u64) {
        let family = self
            .code
            .trim_end_matches(|character: char| character.is_ascii_digit());
        let number = self.code.strip_prefix(family).unwrap_or_default();
        (family, number.parse().unwrap_or_default())
    }

    /// Whether its `type` ends in `#` and its code in lower case, the anchor
    /// of its heading on the page, as a declared code's does.
    fn anchored(&self) -> bool {
        self.uri
            .strip_suffix(&self.code.to_ascii_lowercase())
            .is_some_and(|index| index.ends_with('#'))
    }
}

impl From<&Declaration> for Entry {
    fn from(declared: &Declaration) -> Self {
        Self {
            code: declared.code.to_owned(),
            uri: declared.uri(),
            status: declared.status,
            severity: (declared.severity != Severity::Error).then_some(declared.severity),
            exit: (declared.exit != FAILURE).then_some(declared.exit),
            title: declared.title.to_owned(),
            title_id: declared.title_id.map(str::to_owned),
            docs: declared.docs.to_owned(),
            docs_id: declared.docs_id.map(str::to_owned),
            means: declared.means.map(str::to_owned),
            retired: declared.retired.map(str::to_owned),
        }
    }
}

impl Index {
    /// The index of the codes a project declares: the `CODES` that
    /// [`codes!`](crate::codes) made, or several of them joined.
    #[must_use]
    pub fn of(declared: &[Declaration]) -> Self {
        Self::sorted(declared.iter().map(Entry::from).collect())
    }

    /// The index `text` holds, as [`Display`](fmt::Display) writes one.
    ///
    /// # Errors
    ///
    /// Why, where it holds none.
    pub fn read(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Its codes, in order.
    #[must_use]
    pub fn codes(&self) -> &[Entry] {
        &self.codes
    }

    /// This index, where it may take the place of the `published` one. An
    /// index published for the first time comes after the empty one, which is
    /// the default.
    ///
    /// # Errors
    ///
    /// Every way it may not: a published code that is removed, revived,
    /// moved to another `type`, answered with another status or given to
    /// another problem; a code declared twice; one that explains nothing;
    /// and one whose `type` does not point at its heading on the page.
    pub fn after(self, published: &Self) -> Result<Self, IndexError> {
        let mut refusals = Vec::new();
        for (at, entry) in self.codes.iter().enumerate() {
            if !explained(&entry.code, entry.status, &entry.title, &entry.docs)
                || !exits_with(entry.exit.unwrap_or(FAILURE))
                || !means_something(entry.means.as_deref())
            {
                refusals.push(Refusal::Unexplained(entry.code.clone()));
            }
            // A code's place on the page is spelled in lower case, so two that
            // differ in case alone would share one.
            let mut before = self.codes.iter().take(at);
            if before.any(|other| other.code.eq_ignore_ascii_case(&entry.code)) {
                refusals.push(Refusal::Twice(entry.code.clone()));
            }
            if !entry.anchored() {
                refusals.push(Refusal::Misplaced(entry.code.clone()));
            }
        }
        for was in &published.codes {
            let now = self.codes.iter().find(|now| now.code == was.code);
            refusals.extend(Refusal::of(was, now));
        }
        IndexError::of(refusals).map_or(Ok(self), Err)
    }

    /// The page, as Markdown: each code under a heading of its own, which is
    /// what a problem's `type` points at.
    #[must_use]
    pub fn page(&self) -> String {
        let codes: String = self.codes.iter().map(Entry::section).collect();
        format!("{PREAMBLE}{codes}")
    }

    fn sorted(mut codes: Vec<Entry>) -> Self {
        codes.sort_by(|one, other| one.place().cmp(&other.place()));
        Self {
            _version: Version,
            codes,
        }
    }
}

/// What the page opens with, before the first code.
const PREAMBLE: &str = "\
# Errors

Every error code there is or has been. A code is never given to another
problem, so it is the thing to search for.
";

impl Entry {
    /// The code's part of the page.
    ///
    /// The heading is the code alone, because a heading's anchor is made from
    /// all of it and the code's URI ends in that anchor.
    fn section(&self) -> String {
        let Self {
            code,
            status,
            severity,
            exit,
            title,
            docs,
            ..
        } = self;
        let docs = docs.trim();
        let means = self.means.as_ref();
        let means = means.map_or_else(String::new, |means| format!("{}\n\n", means.trim()));
        // Only where a code says something of either, so a page of codes
        // that say nothing of them has nothing of them on it.
        let severity = severity.map_or_else(String::new, |severity| format!(", {severity}"));
        let exit = exit.map_or_else(String::new, |exit| format!(", exit {exit}"));
        let retired = self.retired.as_ref().map_or_else(String::new, |when| {
            format!("\nRetired in {when}: nothing raises it any more.\n")
        });
        format!(
            "\n## `{code}`\n\n**{title}** (HTTP {status}{severity}{exit})\n\n{means}{docs}\n{retired}"
        )
    }
}

/// The file, as JSON with a code to a line.
///
/// A line to a code rather than a line to a field: a change to one code is
/// then a change to one line of the diff that shows it.
impl fmt::Display for Index {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{\n  \"version\": {VERSION},\n  \"codes\": [")?;
        for (at, entry) in self.codes.iter().enumerate() {
            let comma = if at == 0 { "" } else { "," };
            let line = serde_json::to_string(entry).map_err(|_| fmt::Error)?;
            write!(f, "{comma}\n    {line}")?;
        }
        f.write_str("\n  ]\n}\n")
    }
}

/// What `lunarlight-problem-index` does: reads an index from `input`, and
/// after it the published one where there is one, and writes the page to
/// `out`. Answers what the process ends with.
///
/// ```text
/// cat declared.json errors.json | lunarlight-problem-index > errors.md
/// ```
///
/// A filter, with no arguments and no files of its own, so a registry written
/// in any language is checked by piping it in. It ends with 0 once the page is
/// written, with 1 where the new index may not take the published one's place
/// or the page could not be written, and with 2 where what it read is not an
/// index or two. Why is written to `errors`, and then nothing is written to
/// `out`.
pub fn filter(input: &mut dyn Read, out: &mut dyn Write, errors: &mut dyn Write) -> u8 {
    let (written, ended) = match checked(input) {
        Ok(Ok(index)) => (out.write_all(index.page().as_bytes()), 0),
        Ok(Err(refused)) => (writeln!(errors, "{refused}"), 1),
        Err(unread) => (writeln!(errors, "{unread}\n{USAGE}"), 2),
    };
    written.map_or(1, |()| ended)
}

/// How the filter is used, for whoever used it another way.
const USAGE: &str = "usage: cat <declared.json> [<published.json>] | lunarlight-problem-index";

/// The index `input` holds, checked against the published one after it.
fn checked(input: &mut dyn Read) -> Result<Result<Index, IndexError>, io::Error> {
    let text = io::read_to_string(input)?;
    let mut read = serde_json::Deserializer::from_str(&text)
        .into_iter::<Index>()
        .collect::<Result<Vec<Index>, _>>()?
        .into_iter();
    match (read.next(), read.next(), read.next()) {
        (Some(declared), published, None) => {
            Ok(Index::sorted(declared.codes).after(&published.unwrap_or_default()))
        }
        _ => Err(io::Error::other("one index or two are read, and no more")),
    }
}

#[cfg(test)]
mod schema;
#[cfg(test)]
mod tests;
