//! A file as GitLab reads it.
//!
//! GitLab reads each line as its `Gitlab::CodeOwners::File` does: a
//! heading opens a section, an entry is a pattern and the owners after it,
//! each section keeps one entry for each pattern, and its patterns are
//! matched by Ruby's `File.fnmatch`, which [`fnmatch`] turns into a glob.

mod fnmatch;
mod references;

use std::collections::HashMap;

use lunarlight_bytes::{decimal, leading_digits};
use lunarlight_glob::{Glob, Options};

use crate::file::{Matcher, Parts, Rule, Section};
use crate::skipped::Reason;
use crate::{Limits, Owner, Skipped};

/// GitLab's name for the section before any heading.
const DEFAULT: &str = "codeowners";

/// The characters Ruby's `\s` takes, which GitLab splits an entry and reads
/// a heading by.
const fn space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// `line` without what Ruby's `strip` takes from each end: its spaces and
/// NULs.
fn strip(line: &str) -> &str {
    line.trim_matches(|character| space(character) || character == '\0')
}

/// A heading's section and what its entries take from it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Heading {
    name: String,
    optional: bool,
    approvals: u32,
    /// The owners an entry naming none takes, as the heading writes them.
    defaults: String,
}

/// An entry as it is read, before the section keeps it or a later one
/// replaces it.
struct Entry {
    rule: Rule,
    matcher: Matcher,
}

/// A section as it is read: its entries by their pattern as GitLab writes
/// it, in the order GitLab asks them.
#[derive(Default)]
struct Kept {
    name: String,
    order: Vec<usize>,
    by_pattern: HashMap<String, usize>,
}

/// `text` read as GitLab reads it.
pub(crate) fn read(text: &str, limits: Limits) -> Parts {
    let mut entries: Vec<Option<Entry>> = Vec::new();
    let mut skipped = Vec::new();
    let mut sections = vec![Kept {
        name: DEFAULT.to_owned(),
        ..Kept::default()
    }];
    // The first section of each name in lower case, so that a heading is
    // found without folding every name before it again.
    let mut lowered = HashMap::from([(DEFAULT.to_lowercase(), 0)]);
    let mut section = 0;
    let mut heading = Heading {
        name: DEFAULT.to_owned(),
        optional: false,
        approvals: 0,
        defaults: String::new(),
    };
    for (at, written) in text.lines().enumerate() {
        let number = at.saturating_add(1);
        if written.len() > limits.most_line_bytes() {
            skipped.push(Skipped::new(
                number,
                Reason::TooLong {
                    bytes: written.len(),
                },
            ));
            continue;
        }
        let line = strip(written);
        if line.chars().all(char::is_whitespace) || line.starts_with('#') {
            continue;
        }
        match headed(line, limits) {
            Some(Ok(read)) => {
                section = named(&mut sections, &mut lowered, &read.name);
                heading = read;
            }
            Some(Err(reason)) => skipped.push(Skipped::new(number, reason)),
            None => match entry(line, number, &heading, section, limits) {
                Ok(read) => keep(&mut sections, &mut entries, &mut skipped, read, number),
                Err(reason) => skipped.push(Skipped::new(number, reason)),
            },
        }
    }
    gathered(sections, entries, skipped)
}

/// The section a heading of `name` opens, by its index, added where GitLab
/// adds one.
///
/// GitLab finds a section by its name ignoring case, but only once a
/// heading has added a section: while the default section is the last one
/// added, a heading's name is taken as written, so `[CODEOWNERS]` first
/// opens a section of its own, and `[codeowners]` goes on with the default
/// one. `lowered` holds the first section of each name in lower case.
fn named(sections: &mut Vec<Kept>, lowered: &mut HashMap<String, usize>, name: &str) -> usize {
    let last_is_default = sections.last().is_some_and(|last| last.name == DEFAULT);
    let folded = name.to_lowercase();
    let found = if last_is_default {
        name.to_owned()
    } else {
        lowered
            .get(&folded)
            .and_then(|at| sections.get(*at))
            .map_or_else(|| name.to_owned(), |kept| kept.name.clone())
    };
    if let Some(at) = sections.iter().position(|kept| kept.name == found) {
        return at;
    }
    sections.push(Kept {
        name: found,
        ..Kept::default()
    });
    let at = sections.len().saturating_sub(1);
    lowered.entry(folded).or_insert(at);
    at
}

