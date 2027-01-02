//! A file as Forgejo reads it.
//!
//! Forgejo reads each line as its `GetCodeOwnersFromReader` does: the line
//! is split into words at spaces and tabs, a `\` takes the character after
//! it into its word and is dropped, and an unescaped `#` ends the line. The
//! first word is a Go regular expression, matched between `^` and `$`
//! exactly as Forgejo writes it, ungrouped, so `a|b` is `^a|b$`; the rest
//! are owners. Because the `\` is dropped, `README\.md` is the expression
//! `README.md`, whose `.` is any character: a regular expression's escape
//! is written `\\`.

use regex::{RegexBuilder, RegexSetBuilder};

use crate::file::{Matcher, Parts, Rule};
use crate::github::parted;
use crate::skipped::Reason;
use crate::{Error, Limits, Owner, Skipped};

/// The longest line Go's `bufio.Scanner` reads, its line end included: at
/// a longer one Forgejo stops reading the file.
const MOST_SCANNED: usize = 64 * 1024;

/// `text` read as Forgejo reads it.
///
/// # Errors
///
/// [`Error::Compiled`] where its expressions compile to more than `limits`
/// allow together.
pub(crate) fn read(text: &str, limits: Limits) -> Result<Parts, Error> {
    let mut parts = Parts::default();
    let mut expressions = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let number = at.saturating_add(1);
        if line.len() >= MOST_SCANNED {
            parts
                .skipped
                .push(Skipped::new(number, Reason::EndsReading));
            break;
        }
        match rule(line, number, limits) {
            Ok(Some((rule, expression))) => {
                parts.rules.push(rule);
                parts.matchers.push(Matcher::Expression);
                expressions.push(expression);
            }
            Ok(None) => {}
            Err(reason) => parts.skipped.push(Skipped::new(number, reason)),
        }
    }
    if !expressions.is_empty() {
        let set = RegexSetBuilder::new(&expressions)
            .size_limit(limits.most_compiled())
            .dfa_size_limit(limits.most_compiled())
            .build()
            .map_err(|_| Error::Compiled {
                most: limits.most_compiled(),
            })?;
        parts.set = Some(set);
    }
    Ok(parts)
}

/// The rule `line` writes, and the expression it matches a path by;
/// `None` where it holds no word.
fn rule(line: &str, number: usize, limits: Limits) -> Result<Option<(Rule, String)>, Reason> {
    if line.len() > limits.most_line_bytes() {
        return Err(Reason::TooLong { bytes: line.len() });
    }
    let words = words(line);
    let Some((written, named)) = words.split_first() else {
        return Ok(None);
    };
    if named.is_empty() {
        return Err(Reason::NoOwner);
    }
    if named.len() > limits.most_owners() {
        return Err(Reason::TooManyOwners {
            owners: named.len(),
        });
    }
    let (negated, pattern) = match written.strip_prefix('!') {
        Some(negated) => (true, negated),
        None => (false, written.as_str()),
    };
    if pattern.len() > limits.most_pattern_bytes() {
        return Err(Reason::PatternTooLong);
    }
    let expression =
        lunarlight_re2::rust(&format!("^{pattern}$")).map_err(|error| Reason::Regex {
            why: error.to_string(),
        })?;
    RegexBuilder::new(&expression)
        .size_limit(limits.most_compiled_line())
        .build()
        .map_err(|error| match error {
            regex::Error::CompiledTooBig(_) => Reason::Compiled {
                most: limits.most_compiled_line(),
            },
            other => Reason::Regex {
                why: other.to_string(),
            },
        })?;
    let owners: Vec<Owner> = named.iter().filter_map(|word| owner(word)).collect();
    if owners.is_empty() {
        return Err(Reason::NoOwner);
    }
    let rule = Rule {
        line: number,
        pattern: pattern.to_owned(),
        negated,
        owners,
        section: None,
        optional: false,
        approvals: 0,
    };
    Ok(Some((rule, expression)))
}

/// `rules` written as Forgejo reads them: each its pattern, a `!` before
/// it where it is negated, and its owners, on a line of its own, each word
/// with a `\` before each `\`, `#` and space in it, which Forgejo's words
/// take that way.
pub(crate) fn write(rules: &[Rule]) -> String {
    let mut written = String::new();
    for rule in rules {
        let mut line = String::new();
        if rule.negated {
            line.push('!');
        }
        escape(&mut line, &rule.pattern);
        for owner in &rule.owners {
            line.push(' ');
            escape(&mut line, owner.as_str());
        }
        // Forgejo trims the line before it splits it, which would take a
        // space the last word ends in with its `\` before it: a comment
        // after it keeps it.
        if line.ends_with(char::is_whitespace) {
            line.push_str(" #");
        }
        written.push_str(&line);
        written.push('\n');
    }
    written
}

/// `word` added to `line` as one of Forgejo's words: a `\` before each
/// character that would end it, begin an escape or begin a comment.
fn escape(line: &mut String, word: &str) {
    for character in word.chars() {
        if character == '\\' || character == '#' || character.is_whitespace() {
            line.push('\\');
        }
        line.push(character);
    }
}

/// The words of `line`, as Forgejo's `TokenizeCodeOwnersLine` splits it:
/// each tab is a space before the line is walked, so a tab after a `\` is
/// an escaped space.
fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut escaped = false;
    let spaced = line.trim().chars().map(|character| match character {
        '\t' => ' ',
        other => other,
    });
    for character in spaced {
        if escaped {
            word.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '#' {
            break;
        } else if character == ' ' {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        } else {
            word.push(character);
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The owner `word` names, where Forgejo could find one: a login, or an
/// organisation's team, `org/team`, with or without an `@` before it.
fn owner(word: &str) -> Option<Owner> {
    let name = word.strip_prefix('@').unwrap_or(word);
    if name.is_empty() || name.contains('@') || !parted(name) {
        return None;
    }
    let written = format!("@{name}");
    match name.matches('/').count() {
        0 => Some(Owner::User(written)),
        1 => Some(Owner::Team(written)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
