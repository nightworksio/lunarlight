//! The owners a GitLab entry's text names, found as GitLab's
//! `ReferenceExtractor` finds them: anywhere in the text, so a word that
//! names no owner is passed over, and a comment after `#` is read too.

use crate::Owner;

/// The most characters of an email address's local part GitLab reads.
const MOST_LOCAL: usize = 100;
/// The most characters of an email address's domain GitLab reads.
const MOST_DOMAIN: usize = 255;
/// The most characters of one part of a group's or a person's path.
const MOST_PART: usize = 256;
/// The most parents a group's path names before its last part.
const MOST_PARENTS: usize = 20;
/// The roles GitLab reads after `@@`.
const ROLES: [&str; 3] = ["developer", "maintainer", "owner"];

/// The owners `text` names, as GitLab lists them: each `@name` and
/// `@group/subgroup`, then each `@@role`, then each email address, each
/// once.
pub(super) fn owners(text: &str) -> Vec<Owner> {
    let characters: Vec<char> = text.chars().collect();
    let mut owners = Vec::new();
    let mut add = |owner: Owner| {
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    };
    for name in names(&characters) {
        let written = format!("@{name}");
        add(if name.contains('/') {
            Owner::Group(written)
        } else {
            Owner::Name(written)
        });
    }
    for role in roles(&characters) {
        add(Owner::Role(format!("@@{role}")));
    }
    for email in emails(&characters) {
        add(Owner::Email(email));
    }
    owners
}

/// Whether Ruby's `\w` takes `character`.
const fn word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Whether Ruby's `\s` takes `character`.
const fn space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// Whether an `@` at `at` may begin a reference: no word character and no
/// `@` stands right before it.
fn opens(characters: &[char], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|before| characters.get(before))
        .is_none_or(|&before| !word(before) && before != '@')
}

/// Each `@name` of `characters`, without its `@`, as GitLab's `NAME_REGEXP`
/// finds it: an `@` no word character or `@` stands before, and the longest
/// path of a group or person after it.
fn names(characters: &[char]) -> Vec<String> {
    let mut names = Vec::new();
    let mut at = 0;
    while let Some(&character) = characters.get(at) {
        if character == '@' && opens(characters, at) {
            let from = at.saturating_add(1);
            if let Some(length) = path(characters.get(from..).unwrap_or_default()) {
                let end = from.saturating_add(length);
                names.push(
                    characters
                        .get(from..end)
                        .unwrap_or_default()
                        .iter()
                        .collect(),
                );
                at = end;
                continue;
            }
        }
        at = at.saturating_add(1);
    }
    names
}

/// How many characters the longest path at the start of `characters` is,
/// as GitLab's `FULL_NAMESPACE_FORMAT_REGEX` reads one: up to twenty parts
/// each followed by `/`, then a last part; `None` where none is.
fn path(characters: &[char]) -> Option<usize> {
    // The parts that run from here, each with where it starts.
    let mut parts = Vec::new();
    let mut at = 0;
    loop {
        let run = characters
            .get(at..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&character| part_character(character))
            .count();
        parts.push((at, run));
        let after = at.saturating_add(run);
        if parts.len() > MOST_PARENTS || characters.get(after) != Some(&'/') {
            break;
        }
        at = after.saturating_add(1);
    }
    // The parts before the last that stand whole, as each must, being
    // followed by its `/`.
    let whole = parts
        .iter()
        .take(MOST_PARENTS)
        .take_while(|&&(from, run)| parts.len() > 1 && part(characters, from, run) == Some(run))
        .count();
    (0..=whole.min(parts.len().saturating_sub(1)))
        .rev()
        .find_map(|parents| {
            let &(from, run) = parts.get(parents)?;
            part(characters, from, run).map(|length| from.saturating_add(length))
        })
}

/// Whether a part of a path may hold `character`.
const fn part_character(character: char) -> bool {
    word(character) || matches!(character, '.' | '-')
}

