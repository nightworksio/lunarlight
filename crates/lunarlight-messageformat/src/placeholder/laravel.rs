//! Laravel's `:name`, read as a placeholder is written in prose.

use std::collections::{BTreeMap, BTreeSet};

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

/// The keys an application passes, as Laravel looks for them in a message:
/// each written with a capital first, in capitals and as it is. The array
/// Laravel's `makeReplacements` hands to `strtr` holds the same, and of two
/// keys with a form alike the later has it there too.
struct Passed<'k> {
    /// Each key by a form it is replaced in, with the format the form says.
    forms: BTreeMap<String, (&'k str, &'static str)>,
    /// How long the forms are, in bytes, so that the longest a text begins
    /// with is looked up and not searched for among them all.
    lengths: BTreeSet<usize>,
}

impl<'k> Passed<'k> {
    fn of(keys: &[&'k str]) -> Self {
        let mut forms = BTreeMap::new();
        // Laravel replaces each lone colon for an empty key, which is no
        // placeholder of a message.
        for &key in keys.iter().filter(|key| !key.is_empty()) {
            forms.insert(capital_first(key), (key, "first"));
            forms.insert(key.to_uppercase(), (key, "upper"));
            forms.insert(key.to_owned(), (key, ""));
        }
        let lengths = forms.keys().map(String::len).collect();
        Self { forms, lengths }
    }

    /// The key whose form is the longest that `text` begins with, as
    /// `strtr` takes the longest, with the format and the length of the form.
    fn longest(&self, text: &str) -> Option<(&'k str, &'static str, usize)> {
        self.lengths.iter().rev().find_map(|&length| {
            let (key, format) = self.forms.get(text.get(..length)?)?;
            Some((*key, *format, length))
        })
    }
}

/// `name` with its first letter a capital.
fn capital_first(name: &str) -> String {
    let mut characters = name.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    let mut written: String = first.collect();
    written.push_str(characters.as_str());
    written
}

/// The placeholders of a Laravel message whose application passes `keys`: a
/// key of theirs after any colon, and a name written in prose after any
/// other.
pub(super) fn read(text: &str, keys: &[&str]) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let passed = Passed::of(keys);
    let mut prose = names(text).peekable();
    let mut found = Found::default();
    let mut end = 0;
    for (start, _) in text.match_indices(':') {
        let named = prose.next_if(|span| span.start == start);
        // A key may hold a colon itself.
        if start < end {
            continue;
        }
        let from = after(start, 1);
        let known = passed.longest(text.get(from..).unwrap_or_default());
        let (span, name, format) = if let Some((key, format, length)) = known {
            (start..after(from, length), key.to_owned(), format)
        } else if let Some(span) = named {
            let (name, format) = cased(text.get(from..span.end).unwrap_or_default());
            (span, name, format)
        } else {
            continue;
        };
        end = span.end;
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

/// `placeholder`, named `key`.
fn renamed(placeholder: &Placeholder, key: &str) -> Placeholder {
    Placeholder {
        kind: PlaceholderKind::Named(key.to_owned()),
        ..placeholder.clone()
    }
}

/// `placeholder`, which begins with no key that is passed, named by the key it
/// is replaced by, given the `keys` that text of another script follows
/// somewhere in the two messages: its own such key, or the longest of them
/// that its name begins with, as Laravel replaces the longest key first.
fn keyed(placeholder: &Placeholder, keys: &BTreeSet<String>) -> Placeholder {
    let PlaceholderKind::Named(name) = &placeholder.kind else {
        return placeholder.clone();
    };
    let key = followed(placeholder).or_else(|| {
        let begun = keys.iter().filter(|key| name.starts_with(key.as_str()));
        begun.max_by_key(|key| key.len()).cloned()
    });
    key.map_or_else(|| placeholder.clone(), |key| renamed(placeholder, &key))
}

/// The key of `passed` that `placeholder` begins with, as its message writes
/// it.
fn known<'k>(placeholder: &Placeholder, passed: &Passed<'k>) -> Option<&'k str> {
    let PlaceholderKind::Named(name) = &placeholder.kind else {
        return None;
    };
    let written = match placeholder.format.as_str() {
        "upper" => name.to_uppercase(),
        "first" => capital_first(name),
        _ => name.clone(),
    };
    let (key, _, _) = passed.longest(&written)?;
    Some(key)
}

/// What is wrong with `translation`'s placeholders, each named by its key: the
/// one of `keys` it begins with, and the one the messages say where it begins
/// with none.
pub(super) fn compare(
    source: &[Placeholder],
    translation: &[Placeholder],
    keys: &[&str],
) -> Vec<Mismatch> {
    let passed = Passed::of(keys);
    let said: BTreeSet<String> = source
        .iter()
        .chain(translation)
        .filter(|placeholder| known(placeholder, &passed).is_none())
        .filter_map(followed)
        .collect();
    let named = |placeholders: &[Placeholder]| -> Vec<Placeholder> {
        let named = placeholders.iter().map(|placeholder| {
            known(placeholder, &passed).map_or_else(
                || keyed(placeholder, &said),
                |key| renamed(placeholder, key),
            )
        });
        named.collect()
    };
    super::compare(&named(source), &named(translation))
}
