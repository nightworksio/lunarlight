//! `lunarlight_messageformat::placeholder` reads any text in every syntax
//! without stopping the process, and what it reads keeps what the module
//! says of it.
//!
//! The first byte of the input says which syntax the rest is read in. A text
//! that is refused says where, in a span that lies within the text on the
//! boundaries of its characters. A text that is read gives its placeholders
//! in the order of their first byte, each within the text and either after
//! the ones before it or within one that holds it, and each read alone from
//! its own bytes is the same placeholder again: the first of that slice,
//! over the whole of it, with its kind, format and conversion. What is not
//! read alone is what means something only where it stands: an ICU `#`,
//! within a plural; a star of the `printf` family, within its conversion;
//! a placeholder of an MF2 message with declarations, which say what it
//! reads; and an Android placeholder that a quote opens or closes within
//! where it holds white space, which a quote reads as itself and the rest
//! of a resource as one space. The placeholders of a text compared with
//! themselves differ in nothing, and compared with those of another text of
//! the same syntax give each mismatch a place within the text it is about,
//! as many whichever of the two is the source, by the rule of every syntax
//! and by that of its own.
//! Read leniently, the text gives marks in its order, none overlapping
//! another, each within it on the boundaries of its characters.
//! Read as i18next with its first two characters for the delimiters of a
//! value, the rest of the text gives placeholders within it, each in its
//! place.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_messageformat::placeholder::{
    MismatchKind, Placeholder, PlaceholderError, PlaceholderKind, Style, compare, i18next_with,
    lenient,
};

fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let mut characters = text.chars();
    if let (Some(prefix), Some(suffix)) = (characters.next(), characters.next()) {
        let rest = characters.as_str();
        let (prefix, suffix) = (prefix.to_string(), suffix.to_string());
        let found = read(rest, i18next_with(rest, &prefix, &suffix));
        for placeholder in found.unwrap_or_default() {
            let span = placeholder.span;
            assert!(span.start < span.end && span.end <= rest.len(), "{span:?}");
            assert!(rest.is_char_boundary(span.start) && rest.is_char_boundary(span.end));
        }
    }
    let style = Style::ALL[usize::from(*first) % Style::ALL.len()];
    let mut end = 0;
    for mark in lenient(text) {
        let span = mark.span();
        assert!(end <= span.start && span.start < span.end, "{mark:?}");
        assert!(text.get(span.clone()).is_some(), "{mark:?}");
        end = span.end;
    }
    let Some(found) = read(text, style.find(text)) else {
        return;
    };
    held(style, text, &found);

    // The text against the first half of it, where most of a message's
    // placeholders are missing from the other.
    let mut half = text.len() / 2;
    while !text.is_char_boundary(half) {
        half -= 1;
    }
    let other = &text[..half];
    if let Some(given) = read(other, style.find(other)) {
        for mismatches in [compare(&found, &given), style.compare(&found, &given)] {
            for mismatch in mismatches {
                let within = if mismatch.kind == MismatchKind::Missing {
                    text
                } else {
                    other
                };
                let span = &mismatch.span;
                assert!(
                    span.start < span.end && span.end <= within.len(),
                    "{span:?}"
                );
                assert!(!mismatch.kind.name().is_empty());
            }
        }
        assert_eq!(compare(&found, &given).len(), compare(&given, &found).len());
        assert_eq!(
            style.compare(&found, &given).len(),
            style.compare(&given, &found).len()
        );
    }
});

/// The placeholders that were read, after a refusal, if any, was found to
/// be in its place and to say its reason.
fn read(text: &str, read: Result<Vec<Placeholder>, PlaceholderError>) -> Option<Vec<Placeholder>> {
    read.map_err(|error| {
        let span = error.span();
        assert!(span.start <= span.end && span.end <= text.len(), "{span:?}");
        assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
        assert_eq!(error.kind(), error.reason().name());
        assert!(error.to_string().starts_with(&error.reason().to_string()));
    })
    .ok()
}

fn held(style: Style, text: &str, found: &[Placeholder]) {
    let mut start = 0;
    let mut ends: Vec<usize> = Vec::new();
    for placeholder in found {
        let span = placeholder.span.clone();
        assert!(span.start < span.end && span.end <= text.len(), "{span:?}");
        assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
        assert!(
            span.start >= start,
            "{span:?} is before the one ahead of it"
        );
        start = span.start;
        ends.retain(|end| *end > span.start);
        assert!(ends.iter().all(|end| span.end <= *end), "{span:?} overlaps");
        ends.push(span.end);

        let written = &text[span];
        let star = matches!(style, Style::Printf | Style::Apple | Style::PythonPercent)
            && written.starts_with('*');
        let declared = style == Style::Mf2 && text.trim_start().starts_with('.');
        let quoted = style == Style::Android
            && written.contains('"')
            && written.contains([' ', '\t', '\n', '\r']);
        if (style == Style::Icu && written == "#") || star || declared || quoted {
            continue;
        }
        let again = style.find(written).expect("a placeholder reads alone");
        let alone = again.first().expect("a placeholder reads as one");
        assert_eq!(alone.span, 0..written.len(), "{written:?}");
        // A placeholder that takes the next argument takes the first when it
        // is read alone.
        let next = |kind: &PlaceholderKind| matches!(kind, PlaceholderKind::Next(_));
        assert!(
            alone.kind == placeholder.kind || (next(&alone.kind) && next(&placeholder.kind)),
            "{written:?}"
        );
        assert_eq!(alone.format, placeholder.format, "{written:?}");
        assert_eq!(alone.conversion, placeholder.conversion, "{written:?}");
    }
    assert!(compare(found, found).is_empty());
    assert!(style.compare(found, found).is_empty());
}
