//! `lunarlight_unicode::grapheme` reads any text without stopping the
//! process, and answers each as it promises.
//!
//! The ends of a text's clusters rise, each past the one before, each on a
//! boundary of a character, and the last is the text's length; an empty
//! text has none. There are as many as `count` says, and the clusters
//! between them are no text empty and together the whole text. No cluster
//! ends between a carriage return and the line feed after it. `end_of`
//! answers 0 for no cluster, each end for its number, and nothing for one
//! more than there are.
//!
//! The first byte cuts the text in two where it is a boundary of both a
//! character and a cluster: the clusters of each part are then the
//! clusters of the whole, so what a cluster is depends on nothing before
//! it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_unicode::grapheme::{clusters, count, end_of, ends};

/// The ends of `text`, held to what every text's are.
fn checked(text: &str) -> Vec<usize> {
    let read: Vec<usize> = ends(text).collect();
    assert_eq!(read.len(), count(text), "{text:?}");
    assert_eq!(
        read.last().copied(),
        (!text.is_empty()).then_some(text.len())
    );
    let mut before = 0;
    for (number, end) in read.iter().enumerate() {
        assert!(*end > before, "{text:?}: {end} after {before}");
        assert!(text.is_char_boundary(*end), "{text:?}: {end}");
        let bytes = text.as_bytes();
        assert!(
            !(bytes.get(end.wrapping_sub(1)) == Some(&b'\r') && bytes.get(*end) == Some(&b'\n')),
            "{text:?}: {end} is between a CR and its LF"
        );
        assert_eq!(end_of(text, number), Some(before), "{text:?}");
        before = *end;
    }
    assert_eq!(end_of(text, read.len()), Some(before), "{text:?}");
    assert_eq!(end_of(text, read.len() + 1), None, "{text:?}");
    let parts: Vec<&str> = clusters(text).collect();
    assert_eq!(parts.len(), read.len(), "{text:?}");
    assert!(parts.iter().all(|part| !part.is_empty()), "{text:?}");
    assert_eq!(parts.concat(), text);
    read
}

fuzz_target!(|data: &[u8]| {
    let Some((cut, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let whole = checked(text);
    let cut = usize::from(*cut);
    if whole.contains(&cut) {
        let (first, second) = text.split_at(cut);
        let mut parts = checked(first);
        parts.extend(checked(second).into_iter().map(|end| end + cut));
        assert_eq!(parts, whole, "{text:?} cut at {cut}");
    }
});
