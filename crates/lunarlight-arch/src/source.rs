//! The rules over the sources.
//!
//! Every source of the workspace is read as tokens, the way the compiler's
//! lexer reads it, so a comment or a string that mentions `unwrap(` is not
//! mistaken for a call. [`scan`] judges one file, and [`findings`] and
//! [`strangers`] the whole workspace. Five rules are held here:
//!
//! - no lint is suppressed: no `#[allow]`, and no `#[expect]`, which is the
//!   same suppression under a newer name;
//! - no `unwrap(`, `expect(`, `panic!` or `todo!` outside `#[cfg(test)]`,
//!   except in a crate whose row lets it stop the process;
//! - no `unsafe`, except in a crate whose row allows it, where each block
//!   has a `// SAFETY:` line directly above it;
//! - no type that derives `Debug` or `Serialize` over a field or a variant
//!   named like a credential, unless what it holds is a `Secret`, a
//!   `SecretText` or a type built over one of them, such as `http`'s
//!   `Credential`, or it is a variant that holds nothing, or a value too
//!   plain to be a credential under a name that says so: a `bool`, or a
//!   count such as `max_tokens: u32` (the `plain` module draws that line);
//!   nor over a URL held as a `SecretText`, whose plain text a derive
//!   prints, a `?token=` in it too (the `address` module says which);
//! - no crate of the kit reads JSON with `serde_json::from_str`,
//!   `from_slice` or `from_reader` outside `#[cfg(test)]`, but the few that
//!   [`READ_PAST_JSON`] lists with their reasons: what a stranger wrote is
//!   read by `lunarlight_json::strict::unique`, which refuses a key written
//!   twice, where `serde_json` keeps the later of the two and other readers
//!   the first.
//!
//! What each rule cannot see is written on the function that holds it.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

use crate::layout::{Facts, Table};
use crate::workspace::{Package, ReadError, Workspace, entries, inherits_lints};

/// Which rule a finding breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// A lint suppressed with `#[allow]` or `#[expect]`.
    Suppressed,
    /// `unwrap(`, `expect(`, `panic!` or `todo!` outside `#[cfg(test)]`.
    Stops,
    /// `unsafe` where it is forbidden, or without its `// SAFETY:` line, or
    /// a crate that does not forbid it.
    Unsafe,
    /// A derive that would print or serialise a credential.
    Leak,
    /// JSON read with `serde_json`'s own reader of text in a crate of the
    /// kit, past `json`'s reader of a stranger's text, held by
    /// [`strangers`].
    Strangers,
    /// A file the rules could not read as Rust.
    Unreadable,
    /// A core crate's root that lets an overflow through, held by
    /// [`crate::shape`].
    Arithmetic,
    /// A public error or kind that is not shaped as every other one is,
    /// held by [`crate::shape`].
    Errors,
    /// A port written outside `port!`, or a boxed future of a crate's own,
    /// held by [`crate::shape`].
    Ports,
    /// A quote withheld by hand in an error's code, held by
    /// [`crate::shape`].
    Quotes,
    /// A fixed bound named as a maximum or a limit and not `MOST_…`, held
    /// by [`crate::shape`].
    Bounds,
    /// A `Limits` that is not of the one shape every `Limits` has, held by
    /// [`crate::shape`].
    Limits,
    /// A public error of a core crate that does not convert into a
    /// `Problem`, or a `problem` feature that is not shaped as every other
    /// one is, held by [`crate::shape`].
    Explained,
    /// A header that carries a credential, given a value built from a raw
    /// secret rather than through `http`'s `Credential`, held by
    /// [`crate::shape`].
    Carried,
    /// A public error or answer that names the wait a service asked for
    /// other than `retry_after`, or answers what it said as a text and not
    /// a `Quoted`, held by [`crate::shape`].
    Answered,
}

/// One place a source breaks a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The file, as written from the workspace's root.
    pub file: String,
    /// The line, counted from one.
    pub line: usize,
    /// The rule it breaks.
    pub rule: Rule,
    /// What is there, and what to do instead.
    pub what: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.what)
    }
}

/// What one file holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scan {
    /// Every place the file breaks a rule.
    pub findings: Vec<Finding>,
    /// The modules the file declares as `#[cfg(test)] mod name;`, whose own
    /// files are test code.
    pub test_modules: Vec<String>,
    /// Whether the file opens with `#![cfg(test)]`, so all of it is test
    /// code.
    pub wholly_test: bool,
}

