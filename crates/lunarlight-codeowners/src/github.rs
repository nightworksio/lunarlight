//! A file as GitHub reads it.
//!
//! GitHub's patterns follow gitignore, with what GitHub documents as not
//! working left out: a pattern starting with `!` or `\#`, and `[ ]`. A `\`
//! takes the next character as itself where that is a space, a tab, `\`,
//! `#`, `[` or `]`, and nowhere else: GitHub's documentation does not say
//! so, and its API does, in what it answers of a file with another `\` in
//! it. A line GitHub cannot read is skipped whole, and so is one that names
//! an owner GitHub does not read.

use lunarlight_glob::{Glob, Options};

use crate::file::{Matcher, Parts, Rule};
use crate::skipped::Reason;
use crate::{Limits, Owner, Skipped};

/// What begins a comment, a whole line's or the rest of one's after its
/// pattern.
const COMMENT: char = '#';

/// What stands before a character that is taken as itself.
const ESCAPE: char = '\\';

/// The characters an [`ESCAPE`] may stand before.
const ESCAPED: [char; 6] = [' ', '\t', ESCAPE, '#', '[', ']'];

/// `text` read as GitHub reads it.
pub(crate) fn read(text: &str, limits: Limits) -> Parts {
    let mut parts = Parts::default();
    for (at, line) in text.lines().enumerate() {
        let number = at.saturating_add(1);
        match rule(line, limits) {
            Ok(Some((pattern, owners, globs))) => {
                parts.rules.push(Rule {
                    line: number,
                    pattern: pattern.to_owned(),
                    negated: false,
                    owners,
                    section: None,
                    optional: false,
                    approvals: 0,
                });
                parts.matchers.push(Matcher::Globs(globs));
            }
            Ok(None) => {}
            Err(reason) => parts.skipped.push(Skipped::new(number, reason)),
        }
    }
    parts
}

/// A rule's pattern, owners and globs.
type Read<'line> = (&'line str, Vec<Owner>, Vec<Glob>);

/// The rule `line` writes; `None` where it is blank or a comment.
fn rule(line: &str, limits: Limits) -> Result<Option<Read<'_>>, Reason> {
    if line.len() > limits.most_line_bytes() {
        return Err(Reason::TooLong { bytes: line.len() });
    }
    let (pattern, rest) = split(line.trim_start());
    if pattern.is_empty() || pattern.starts_with(COMMENT) {
        return Ok(None);
    }
    let named: Vec<&str> = rest
        .split_whitespace()
        .take_while(|word| !word.starts_with(COMMENT))
        .collect();
    if named.len() > limits.most_owners() {
        return Err(Reason::TooManyOwners {
            owners: named.len(),
        });
    }
    if pattern.len() > limits.most_pattern_bytes() {
        return Err(Reason::PatternTooLong);
    }
    let globs = globs(pattern)?;
    let owners = named
        .into_iter()
        .map(|word| {
            owner(word).ok_or_else(|| Reason::NotAnOwner {
                word: word.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some((pattern, owners, globs)))
}

/// `line` parted at its first white space that no [`ESCAPE`] takes: the
/// pattern before it, and the rest.
fn split(line: &str) -> (&str, &str) {
    let mut escaped = false;
    let end = line.find(|character: char| {
        let ends = character.is_whitespace() && !escaped;
        escaped = character == ESCAPE && !escaped;
        ends
    });
    line.split_at(end.unwrap_or(line.len()))
}

/// Whether GitHub reads each character of `pattern`: no class, and no
/// [`ESCAPE`] before a character that is none of [`ESCAPED`].
fn read_whole(pattern: &str) -> Result<(), Reason> {
    let mut characters = pattern.chars();
    while let Some(character) = characters.next() {
        if character == '[' {
            return Err(Reason::Class);
        }
        if character == ESCAPE
            && !characters
                .next()
                .is_some_and(|next| ESCAPED.contains(&next))
        {
            return Err(Reason::Escape);
        }
    }
    Ok(())
}

/// The globs a path matches `pattern` by, any one of them, following
/// gitignore: a `/` first or within anchors it at the root, and otherwise
/// it matches at any depth; `**` stands for any directories; a `/` last
/// takes everything within; a last segment `*` takes only the files
/// directly within; and any other pattern takes the path it names and
/// everything within it.
fn globs(pattern: &str) -> Result<Vec<Glob>, Reason> {
    if pattern.starts_with('!') {
        return Err(Reason::Negated);
    }
    if pattern.starts_with("\\#") {
        return Err(Reason::EscapedComment);
    }
    read_whole(pattern)?;
    let (rooted, body) = pattern
        .strip_prefix('/')
        .map_or((false, pattern), |body| (true, body));
    let (directory, body) = body
        .strip_suffix('/')
        .map_or((false, body), |body| (true, body));
    if body.split('/').any(str::is_empty) {
        return Err(Reason::NoPath);
    }
    let anchored = if rooted || body.contains('/') {
        body.to_owned()
    } else {
        format!("**/{body}")
    };
    let within = format!("{anchored}/**");
    let written = if directory {
        vec![within]
    } else if body.rsplit('/').next() == Some("*") {
        vec![anchored]
    } else {
        vec![anchored, within]
    };
    written
        .iter()
        .map(|glob| {
            let options = Options::new().escapes(true);
            Glob::with(glob, options).map_err(|_| Reason::PatternTooLong)
        })
        .collect()
}

/// `rules` written as GitHub reads them: each its pattern and its owners,
/// on a line of its own. A pattern is kept as it was written, its escapes
/// too, so it holds no other space and does not start with `#`, and an
/// owner GitHub reads does not either: each is written as it is.
pub(crate) fn write(rules: &[Rule]) -> String {
    let mut written = String::new();
    for rule in rules {
        written.push_str(&rule.pattern);
        for owner in &rule.owners {
            written.push(' ');
            written.push_str(owner.as_str());
        }
        written.push('\n');
    }
    written
}

/// The owner `word` names, where GitHub reads one: `@login`, `@org/team`
/// or an email address.
pub(crate) fn owner(word: &str) -> Option<Owner> {
    let Some(name) = word.strip_prefix('@') else {
        return email(word).then(|| Owner::Email(word.to_owned()));
    };
    if name.contains('@') || !parted(name) {
        return None;
    }
    match name.matches('/').count() {
        0 => Some(Owner::User(word.to_owned())),
        1 => Some(Owner::Team(word.to_owned())),
        _ => None,
    }
}

/// Whether `word` is an email address: something, an `@`, and a domain,
/// with no `/`.
fn email(word: &str) -> bool {
    word.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && !domain.is_empty() && !domain.contains('@') && !word.contains('/')
    })
}

/// Whether `name` is written, and each of its `/`-parted parts is.
pub(crate) fn parted(name: &str) -> bool {
    name.split('/').all(|part| !part.is_empty())
}

#[cfg(test)]
mod tests;
