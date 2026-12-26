//! Laravel's `:name`, read as a placeholder is written in prose.

use std::collections::BTreeSet;

use super::scan::{Found, Read, after, bounded};
use super::{Mismatch, Placeholder, PlaceholderKind};
use crate::Span;

/// Whether a placeholder that follows `character` would be part of a word,
/// a time or a `::`, and so is none.
fn joins(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | ':')
}

/// Where the placeholders of a Laravel message are, in their order: each
/// from its colon to the end of its name.
pub(crate) fn names(text: &str) -> impl Iterator<Item = Span> {
    let mut before = None;
    let mut characters = text.char_indices().peekable();
    std::iter::from_fn(move || {
        loop {
            let (start, character) = characters.next()?;
            let alone = !before.is_some_and(joins);
            before = Some(character);
            let starts = characters
                .peek()
                .is_some_and(|(_, next)| next.is_alphabetic() || *next == '_');
            if character == ':' && alone && starts {
                let mut end = after(start, 1);
                while let Some((at, next)) =
                    characters.next_if(|(_, next)| next.is_alphanumeric() || *next == '_')
                {
                    end = after(at, next.len_utf8());
                    before = Some(next);
                }
                return Some(start..end);
            }
        }
    })
}

/// The placeholders of a Laravel message.
pub(super) fn read(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut found = Found::default();
    for span in names(text) {
        let written = text.get(after(span.start, 1)..span.end).unwrap_or_default();
        let (name, format) = cased(written);
        found.push(Placeholder {
            span,
            kind: PlaceholderKind::Named(name),
            format: format.to_owned(),
            conversion: None,
        })?;
    }
    Ok(found.placeholders)
}

/// The key a name is written for, and how its value is written: in
/// capitals where every letter of the name is one, with a capital first
/// where only its first character is one, and as it is otherwise.
fn cased(written: &str) -> (String, &'static str) {
    let mut letters = written
        .chars()
        .filter(|character| character.is_alphabetic())
        .peekable();
    if letters.peek().is_some() && letters.all(char::is_uppercase) {
        return (written.to_lowercase(), "upper");
    }
    let mut characters = written.chars();
    match characters.next() {
        Some(first) if first.is_uppercase() => {
            let mut name: String = first.to_lowercase().collect();
            name.push_str(characters.as_str());
            (name, "first")
        }
        _ => (written.to_owned(), ""),
    }
}

/// The start of `name` that a key is written in: ASCII letters, digits and
/// `_`. Letters of another script after it are text that was written
/// against the key, as the `м` of `:nм`.
fn stem(name: &str) -> &str {
    let end = name.find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'));
    end.and_then(|end| name.get(..end)).unwrap_or(name)
}

/// The key that `placeholder`'s name begins with, where text of another
/// script follows it. The capitals of `:SECONDSс` are those of the key alone,
/// which the reader took for a capital first, since the text is not in
/// capitals: a key with no small letter after its first is in capitals.
fn followed(placeholder: &Placeholder) -> Option<String> {
    let PlaceholderKind::Named(name) = &placeholder.kind else {
        return None;
    };
    let stem = stem(name);
    if stem.is_empty() || stem.len() == name.len() {
        return None;
    }
    let rest = stem.get(1..).unwrap_or_default();
    let capitals = !rest.bytes().any(|byte| byte.is_ascii_lowercase());
    if placeholder.format == "first" && capitals {
        return Some(stem.to_ascii_lowercase());
    }
    Some(stem.to_owned())
}

/// `placeholder`, named by the key it is replaced by, given the `keys` that
/// text of another script follows somewhere in the two messages: its own
/// such key, or the longest of them that its name begins with, as Laravel
/// replaces the longest key first.
fn keyed(placeholder: &Placeholder, keys: &BTreeSet<String>) -> Placeholder {
    let PlaceholderKind::Named(name) = &placeholder.kind else {
        return placeholder.clone();
    };
    let key = followed(placeholder).or_else(|| {
        let begun = keys.iter().filter(|key| name.starts_with(key.as_str()));
        begun.max_by_key(|key| key.len()).cloned()
    });
    Placeholder {
        kind: PlaceholderKind::Named(key.unwrap_or_else(|| name.clone())),
        ..placeholder.clone()
    }
}

/// What is wrong with `translation`'s placeholders, each named by its key.
pub(super) fn compare(source: &[Placeholder], translation: &[Placeholder]) -> Vec<Mismatch> {
    let keys: BTreeSet<String> = source
        .iter()
        .chain(translation)
        .filter_map(followed)
        .collect();
    let keyed = |placeholders: &[Placeholder]| -> Vec<Placeholder> {
        let keyed = placeholders
            .iter()
            .map(|placeholder| keyed(placeholder, &keys));
        keyed.collect()
    };
    super::compare(&keyed(source), &keyed(translation))
}