/// The words that name a credential, a line each: a field or a variant whose
/// name holds the words of one, in a row, may hold one, unless a word of a
/// line that starts with `-` follows them, which makes the name say what a
/// credential is called or of what kind. The file is read by the test over
/// the TypeScript packages too, so a word added to it holds in both
/// languages alike.
///
/// It follows AGENTS.md's rule 3, read over the names in source code. The
/// words of `lunarlight-redact`'s `Keys::credentials` and of
/// `lunarlight-secret`'s `CREDENTIAL_WORDS` look alike and follow the keys
/// of data and of settings that a running program reads, so the three are
/// kept apart.
const CREDENTIALS: &str = include_str!("../credentials.txt");

/// The types whose `Debug` and `Display` redact, and that serialise only
/// through `expose`.
const SECRET_TYPES: &[&str] = &["Secret", "SecretText"];

/// The types built over a secret, that hold a credential as the types of
/// [`SECRET_TYPES`] do: a field of one of these redacts by what it holds,
/// so a type that derives `Debug` over it prints no credential. A crate's
/// own wrapper of a secret is named here once, rather than each crate that
/// holds one keeping it in a `Secret` a second time. A name here is no
/// promise by itself: wherever a type of that name is declared, every field
/// it has holds a type of [`SECRET_TYPES`], or the declaration is a
/// finding, so a type cannot take the name to pass.
const BUILT_OVER_SECRETS: &[&str] = &["Credential"];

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
        name: "lunarlight-redact",
        why: "it compares a recorded body with one taken again, as `cassette` replays them, and acts on neither: a text it does not read as one document is compared as a text",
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

/// The keywords an item starts with. `#[cfg(test)]` marks test code only on
/// an item: on an expression or a match arm it does not say where the test
/// code ends, so what follows it is judged as shipped code.
const ITEM_KEYWORDS: &[&str] = &[
    "async",
    "const",
    "enum",
    "extern",
    "fn",
    "impl",
    "macro_rules",
    "mod",
    "static",
    "struct",
    "trait",
    "type",
    "union",
    "unsafe",
    "use",
];

/// Judges one file's text.
///
/// `file` is only the name findings carry. `unsafe_allowed` is the answer
/// of the row of the crate the file is in.
///
/// Test code is what follows `#[cfg(test)]`, spelled exactly so, on an item:
/// up to the end of the item's body, or the whole rest of the file after
/// `#![cfg(test)]`. `cfg(any(test, …))` is not test code, because it is
/// also built without `test`. Four things are not seen:
///
/// - a module file reached through `#[path]`, or declared `#[cfg(test)]`
///   inside an inline module, is judged as shipped code;
/// - `unwrap` and `expect` are refused as calls whatever they are called
///   on, so a type here cannot have a method of its own by either name;
/// - a credential held in a field of a tuple struct, or in a field or a
///   variant whose name is none of the listed words, is not recognised;
/// - a type built over a secret, such as `Credential`, is known by its
///   name, wherever it is imported from; its declaration is judged in the
///   workspace alone, so one of that name from outside it passes unread.
#[must_use]
pub fn scan(file: &str, text: &str, unsafe_allowed: bool) -> Scan {
    let mut scanner = Scanner {
        file,
        lines: text.lines().collect(),
        unsafe_allowed,
        scan: Scan::default(),
    };
    match text.parse::<TokenStream>() {
        Ok(stream) => scanner.level(&trees(stream), false, true),
        Err(error) => scanner.find(
            1,
            Rule::Unreadable,
            format!("cannot be read as Rust ({error}), so no rule can be held over it"),
        ),
    }
    scanner.scan
}

/// Whether a crate root carries `#![forbid(unsafe_code)]`.
#[must_use]
pub fn forbids_unsafe(text: &str) -> bool {
    let Ok(stream) = text.parse::<TokenStream>() else {
        return false;
    };
    let tokens = trees(stream);
    (0..tokens.len())
        .filter_map(|at| Attribute::at(&tokens, at))
        .any(|attribute| {
            attribute.inner
                && is_ident(attribute.body.first(), "forbid")
                && group(attribute.body.get(1), Delimiter::Parenthesis).is_some_and(|lints| {
                    lints.iter().any(|lint| is_ident(Some(lint), "unsafe_code"))
                })
        })
}