/// The heading `line` writes, read as GitLab's `SectionParser::HEADER_REGEX`
/// reads one: `[Name]`, or `^[Name]` for an optional section, the name
/// running to the first `]`; then an approvals count in brackets, only where
/// it holds digits and spaces alone; then default owners, as far as `@`,
/// letters, digits, `_`, `.`, `-`, `/` and spaces run, the rest of the line
/// unread. `None` where the line does not start as a heading does.
///
/// # Errors
///
/// [`Reason::UnclosedHeading`] where its name never closes, which GitLab
/// reads as nothing, and [`Reason::TooManyOwners`] where it names more
/// default owners than are read.
fn headed(line: &str, limits: Limits) -> Option<Result<Heading, Reason>> {
    let (optional, opened) = match line.strip_prefix("^[") {
        Some(opened) => (true, opened),
        None => (false, line.strip_prefix('[')?),
    };
    let Some((name, after)) = opened.split_once(']') else {
        return Some(Err(Reason::UnclosedHeading));
    };
    let (approvals, after) = match after.strip_prefix('[').and_then(|counted| {
        let count = counted
            .trim_start_matches(|character: char| character.is_ascii_digit() || space(character));
        let written = counted.get(..counted.len().saturating_sub(count.len()))?;
        count.strip_prefix(']').map(|rest| (written, rest))
    }) {
        Some((written, rest)) => (number(written), rest),
        None => (0, after),
    };
    let defaults = after
        .split(|character: char| {
            !(character.is_ascii_alphanumeric()
                || space(character)
                || matches!(character, '@' | '_' | '.' | '-' | '/'))
        })
        .next()
        .unwrap_or_default();
    let defaults = strip(defaults);
    let owners = references::owners(defaults).len();
    if owners > limits.most_owners() {
        return Some(Err(Reason::TooManyOwners { owners }));
    }
    Some(Ok(Heading {
        name: name.to_owned(),
        optional,
        approvals,
        defaults: defaults.to_owned(),
    }))
}

/// The number Ruby's `to_i` reads at the start of `written`: its leading
/// spaces skipped, then as many digits as follow, 0 where none do. A
/// number past `u32` is the most `u32` holds.
fn number(written: &str) -> u32 {
    let written = written.trim_start_matches(space);
    let digits = written.get(..leading_digits(written)).unwrap_or_default();
    if digits.is_empty() {
        return 0;
    }
    decimal(digits, u32::MAX.into())
        .and_then(|read| u32::try_from(read).ok())
        .unwrap_or(u32::MAX)
}

/// The entry `line` writes under `heading`, read as GitLab's
/// `extract_entry_info` reads one: the pattern runs to the first space no
/// `\` stands before, and the owners are the rest of the line, or the
/// heading's where the rest is blank. A `!` first makes it an exemption,
/// which names no owner.
fn entry(
    line: &str,
    number: usize,
    heading: &Heading,
    section: usize,
    limits: Limits,
) -> Result<(String, Entry), Reason> {
    let (pattern, rest) = split(line);
    let (negated, pattern) = match pattern.strip_prefix('!') {
        Some(exempted) => (true, exempted),
        None => (false, pattern),
    };
    if pattern.len() > limits.most_pattern_bytes() {
        return Err(Reason::PatternTooLong);
    }
    let owners = if negated {
        Vec::new()
    } else {
        let written = if rest.chars().all(char::is_whitespace) {
            heading.defaults.as_str()
        } else {
            rest
        };
        // Counted as found, not as words: one word can name several
        // owners, as `@a/@b` names a group and an email.
        let owners = references::owners(written);
        if owners.len() > limits.most_owners() {
            return Err(Reason::TooManyOwners {
                owners: owners.len(),
            });
        }
        owners
    };
    let normal = normalized(pattern);
    let matcher = match fnmatch::glob(&normal) {
        Some(glob) => {
            let options = Options::new().classes(true).escapes(true);
            let glob = Glob::with(&glob, options).map_err(|_| Reason::PatternTooLong)?;
            Matcher::Globs(vec![glob])
        }
        None => Matcher::Never,
    };
    let rule = Rule {
        line: number,
        pattern: pattern.to_owned(),
        negated,
        owners,
        section: Some(section),
        optional: heading.optional,
        approvals: heading.approvals,
    };
    Ok((normal, Entry { rule, matcher }))
}

