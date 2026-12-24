//! The words of address `lunarlight_locale` finds in any text, for any
//! language, without stopping the process, and what it says of each.
//!
//! The input is looked through for the words of every language that has
//! them, and its first line is read as a tag whose words the rest is looked
//! through for. The marks are in the order of the text and apart, each
//! where characters start and end. The text of a mark is its word: as it is
//! written where the word is exact, and in any case otherwise. A mark is one
//! of the language's words, addresses as that word does, and is ambiguous
//! where the word is and never where the word cannot be. No ASCII letter,
//! digit or underscore touches a mark. A mark read alone from its own bytes
//! is that word again, and the whole of what was read. A language with one
//! way, or with no list, has no words.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_locale::{AddressWord, Addressing, Tag};

/// Every language and region that has words of its own.
const LISTED: &[&str] = &[
    "cs", "de", "es", "es-AR", "es-PY", "es-UY", "fr", "it", "nl", "pl", "pt", "pt-PT", "ro", "ru",
    "uk",
];

/// Languages without words: with one way, and with no list.
const WITHOUT: &[&str] = &["en", "he", "sv", "ja", "ru-Latn", "und", "x-ours"];

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    for listed in LISTED {
        let tag: Tag = listed.parse().expect("each is a tag");
        assert_eq!(tag.addressing().name(), "words", "{tag}");
        held(&tag, text);
    }
    for without in WITHOUT {
        let tag: Tag = without.parse().expect("each is a tag");
        assert_eq!(tag.addressing().words(), None, "{tag}");
    }
    if let Some((head, rest)) = text.split_once('\n')
        && let Ok(tag) = head.parse::<Tag>()
    {
        held(&tag, rest);
        // What a tag says less of says no more than its language does.
        assert_eq!(tag.addressing(), tag.canonical().addressing(), "{tag}");
    }
});

/// The marks of `text` in the language of `tag` are what the crate says of
/// them.
fn held(tag: &Tag, text: &str) {
    let known = tag.addressing();
    let Some(words) = known.words() else {
        assert!(matches!(known, Addressing::OneWay | Addressing::Unknown));
        return;
    };
    let all: Vec<AddressWord> = words.words().collect();
    let marks = words.marks(text);
    assert_eq!(words.marks(text), marks, "{tag}");
    let mut end = 0;
    for mark in &marks {
        let (range, word) = (mark.range(), mark.word());
        assert!(end <= range.start && range.start < range.end, "{range:?}");
        end = range.end;
        let found = text.get(range.clone()).expect("a mark is of characters");
        assert!(written(found, &word), "{tag}: {found} is not {word:?}");
        assert!(all.contains(&word), "{tag}: {word:?}");
        assert_eq!(mark.address(), word.address());
        assert!(mark.is_ambiguous() || !word.is_ambiguous(), "{word:?}");
        let may = word.is_ambiguous() || word.is_ambiguous_at_start();
        assert!(may || !mark.is_ambiguous(), "{word:?}");

        let before = text
            .get(..range.start)
            .and_then(|before| before.chars().next_back());
        assert!(
            !before.is_some_and(of_ascii_word),
            "{tag}: {before:?}{found}"
        );
        let after = text.get(range.end..).and_then(|after| after.chars().next());
        let open = found.chars().next_back().is_some_and(of_ascii_word);
        assert!(
            !(open && after.is_some_and(of_ascii_word)),
            "{tag}: {found}{after:?}"
        );

        let alone = words.marks(found);
        assert_eq!(alone.len(), 1, "{tag}: {found}");
        for one in &alone {
            assert_eq!(one.range(), 0..found.len(), "{tag}: {found}");
            assert_eq!(one.word(), word, "{tag}: {found}");
        }
    }
    assert!(marks.len() <= text.len());
}

/// Whether `found`, the text of a mark, is `word`: as it is written where
/// the word is exact, and otherwise a character at a time, each the word's
/// or the capital of it.
fn written(found: &str, word: &AddressWord) -> bool {
    if word.is_exact() {
        return found == word.as_str();
    }
    let mut wanted = word.as_str().chars();
    let same = found.chars().all(|character| {
        wanted
            .next()
            .is_some_and(|small| character == small || character.to_lowercase().eq([small]))
    });
    same && wanted.next().is_none()
}

/// Whether a character is of a word in ASCII: a letter, a digit or `_`.
fn of_ascii_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}