/// Every place the workspace's sources break a rule.
///
/// Each package's `src/` is read, and whatever lies beside a crate root
/// that is not in it, as the targets of a fuzz harness do. So is its
/// manifest, which must take the workspace's lints, and its crate roots,
/// which must forbid `unsafe`. `table` says which crates may hold `unsafe`
/// and which may stop the process; a crate it does not place may do
/// neither.
///
/// # Errors
///
/// When a manifest, a source file or a directory cannot be read.
pub fn findings<L>(table: &Table<L>, workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    findings_by(&table.facts(), workspace)
}

/// [`findings`], over the table's facts.
fn findings_by(table: &Facts, workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let unsafe_allowed = table.unsafe_allowed(&package.name);
        let stops_allowed = table.stops_allowed(&package.name);
        if !stops_allowed {
            found.extend(forbidding(workspace, package, unsafe_allowed)?);
        }
        let files = read_sources(package)?;
        found.extend(
            judge(&files, unsafe_allowed, &|path| workspace.label(path))
                .into_iter()
                .filter(|finding| finding.rule != Rule::Strangers)
                .filter(|finding| !(stops_allowed && finding.rule == Rule::Stops)),
        );
    }
    Ok(found)
}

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

/// Every source file of a package, sorted: all of its `src/`, and for each
/// crate root the directory the root is in. A root that lies directly in
/// the package's directory is read alone, because its tests and its build
/// script lie there too. A root within `src/` reads files `src/` holds,
/// and each is kept once.
fn sources(package: &Package) -> Result<Vec<PathBuf>, ReadError> {
    let src = package.directory.join("src");
    let mut paths = Vec::new();
    collect(&src, &mut paths)?;
    for root in &package.roots {
        match root.parent() {
            Some(beside) if beside != package.directory => collect(beside, &mut paths)?,
            _ => paths.push(root.clone()),
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// Whether a crate is under the workspace's lints and forbids `unsafe` at
/// each of its roots. A crate the table allows `unsafe` in is asked
/// neither: its manifest sets its own lints, and its blocks are judged one
/// by one instead. Nor is a crate that may stop the process, which the
/// caller does not ask about.
fn forbidding(
    workspace: &Workspace,
    package: &Package,
    unsafe_allowed: bool,
) -> Result<Vec<Finding>, ReadError> {
    let mut found = Vec::new();
    if unsafe_allowed {
        return Ok(found);
    }
    let manifest = package.directory.join("Cargo.toml");
    if !inherits_lints(&read(&manifest)?) {
        found.push(Finding {
            file: workspace.label(&manifest),
            line: 1,
            rule: Rule::Unsafe,
            what: "does not take the workspace's lints; add `[lints]` with `workspace = true`"
                .to_owned(),
        });
    }
    for root in &package.roots {
        if !forbids_unsafe(&read(root)?) {
            found.push(Finding {
                file: workspace.label(root),
                line: 1,
                rule: Rule::Unsafe,
                what: "is a crate root without `#![forbid(unsafe_code)]`".to_owned(),
            });
        }
    }
    Ok(found)
}

/// Judges the files of one `src/`, given as paths and texts.
///
/// The ways library code may not stop the process, and `serde_json`'s
/// readers of a text, are allowed in test code: a module declared
/// `#[cfg(test)] mod name;`, a file that opens with `#![cfg(test)]`, and
/// their child modules. Every other rule holds there too.
///
/// `label` names a file in a finding. It is taken as `&dyn Fn` and not as a
/// generic, so the function is compiled once: the coverage floor counts a
/// generic function by its best-covered instance alone.
#[must_use]
pub fn judge(
    files: &[(PathBuf, String)],
    unsafe_allowed: bool,
    label: &dyn Fn(&Path) -> String,
) -> Vec<Finding> {
    let scans: Vec<Scan> = files
        .iter()
        .map(|(path, text)| scan(&label(path), text, unsafe_allowed))
        .collect();
    let tests = test_code(files, &scans);
    scans
        .into_iter()
        .zip(tests)
        .flat_map(|(scan, test)| {
            scan.findings.into_iter().filter(move |finding| {
                !(test && matches!(finding.rule, Rule::Stops | Rule::Strangers))
            })
        })
        .collect()
}

/// Which of the files of one `src/` are test code, each answer in its
/// file's place, given what [`scan`] found in each.
///
/// A file is test code when a file beside it declares it as
/// `#[cfg(test)] mod name;`, or when it opens with `#![cfg(test)]`, and so
/// is every file in the directory of its child modules.
fn test_code(files: &[(PathBuf, String)], scans: &[Scan]) -> Vec<bool> {
    let mut test_files = Vec::new();
    let mut test_directories = Vec::new();
    for ((path, _), scan) in files.iter().zip(scans) {
        let children = module_directory(path);
        if scan.wholly_test {
            test_files.push(path.clone());
            test_directories.push(children.clone());
        }
        for name in &scan.test_modules {
            test_files.push(children.join(format!("{name}.rs")));
            test_directories.push(children.join(name));
        }
    }
    files
        .iter()
        .map(|(path, _)| {
            test_files.contains(path)
                || test_directories
                    .iter()
                    .any(|directory| path.starts_with(directory))
        })
        .collect()
}

/// Every source file of a package, read, as [`findings`] reads them.
fn read_sources(package: &Package) -> Result<Vec<(PathBuf, String)>, ReadError> {
    let mut files = Vec::new();
    for path in sources(package)? {
        let text = read(&path)?;
        files.push((path, text));
    }
    Ok(files)
}

/// The source files of a package that are not test code, read, as
/// [`judge`] tells the two apart. An item under `#[cfg(test)]` in a shipped
/// file is the caller's to pass over.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub(crate) fn shipped(package: &Package) -> Result<Vec<(PathBuf, String)>, ReadError> {
    let files = read_sources(package)?;
    let scans: Vec<Scan> = files
        .iter()
        .map(|(_, text)| scan("", text, false))
        .collect();
    let tests = test_code(&files, &scans);
    Ok(files
        .into_iter()
        .zip(tests)
        .filter(|(_, test)| !test)
        .map(|(file, _)| file)
        .collect())
}

/// The directory the modules a file declares are looked for in.
fn module_directory(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new(""));
    match file.file_stem().and_then(OsStr::to_str) {
        Some("lib" | "main" | "mod") | None => parent.to_path_buf(),
        Some(stem) => parent.join(stem),
    }
}

/// The text of the file at `path`. Every rule reads a file through it, so
/// one that cannot be read is named the same way by each.
pub(crate) fn read(path: &Path) -> Result<String, ReadError> {
    std::fs::read_to_string(path).map_err(|source| ReadError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// The text of the file at `path`, or `None` where there is no such file:
/// for what a rule reads only where a crate has it.
pub(crate) fn read_if_file(path: &Path) -> Result<Option<String>, ReadError> {
    if !path.is_file() {
        return Ok(None);
    }
    read(path).map(Some)
}

/// Every `.rs` file under `directory`, which may not exist.
pub(crate) fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    if !directory.is_dir() {
        return Ok(());
    }
    for path in entries(directory)? {
        if path.is_dir() {
            collect(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

struct Scanner<'a> {
    file: &'a str,
    lines: Vec<&'a str>,
    unsafe_allowed: bool,
    scan: Scan,
}

impl Scanner<'_> {
    fn find(&mut self, line: usize, rule: Rule, what: String) {
        self.scan.findings.push(Finding {
            file: self.file.to_owned(),
            line,
            rule,
            what,
        });
    }

    /// Reads one nesting level of tokens. `top` is the file's own level,
    /// where a declared test module names a file beside this one.
    ///
    /// Each turn moves on by a token at least, so there are no more turns
    /// than tokens. The loop is bounded by that count rather than by the
    /// index alone, so a reading that ever fell back or stood still would
    /// end, with what it found so far, rather than turn for ever.
    fn level(&mut self, tokens: &[TokenTree], in_test: bool, top: bool) {
        let mut at = 0;
        for _ in 0..tokens.len() {
            let Some(tree) = tokens.get(at) else {
                break;
            };
            if let Some(attribute) = Attribute::at(tokens, at) {
                at = self.attribute(tokens, &attribute, top);
                continue;
            }
            match tree {
                TokenTree::Group(inner) => self.level(&trees(inner.stream()), in_test, false),
                TokenTree::Ident(ident) => {
                    self.ident(tokens, at, &ident.to_string(), line(tree), in_test);
                }
                TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
            at += 1;
        }
    }

    /// Judges an attribute, and answers where reading goes on.
    fn attribute(&mut self, tokens: &[TokenTree], attribute: &Attribute, top: bool) -> usize {
        if suppresses(&attribute.body) {
            self.find(
                attribute.line,
                Rule::Suppressed,
                "a lint is suppressed here; change the code, or change the rule for everyone"
                    .to_owned(),
            );
        }
        if is_cfg_test(&attribute.body) {
            if attribute.inner {
                self.scan.wholly_test |= top;
                self.level(tokens.get(attribute.next..).unwrap_or_default(), true, top);
                return tokens.len();
            }
            if let Some(end) = item_end(tokens, attribute.next) {
                let item = tokens.get(attribute.next..end).unwrap_or_default();
                if top && let Some(name) = declared_module(item) {
                    self.scan.test_modules.push(name);
                }
                self.level(item, true, false);
                return end;
            }
        }
        let derives = derived(&attribute.body);
        if derives
            .iter()
            .any(|name| name == "Debug" || name == "Serialize")
        {
            self.leaks(tokens, attribute.next);
        }
        attribute.next
    }

    fn ident(&mut self, tokens: &[TokenTree], at: usize, name: &str, line: usize, in_test: bool) {
        let previous = at.checked_sub(1).and_then(|before| tokens.get(before));
        let next = tokens.get(at + 1);
        match name {
            "struct" | "enum" | "union" if !in_test => self.built_over(tokens, at),
            "type" if !in_test => self.alias(tokens, at),
            "unwrap" | "expect" => {
                let called = group(next, Delimiter::Parenthesis).is_some();
                if called && !in_test && !is_ident(previous, "fn") {
                    self.find(
                        line,
                        Rule::Stops,
                        format!("`{name}(` outside #[cfg(test)]; answer an error value instead"),
                    );
                }
            }
            "panic" | "todo" => {
                let invoked =
                    is_punct(next, '!') && matches!(tokens.get(at + 2), Some(TokenTree::Group(_)));
                if invoked && !in_test {
                    self.find(
                        line,
                        Rule::Stops,
                        format!("`{name}!` outside #[cfg(test)]; answer an error value instead"),
                    );
                }
            }
            "unsafe" => self.unsafe_at(next, line),
            "serde_json" if !in_test => self.read_past_json(tokens, at, line),
            _ => {}
        }
    }

    /// Judges the path that starts at `serde_json`, at `at`: a reader of
    /// [`READERS`] called by its path or imported, alone or among others in
    /// braces.
    fn read_past_json(&mut self, tokens: &[TokenTree], at: usize, line: usize) {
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

    fn unsafe_at(&mut self, next: Option<&TokenTree>, line: usize) {
        if !self.unsafe_allowed {
            self.find(
                line,
                Rule::Unsafe,
                "`unsafe` in a crate that forbids it; only a crate whose row allows it may hold it"
                    .to_owned(),
            );
            return;
        }
        let block = group(next, Delimiter::Brace).is_some() || is_ident(next, "impl");
        if block && !self.safety_above(line) {
            self.find(
                line,
                Rule::Unsafe,
                "`unsafe` without a `// SAFETY:` comment on the lines directly above it".to_owned(),
            );
        }
    }

    /// Whether the comment lines directly above `line` say why the `unsafe`
    /// on it is sound.
    fn safety_above(&self, line: usize) -> bool {
        self.lines
            .get(..line.saturating_sub(1))
            .unwrap_or_default()
            .iter()
            .rev()
            .map(|above| above.trim())
            .take_while(|above| above.starts_with("//"))
            .any(|above| above.contains("SAFETY:"))
    }

    /// Judges the declaration of a type of [`BUILT_OVER_SECRETS`], whose
    /// keyword is at `at`: every field it holds, named or not, and what
    /// every variant carries, holds a type of [`SECRET_TYPES`], so that a
    /// field of the type redacts as the rule takes it to.
    fn built_over(&mut self, tokens: &[TokenTree], at: usize) {
        let Some(name @ TokenTree::Ident(ident)) = tokens.get(at + 1) else {
            return;
        };
        let declared = ident.to_string();
        if !BUILT_OVER_SECRETS.iter().any(|built| *built == declared) {
            return;
        }
        let enumerated = is_ident(tokens.get(at), "enum");
        let body = tokens
            .get(at + 2..)
            .unwrap_or_default()
            .iter()
            .take_while(|tree| !is_punct(Some(tree), ';'))
            .find_map(|tree| {
                group(Some(tree), Delimiter::Brace)
                    .or_else(|| group(Some(tree), Delimiter::Parenthesis))
            })
            .unwrap_or_default();
        // Each part is read from what is left past the comma before it, so
        // the reading moves forward by what it slices off, never by an index
        // it works out, and ends where no token is left.
        let mut rest = body.as_slice();
        let mut open = Vec::new();
        while let [_, ..] = rest {
            let end = type_end(rest, 0);
            let part = rest.get(after_prelude(rest, 0)..end).unwrap_or_default();
            let carried = if enumerated {
                part.iter()
                    .find_map(|tree| match tree {
                        TokenTree::Group(inner) => Some(trees(inner.stream())),
                        TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
                    })
                    .unwrap_or_default()
            } else {
                part.to_vec()
            };
            let holds_nothing = enumerated && carried.is_empty();
            if !holds_nothing && !holds_secret(&carried, false) {
                open.push(
                    part.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            rest = rest
                .get(end..)
                .and_then(|comma| comma.get(1..))
                .unwrap_or_default();
        }
        if !open.is_empty() {
            self.find(
                line(name),
                Rule::Leak,
                format!(
                    "`{declared}` is a type the rules read as built over a secret, so each of its fields holds a Secret or a SecretText, and `{}` does not",
                    open.join("`, `")
                ),
            );
        }
    }

    /// Judges the fields of the struct, enum or union that starts at `from`
    /// and derives `Debug` or `Serialize`.
    fn leaks(&mut self, tokens: &[TokenTree], from: usize) {
        let start = after_prelude(tokens, from);
        let keyword = tokens.get(start);
        let body = tokens
            .get(start..)
            .unwrap_or_default()
            .iter()
            .take_while(|tree| !is_punct(Some(tree), ';'))
            .find_map(|tree| group(Some(tree), Delimiter::Brace));
        let Some(body) = body else {
            let held = group(tokens.get(start + 2), Delimiter::Parenthesis);
            if let (Some(name), Some(held)) = (tokens.get(start + 1), held) {
                self.address(name, &held);
            }
            return;
        };
        if is_ident(keyword, "enum") {
            for variant in body.split(|tree| is_punct(Some(tree), ',')) {
                self.variant(variant);
            }
        } else if is_ident(keyword, "struct") || is_ident(keyword, "union") {
            self.fields(&body);
        }
    }

    /// Judges one variant of an enum: its named fields, and its own name.
    ///
    /// A variant named like a credential says what it carries, so what it
    /// carries is held in a redacting type: `Token(Secret<String>)`, not
    /// `Token(String)`. One that carries nothing, as the name of a kind of
    /// credential does, has nothing to print, and one that carries a count
    /// of them, `Tokens(u32)`, prints a count.
    fn variant(&mut self, tokens: &[TokenTree]) {
        let start = after_prelude(tokens, 0);
        let (Some(name @ TokenTree::Ident(_)), Some(TokenTree::Group(carried))) =
            (tokens.get(start), tokens.get(start + 1))
        else {
            return;
        };
        let carried_tokens = trees(carried.stream());
        let before = self.scan.findings.len();
        if carried.delimiter() == Delimiter::Brace {
            self.fields(&carried_tokens);
        }
        // A field that was just named is the same credential.
        let named = self.scan.findings.len() > before;
        let variant = name.to_string();
        if carried.delimiter() == Delimiter::Parenthesis {
            self.address(name, &carried_tokens);
        }
        if credential(&variant)
            && !named
            && !holds_secret(&carried_tokens, true)
            && !plain::holds_none(&variant, &carried_tokens)
        {
            self.find(
                line(name),
                Rule::Leak,
                format!(
                    "`{variant}` may carry a credential and its type derives Debug or Serialize; carry it in a Secret or a SecretText"
                ),
            );
        }
    }

    /// Each turn moves on by a token at least, so the tokens bound the
    /// turns, as in `Scanner::level`.
    fn fields(&mut self, tokens: &[TokenTree]) {
        let mut at = 0;
        for _ in 0..tokens.len() {
            let Some(tree) = tokens.get(at) else {
                break;
            };
            let named = matches!(tree, TokenTree::Ident(_)) && lone_colon(tokens.get(at + 1));
            if !named {
                at += 1;
                continue;
            }
            let end = type_end(tokens, at + 2);
            let field = tree.to_string();
            let kept = tokens.get(at + 2..end).unwrap_or_default();
            if credential(&field) && !holds_secret(kept, true) && !plain::holds_none(&field, kept) {
                self.find(
                    line(tree),
                    Rule::Leak,
                    format!(
                        "`{field}` may hold a credential and its type derives Debug or Serialize; hold it in a Secret or a SecretText"
                    ),
                );
            }
            self.address(tree, kept);
            at = end;
        }
    }
}

/// An attribute: `#[…]` or `#![…]`.
pub(crate) struct Attribute {
    /// Whether it is written `#![…]`, and so applies to what encloses it.
    pub(crate) inner: bool,
    /// What is between the brackets.
    pub(crate) body: Vec<TokenTree>,
    /// The index of the token after it.
    pub(crate) next: usize,
    /// The line its `#` is on.
    pub(crate) line: usize,
}

impl Attribute {
    pub(crate) fn at(tokens: &[TokenTree], at: usize) -> Option<Self> {
        let hash = tokens.get(at)?;
        if !is_punct(Some(hash), '#') {
            return None;
        }
        let inner = is_punct(tokens.get(at + 1), '!');
        let bracket = at + 1 + usize::from(inner);
        let body = group(tokens.get(bracket), Delimiter::Bracket)?;
        Some(Self {
            inner,
            body,
            next: bracket + 1,
            line: line(hash),
        })
    }
}

pub(crate) fn trees(stream: TokenStream) -> Vec<TokenTree> {
    stream.into_iter().collect()
}

pub(crate) fn line(tree: &TokenTree) -> usize {
    tree.span().start().line
}

pub(crate) fn is_ident(tree: Option<&TokenTree>, name: &str) -> bool {
    matches!(tree, Some(TokenTree::Ident(ident)) if ident == name)
}

pub(crate) fn is_punct(tree: Option<&TokenTree>, character: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == character)
}

/// A `:` that is not half of a `::`.
fn lone_colon(tree: Option<&TokenTree>) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == ':' && punct.spacing() == Spacing::Alone)
}

/// The tokens inside `tree`, when it is a group of the given delimiter.
pub(crate) fn group(tree: Option<&TokenTree>, delimiter: Delimiter) -> Option<Vec<TokenTree>> {
    match tree {
        Some(TokenTree::Group(inner)) if inner.delimiter() == delimiter => {
            Some(trees(inner.stream()))
        }
        _ => None,
    }
}

/// Whether an attribute's body suppresses a lint: `allow(…)`, `expect(…)`,
/// or a `cfg_attr` that applies either.
fn suppresses(body: &[TokenTree]) -> bool {
    let first = body.first();
    if is_ident(first, "allow") || is_ident(first, "expect") {
        return true;
    }
    is_ident(first, "cfg_attr")
        && group(body.get(1), Delimiter::Parenthesis).is_some_and(|inner| {
            inner
                .split(|tree| is_punct(Some(tree), ','))
                .skip(1)
                .any(suppresses)
        })
}

/// Whether an attribute's body is `cfg(test)`, exactly.
pub(crate) fn is_cfg_test(body: &[TokenTree]) -> bool {
    body.len() == 2
        && is_ident(body.first(), "cfg")
        && group(body.get(1), Delimiter::Parenthesis)
            .is_some_and(|inner| inner.len() == 1 && is_ident(inner.first(), "test"))
}

/// The names an attribute derives, wherever in it `derive(…)` is written.
fn derived(body: &[TokenTree]) -> Vec<String> {
    let mut names = Vec::new();
    for (at, tree) in body.iter().enumerate() {
        let Some(inner) = group(Some(tree), Delimiter::Parenthesis) else {
            continue;
        };
        if is_ident(
            at.checked_sub(1).and_then(|before| body.get(before)),
            "derive",
        ) {
            names.extend(
                inner
                    .iter()
                    .filter(|tree| matches!(tree, TokenTree::Ident(_)))
                    .map(ToString::to_string),
            );
        } else {
            names.extend(derived(&inner));
        }
    }
    names
}

/// The index after an item's further attributes and its visibility. Each
/// attribute is two tokens at least, so the tokens bound the turns, as in
/// `Scanner::level`.
pub(crate) fn after_prelude(tokens: &[TokenTree], from: usize) -> usize {
    let mut at = from;
    for _ in 0..tokens.len() {
        let Some(attribute) = Attribute::at(tokens, at) else {
            break;
        };
        at = attribute.next;
    }
    if is_ident(tokens.get(at), "pub") {
        at += 1;
        if group(tokens.get(at), Delimiter::Parenthesis).is_some() {
            at += 1;
        }
    }
    at
}

/// The index after the item that starts at `from`: after its body, or after
/// the `;` that ends it. `None` when what starts there is not an item.
pub(crate) fn item_end(tokens: &[TokenTree], from: usize) -> Option<usize> {
    let start = after_prelude(tokens, from);
    let keyword = tokens.get(start)?;
    if !ITEM_KEYWORDS
        .iter()
        .any(|word| is_ident(Some(keyword), word))
    {
        return None;
    }
    let rest = tokens.get(start..).unwrap_or_default();
    let length = rest
        .iter()
        .position(|tree| is_punct(Some(tree), ';') || group(Some(tree), Delimiter::Brace).is_some())
        .map_or(rest.len(), |last| last + 1);
    Some(start + length)
}

/// The name of the module an item declares without a body: `mod name;`.
fn declared_module(item: &[TokenTree]) -> Option<String> {
    let start = after_prelude(item, 0);
    let declared = is_ident(item.get(start), "mod") && is_punct(item.get(start + 2), ';');
    match item.get(start + 1) {
        Some(TokenTree::Ident(name)) if declared => Some(name.to_string()),
        _ => None,
    }
}

/// The index of the comma that ends the type starting at `from`, or the end
/// of the tokens. A comma between `<` and `>` belongs to the type.
fn type_end(tokens: &[TokenTree], from: usize) -> usize {
    let mut depth = 0_usize;
    for (at, tree) in tokens.iter().enumerate().skip(from) {
        let arrow = at
            .checked_sub(1)
            .and_then(|before| tokens.get(before))
            .is_some_and(|before| is_punct(Some(before), '-'));
        if is_punct(Some(tree), '<') {
            depth += 1;
        } else if is_punct(Some(tree), '>') && !arrow {
            depth = depth.saturating_sub(1);
        } else if is_punct(Some(tree), ',') && depth == 0 {
            return at;
        }
    }
    tokens.len().max(from)
}

/// Whether the name of a field or of a variant says it may hold a
/// credential: `api_key` and `ApiKey` alike, and not `token_type`.
pub(crate) fn credential(name: &str) -> bool {
    !plain::credentials(name).is_empty()
}

/// What a list of words such as [`CREDENTIALS`] lists: each line's
/// words, but for a blank line, a comment, which starts with `#`, and a
/// line that starts with `-`, which [`about`] reads.
fn listed(text: &str) -> Vec<Vec<&str>> {
    text.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#') && !line.starts_with('-'))
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|entry| !entry.is_empty())
        .collect()
}

/// The words of a list such as [`CREDENTIALS`] that, straight after a
/// line's words, make a name say what a credential is called or of what
/// kind: each line that starts with `-`, without it.
fn about(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('-'))
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .collect()
}

/// The words of a name, in lower case: what `_` parts, and what a capital
/// starts after a small letter or before one, so `APIKey` is `api`, `key`.
fn words(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let mut words = vec![String::new()];
    for (at, letter) in letters.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|before| letters.get(before));
        let starts = letter.is_uppercase()
            && (before.is_some_and(|before| before.is_lowercase() || before.is_ascii_digit())
                || (before.is_some_and(|before| before.is_uppercase())
                    && letters
                        .get(at + 1)
                        .is_some_and(|after| after.is_lowercase())));
        if *letter == '_' || starts {
            words.push(String::new());
        }
        if let (Some(word), true) = (words.last_mut(), *letter != '_') {
            word.extend(letter.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

/// Whether a type is, or wraps, one of the redacting types, or, where
/// `built` is true, a type built over one of them. A type built over a
/// secret is judged with `built` false: it is built over the redacting
/// types themselves, so its redaction rests on them rather than on a chain
/// of names.
fn holds_secret(kept: &[TokenTree], built: bool) -> bool {
    kept.iter().any(|tree| match tree {
        TokenTree::Ident(ident) => {
            SECRET_TYPES.iter().any(|name| ident == name)
                || (built && BUILT_OVER_SECRETS.iter().any(|name| ident == name))
        }
        TokenTree::Group(inner) => holds_secret(&trees(inner.stream()), built),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

mod address;
mod plain;

#[cfg(test)]
mod tests;