/// `line` parted at its first run of spaces that no `\` stands before:
/// the pattern before it, and the rest after it, empty where there is none.
fn split(line: &str) -> (&str, &str) {
    let mut previous = None;
    for (at, character) in line.char_indices() {
        if space(character) && previous != Some('\\') {
            let pattern = line.get(..at).unwrap_or_default();
            let rest = line.get(at..).unwrap_or_default().trim_start_matches(space);
            return (pattern, rest);
        }
        previous = Some(character);
    }
    (line, "")
}

/// The pattern GitLab keeps an entry by and matches a path with, as its
/// `normalize_pattern` writes it: `*` alone is every path, a leading `\#`
/// is `#`, a `\` before spaces is one space, a pattern not starting with
/// `/` is matched at any depth, and one ending in `/` takes everything
/// within.
fn normalized(pattern: &str) -> String {
    if pattern == "*" {
        return "/**/*".to_owned();
    }
    let pattern = pattern
        .strip_prefix("\\#")
        .map_or_else(|| pattern.to_owned(), |rest| format!("#{rest}"));
    let mut spaced = String::with_capacity(pattern.len());
    let mut characters = pattern.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\\' && characters.peek().is_some_and(|next| space(*next)) {
            while characters.next_if(|next| space(*next)).is_some() {}
            spaced.push(' ');
        } else {
            spaced.push(character);
        }
    }
    let mut normal = if spaced.starts_with('/') {
        spaced
    } else {
        format!("/**/{spaced}")
    };
    if normal.ends_with('/') {
        normal.push_str("**/*");
    }
    normal
}

/// What a heading says of the entries under it: their section, whether
/// they are optional, the approvals they ask for, and the owners an entry
/// naming none takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Under<'rules> {
    section: usize,
    optional: bool,
    approvals: u32,
    defaults: &'rules [Owner],
}

impl Under<'_> {
    /// What the entries before any heading are under.
    const DEFAULT: Self = Self {
        section: 0,
        optional: false,
        approvals: 0,
        defaults: &[],
    };
}

