//! Every reader of `lunarlight_locale` takes any text without stopping the
//! process, and what it reads keeps what the crate says of it.
//!
//! The input is read as a tag, a range, an `Accept-Language` header and a
//! language in each other system's spelling. A tag reads again from its own
//! text as the same tag, its canonical form is canonical, its likely subtags
//! added and taken away give each other back, and it is the first of its own
//! fallbacks. A header holds no more ranges than it reads entries, and
//! chooses only among the tags there are. A spelling that reads writes its
//! tag back, and reads that as the same tag; a name read in any spelling is
//! read so by the system told, and what that system writes is told as some
//! system's that reads it as the same tag. A name names a language that is
//! named so again, a tag's names are of that language, and a code of ISO
//! 639-1 is a language of two letters.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_locale::{
    AcceptLanguage, Range, Spelling, Tag, TagError, fallbacks, filter, is_iso_639_1, lookup,
};

/// The tags a header and a list of ranges choose among.
const AVAILABLE: &[&str] = &[
    "en",
    "en-GB",
    "nl",
    "nl-BE",
    "de-CH-1996",
    "zh-Hant-TW",
    "sr-Latn",
    "pt-BR",
    "x-ours",
];

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let available: Vec<Tag> = AVAILABLE
        .iter()
        .map(|tag| tag.parse().expect("each is a tag"))
        .collect();

    let tag = text.parse::<Tag>().map_err(|error| said(&error)).ok();
    if let Some(tag) = &tag {
        assert!(text.len() <= Tag::MOST_BYTES);
        assert!(tag.as_str().eq_ignore_ascii_case(text), "{tag}");
        assert_eq!(tag.as_str().parse::<Tag>().as_ref(), Ok(tag));
        let parts = [tag.language(), tag.extlang(), tag.script(), tag.region()];
        for part in parts.into_iter().flatten().chain(tag.variants()) {
            assert!(tag.as_str().contains(part), "{part}");
        }
        let _ = (tag.extensions(), tag.private_use());

        let canonical = tag.canonical();
        assert_eq!(canonical.canonical(), canonical);
        let _ = tag.validate().map_err(|error| said(&error));
        if let (Ok(most), Ok(least)) = (tag.maximize(), tag.minimize()) {
            assert_eq!(least.maximize().as_ref(), Ok(&most), "{tag}");
            assert_eq!(most.minimize().as_ref(), Ok(&least), "{tag}");
        }

        let _ = tag.direction().name();
        for name in [tag.english_name(), tag.own_name()].into_iter().flatten() {
            let named = Tag::named(name).expect("a name names a language");
            assert!(named.english_name().is_some(), "{named}");
        }

        let behind = fallbacks(std::slice::from_ref(tag));
        assert_eq!(behind.first(), Some(tag));
        assert!(Range::from(tag).matches(tag));
    }

    if let Ok(range) = text.parse::<Range>().map_err(|error| said(&error)) {
        assert_eq!(range.as_str().parse::<Range>().as_ref(), Ok(&range));
        let ranges = [range];
        chosen(&available, lookup(&ranges, &available));
        for found in filter(&ranges, &available) {
            chosen(&available, Some(found));
        }
    }

    if let Some(named) = Tag::named(text) {
        let names = [named.english_name(), named.own_name()];
        assert!(
            names
                .into_iter()
                .flatten()
                .any(|name| Tag::named(name).as_ref() == Some(&named)),
            "{named}"
        );
    }
    if is_iso_639_1(text) {
        assert_eq!(text.len(), 2);
        let code: Tag = text.parse().expect("a code is a tag");
        assert_eq!(code.language().map(str::len), Some(2));
    }

    let accept = AcceptLanguage::read(text);
    assert!(accept.ranges().len() + accept.refused().len() <= AcceptLanguage::MOST_ENTRIES);
    chosen(&available, accept.lookup(&available));
    chosen(&available, lookup(accept.ranges(), &available));
    assert_eq!(AcceptLanguage::read(text), accept);

    let every = [
        Spelling::Posix,
        Spelling::Android,
        Spelling::Underscored,
        Spelling::Bcp47,
    ];
    for spelling in every {
        let Ok(read) = spelling.read(text).map_err(|error| said(&error)) else {
            continue;
        };
        let written = spelling.write(&read).expect("what was read is written");
        assert_eq!(spelling.read(&written).as_ref(), Ok(&read), "{written}");
    }
    if let Ok((read, spelling)) = Spelling::read_any(text).map_err(|error| said(&error)) {
        assert_eq!(spelling.read(text).as_ref(), Ok(&read), "{text}");
        let written = spelling.write(&read).expect("what was read is written");
        let again = Spelling::read_any(&written).map(|(again, _)| again);
        assert_eq!(again.as_ref(), Ok(&read), "{written}");
    }
});

/// An error has a kind and a message, whatever it quotes.
fn said(error: &TagError) {
    assert!(!error.kind().is_empty());
    let _ = error.to_string();
}

/// What was chosen is one of the tags there are.
fn chosen(available: &[Tag], found: Option<&Tag>) {
    if let Some(found) = found {
        assert!(available.contains(found), "{found}");
    }
}