/// How long the longest part at `from` is, within the `run` of characters
/// a part may hold, as GitLab's `NAMESPACE_FORMAT_REGEX` reads one: two to
/// 256 characters that start with a letter, a digit, `_` or `.` and end
/// with a letter, a digit, `_` or `-`, or one letter, digit or `_`; and
/// never ending in `.git` or `.atom`. `None` where none is.
fn part(characters: &[char], from: usize, run: usize) -> Option<usize> {
    let run = characters.get(from..from.saturating_add(run))?;
    let first = *run.first()?;
    let suffixed = |length: usize| {
        let written = run.get(..length).unwrap_or_default();
        written.ends_with(&['.', 'g', 'i', 't']) || written.ends_with(&['.', 'a', 't', 'o', 'm'])
    };
    let long = (2..=run.len().min(MOST_PART)).rev().find(|&length| {
        (word(first) || first == '.')
            && run
                .get(length.saturating_sub(1))
                .is_some_and(|&last| word(last) || last == '-')
            && !suffixed(length)
    });
    long.or_else(|| word(first).then_some(1))
}

/// Each `@@role` of `characters`, without its `@@`, as GitLab's
/// `ROLE_REGEXP` finds it: `developer`, `maintainer` or `owner` in any
/// case, an `s` after it or not, and then a space or the end.
fn roles(characters: &[char]) -> Vec<String> {
    let mut roles = Vec::new();
    let mut at = 0;
    while let Some(&character) = characters.get(at) {
        let doubled = characters.get(at.saturating_add(1)) == Some(&'@');
        if character == '@' && doubled && opens(characters, at) {
            let from = at.saturating_add(2);
            if let Some(length) = role(characters.get(from..).unwrap_or_default()) {
                let end = from.saturating_add(length);
                roles.push(
                    characters
                        .get(from..end)
                        .unwrap_or_default()
                        .iter()
                        .collect(),
                );
                // The space after a role is part of its match.
                at = end.saturating_add(1);
                continue;
            }
        }
        at = at.saturating_add(1);
    }
    roles
}

/// How long the role at the start of `characters` is, its `s` included.
fn role(characters: &[char]) -> Option<usize> {
    let ends = |length: usize| characters.get(length).is_none_or(|&after| space(after));
    ROLES.iter().find_map(|name| {
        let length = name.chars().count();
        let written: String = characters.get(..length)?.iter().collect();
        if !written.eq_ignore_ascii_case(name) {
            return None;
        }
        let plural = length.saturating_add(1);
        if matches!(characters.get(length), Some('s' | 'S')) && ends(plural) {
            Some(plural)
        } else {
            ends(length).then_some(length)
        }
    })
}

/// Each email address of `characters`, as GitLab's `EMAIL_REGEXP` finds
/// one: one to 100 characters that are no `@` or space, an `@`, and one to
/// 255 more, the last of them a word character, the leftmost first.
fn emails(characters: &[char]) -> Vec<String> {
    let mut emails = Vec::new();
    let mut from = 0;
    while from < characters.len() {
        match email(characters, from) {
            Some((start, end)) => {
                emails.push(
                    characters
                        .get(start..end)
                        .unwrap_or_default()
                        .iter()
                        .collect(),
                );
                from = end;
            }
            None => break,
        }
    }
    emails
}

/// Where the leftmost email address at or after `from` starts and ends.
fn email(characters: &[char], from: usize) -> Option<(usize, usize)> {
    let free = |character: &char| *character != '@' && !space(*character);
    (from..characters.len()).find_map(|start| {
        let local = characters
            .get(start..)?
            .iter()
            .take(MOST_LOCAL.saturating_add(1))
            .take_while(|c| free(c))
            .count();
        let at = start.saturating_add(local);
        if local == 0 || local > MOST_LOCAL || characters.get(at) != Some(&'@') {
            return None;
        }
        let domain_from = at.saturating_add(1);
        let run = characters
            .get(domain_from..)?
            .iter()
            .take(MOST_DOMAIN)
            .take_while(|c| free(c))
            .count();
        let length = (1..=run).rev().find(|&length| {
            characters
                .get(domain_from.saturating_add(length).saturating_sub(1))
                .is_some_and(|&last| word(last))
        })?;
        Some((start, domain_from.saturating_add(length)))
    })
}

#[cfg(test)]
mod tests;
