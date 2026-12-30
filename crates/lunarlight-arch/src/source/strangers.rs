//! The rule over a stranger's JSON: a crate of the kit reads it with
//! `lunarlight-json`, which refuses a member named twice, unless it is listed
//! with why what it reads says one thing to every reader.

use proc_macro2::{Delimiter, TokenTree};

use super::tokens::{is_punct, trees};
use super::{Finding, Rule, Scanner, judge, read_sources};
use crate::workspace::{ReadError, Workspace};

/// `serde_json`'s readers of a text or of bytes, which keep the later of
/// two members with one key where other readers keep the first.
const READERS: &[&str] = &["from_str", "from_slice", "from_reader"];

/// A crate of the kit that may read JSON with `serde_json`'s own readers,
/// and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadsPastJson {
    /// The crate's package name.
    pub name: &'static str,
    /// Why a text it reads that way says one thing to every reader.
    pub why: &'static str,
}

/// The crates of the kit that read JSON with `serde_json`'s own readers.
/// Every other crate of the kit reads a text through `lunarlight-json`, and
/// a crate listed here that reads none that way is a finding, so the list
/// never holds one it need not.
pub const READ_PAST_JSON: &[ReadsPastJson] = &[
    ReadsPastJson {
        name: "lunarlight-json",
        why: "it is the reader of a stranger's text: `strict` hands serde what its bounded reader let through, and asks serde alone whether a text is JSON before it names the member a type did not read",
    },
    ReadsPastJson {
        name: "lunarlight-problem",
        why: "it stands below `json`, whose errors convert into a `Problem`; it reads the index of codes it writes itself, and holds an extension member's value as the text it was given, reading nothing out of it",
    },
    ReadsPastJson {
        name: "lunarlight-cassette",
        why: "it reads the cassettes a test recorded and compares and scrubs their bodies, which a test hands back and nothing acts on",
    },
    ReadsPastJson {
        name: "lunarlight-testkit",
        why: "it reads the vectors of the workspace, which the workspace writes and the schema of `vectors/` holds",
    },
];

/// Every place a crate of `kit` reads JSON with `serde_json::from_str`,
/// `from_slice` or `from_reader` outside test code, unless `listed` names
/// it; and every crate `listed` names that reads none so, which is to come
/// off the list. The workspace's own call passes [`READ_PAST_JSON`].
///
/// A stranger's text that names a member twice says two things: `serde_json`
/// keeps the later of the two and other readers the first, so a browser's
/// origin, a key or a token is another to each. `lunarlight_json::strict::unique`
/// refuses one, within the caller's limits, before serde reads it.
///
/// What it reads is `serde_json::` followed by a reader, called or imported,
/// alone or among others in braces, and `::serde_json::` alike. It does not
/// see `serde_json` imported under another name, a reader imported in a
/// nested brace, or `serde_json::Deserializer`, which a reader of its own
/// is built on.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub fn strangers(
    workspace: &Workspace,
    kit: &[&str],
    listed: &[ReadsPastJson],
) -> Result<Vec<Finding>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        if !kit.contains(&package.name.as_str()) {
            continue;
        }
        let read: Vec<Finding> =
            judge(&read_sources(package)?, true, &|path| workspace.label(path))
                .into_iter()
                .filter(|finding| finding.rule == Rule::Strangers)
                .collect();
        let excepted = listed.iter().any(|entry| entry.name == package.name);
        match (excepted, read.is_empty()) {
            (false, _) => found.extend(read),
            (true, false) => {}
            (true, true) => found.push(Finding {
                file: workspace.label(&package.directory.join("Cargo.toml")),
                line: 1,
                rule: Rule::Strangers,
                what: format!(
                    "is listed as reading JSON with `serde_json` itself, and reads none so; take `{}` off the list",
                    package.name
                ),
            }),
        }
    }
    for entry in listed {
        let placed = kit.contains(&entry.name)
            && workspace
                .packages
                .iter()
                .any(|package| package.name == entry.name);
        if !placed {
            found.push(Finding {
                file: entry.name.to_owned(),
                line: 1,
                rule: Rule::Strangers,
                what: "is listed as reading JSON with `serde_json` itself, and is no crate of the kit; take it off the list".to_owned(),
            });
        }
    }
    Ok(found)
}

impl Scanner<'_> {
    /// Judges the path that starts at `serde_json`, at `at`: a reader of
    /// [`READERS`] called by its path or imported, alone or among others in
    /// braces.
    pub(super) fn read_past_json(&mut self, tokens: &[TokenTree], at: usize, line: usize) {
        if !(is_punct(tokens.get(at + 1), ':') && is_punct(tokens.get(at + 2), ':')) {
            return;
        }
        let named = match tokens.get(at + 3) {
            Some(TokenTree::Group(inner)) if inner.delimiter() == Delimiter::Brace => {
                trees(inner.stream())
            }
            Some(tree) => vec![tree.clone()],
            None => Vec::new(),
        };
        for tree in &named {
            let TokenTree::Ident(reader) = tree else {
                continue;
            };
            let reader = reader.to_string();
            if READERS.contains(&reader.as_str()) {
                self.find(
                    line,
                    Rule::Strangers,
                    format!(
                        "`serde_json::{reader}` reads JSON past `json`'s reader of a stranger's text, which keeps one of two members with one key; read it with `lunarlight_json::strict::unique`"
                    ),
                );
            }
        }
    }
}