/// `rules` and their `sections` written as GitLab reads them: each entry
/// on a line of its own, its pattern as it was written and its owners
/// after it, and a heading before it wherever what it is under changes.
///
/// Each section is opened in the order the file opened it, one no entry
/// is left in among them, so that each is read back as the same section
/// in the same place, and its first heading says what its first entry is
/// under: GitLab reads a later heading of a name another section shares,
/// but for case, as the section opened first. No heading names default
/// owners, so an entry naming none names none when it is read back, but
/// for one whose pattern ends in `\`: a `\` takes the space after it into
/// the pattern, so no owner can follow such an entry on its line, and it
/// takes them from a heading of its own, as it did when it was read.
pub(crate) fn write(rules: &[Rule], sections: &[Section]) -> String {
    let mut written = String::new();
    let mut under = Under::DEFAULT;
    let mut opened: usize = 1;
    for rule in rules {
        let section = rule.section.unwrap_or_default();
        let headed = rule.pattern.ends_with('\\') && !rule.owners.is_empty();
        let wanted = Under {
            section,
            optional: rule.optional,
            approvals: rule.approvals,
            defaults: if headed { &rule.owners } else { &[] },
        };
        while opened <= section {
            under = if opened == section {
                wanted
            } else {
                Under {
                    section: opened,
                    ..Under::DEFAULT
                }
            };
            heading(&mut written, sections, under);
            opened = opened.saturating_add(1);
        }
        if wanted != under {
            heading(&mut written, sections, wanted);
            under = wanted;
        }
        if rule.negated {
            written.push('!');
        }
        written.push_str(&rule.pattern);
        if rule.owners.is_empty() {
            // GitLab strips the spaces and NULs that end a line, and with
            // them the end of a pattern that ends in one: a comment after
            // it keeps it, and names no owner.
            if rule
                .pattern
                .ends_with(|character| space(character) || character == '\0')
            {
                written.push_str(" #");
            }
        } else if !headed {
            for owner in &rule.owners {
                written.push(' ');
                written.push_str(owner.as_str());
            }
        }
        written.push('\n');
    }
    for section in opened..sections.len() {
        heading(
            &mut written,
            sections,
            Under {
                section,
                ..Under::DEFAULT
            },
        );
    }
    written
}

/// The heading of what `under` says, as [`headed`] reads it.
fn heading(written: &mut String, sections: &[Section], under: Under<'_>) {
    if under.optional {
        written.push('^');
    }
    let name = sections
        .get(under.section)
        .map_or(DEFAULT, |section| section.name.as_str());
    written.push('[');
    written.push_str(name);
    written.push(']');
    if under.approvals > 0 {
        written.push('[');
        written.push_str(&under.approvals.to_string());
        written.push(']');
    }
    for owner in under.defaults {
        written.push(' ');
        written.push_str(owner.as_str());
    }
    written.push('\n');
}

/// Keeps `read` in its section, in place of an entry of the same pattern
/// before it, which is then skipped as replaced.
fn keep(
    sections: &mut [Kept],
    entries: &mut Vec<Option<Entry>>,
    skipped: &mut Vec<Skipped>,
    read: (String, Entry),
    number: usize,
) {
    let (pattern, entry) = read;
    // An entry's section is one the reader opened before it, so it is there.
    let kept = entry
        .rule
        .section
        .and_then(|section| sections.get_mut(section));
    let Some(kept) = kept else { return };
    let at = entries.len();
    if let Some(before) = kept.by_pattern.insert(pattern, at) {
        kept.order.retain(|&kept| kept != before);
        if let Some(replaced) = entries.get_mut(before).and_then(Option::take) {
            skipped.push(Skipped::new(
                replaced.rule.line,
                Reason::Replaced { by: number },
            ));
        }
    }
    kept.order.push(at);
    entries.push(Some(entry));
}

/// The parts of a file whose `sections` and `entries` are read: the
/// entries no later one replaced, in the file's order, and the skipped
/// lines in the file's order.
fn gathered(sections: Vec<Kept>, entries: Vec<Option<Entry>>, mut skipped: Vec<Skipped>) -> Parts {
    let mut parts = Parts::default();
    let mut moved = vec![None; entries.len()];
    for (at, entry) in entries.into_iter().enumerate() {
        if let (Some(entry), Some(to)) = (entry, moved.get_mut(at)) {
            *to = Some(parts.rules.len());
            parts.rules.push(entry.rule);
            parts.matchers.push(entry.matcher);
        }
    }
    for kept in sections {
        let order: Vec<usize> = kept
            .order
            .iter()
            .filter_map(|at| moved.get(*at).copied().flatten())
            .collect();
        let rules = order.iter().filter_map(|at| parts.rules.get(*at));
        let optional = !order.is_empty() && rules.clone().all(|rule| rule.optional);
        parts.sections.push(Section {
            name: kept.name,
            optional,
        });
        parts.sectioned.push(order);
    }
    skipped.sort_by_key(Skipped::line);
    parts.skipped = skipped;
    parts
}

#[cfg(test)]
mod tests;
