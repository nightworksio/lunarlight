//! Laravel's `:name`, read as a placeholder is written in prose.

use super::scan::{Found, Read, after, bounded};
use super::{Placeholder, PlaceholderKind};

/// Whether a placeholder that follows `character` would be part of a word,
/// a time or a `::`, and so is none.
fn joins(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | ':')
}

/// The placeholders of a Laravel message.
pub(super) fn read(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut found = Found::default();
    let mut before = None;
    let mut characters = text.char_indices().peekable();
    while let Some((start, character)) = characters.next() {
        let alone = !before.is_some_and(joins);
        before = Some(character);
        let starts = characters
            .peek()
            .is_some_and(|(_, next)| next.is_alphabetic() || *next == '_');
        if character != ':' || !alone || !starts {
            continue;
        }
        let mut end = after(start, 1);
        while let Some((at, next)) =
            characters.next_if(|(_, next)| next.is_alphanumeric() || *next == '_')
        {
            end = after(at, next.len_utf8());
            before = Some(next);
        }
        let written = text.get(after(start, 1)..end).unwrap_or_default();
        let (name, format) = cased(written);
        found.push(Placeholder {
            span: start..end,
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
