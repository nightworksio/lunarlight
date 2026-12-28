//! `lunarlight_messageformat::Pseudo` never stops the process in a syntax
//! it writes, and what it writes is a message of the one it read.
//!
//! The first byte of the input says which syntax the rest is read as and
//! which options it is written with: a preset, or a share and brackets of
//! its own. A text `Message::parse` refuses is refused with the same errors.
//! A message that is read is written within the longest a message is, or
//! refused as too long. What is written reads back in the same syntax,
//! takes the same arguments for the same kinds, compares with its source
//! both ways without a finding, and is written once more without a message
//! that cannot be read. With options that change nothing, what is written
//! is written again as itself. The tags of a text are among what is
//! compared, so none is lost, made or changed.
//!
//! The same text is a plain message of Laravel whatever it holds. Written
//! with the same options, and with brackets that begin and end with a
//! letter, it has the segments, the conditions and the placeholders of its
//! source, in their order. With options that change nothing it is its
//! source.
//!
//! The same text is written around the first three ranges of it that the
//! bytes it begins with say. Ranges in their place are all in what is
//! written, in their order, and any other is refused.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_messageformat::laravel::{Choice, Condition};
use lunarlight_messageformat::placeholder::{self, PlaceholderKind};
use lunarlight_messageformat::{Message, Pseudo, PseudoError, PseudoPreset, Syntax};

fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let syntax = if first & 1 == 0 {
        Syntax::One
    } else {
        Syntax::Two
    };
    let options = match (first >> 1) & 3 {
        0 => Pseudo::preset(PseudoPreset::Accented),
        1 => Pseudo::preset(PseudoPreset::Bracketed),
        2 => Pseudo::preset(PseudoPreset::Expanded),
        // The five bits that are left, by six: a share from 0 to 186.
        _ => Pseudo::new(true, u16::from(first >> 3) * 6, "⟦", " ⟧").expect("within the bounds"),
    };
    let same = Pseudo::new(false, 0, "", "").expect("within the bounds");
    plain(text, &options, &same);
    let lettered = Pseudo::new(true, options.share(), "a⟦", "⟧b").expect("within the bounds");
    plain(text, &lettered, &same);
    around(text, &options, &same);

    let source = match Message::parse(text, syntax) {
        Ok(source) => source,
        Err(errors) => {
            for options in [&options, &same] {
                assert_eq!(
                    options.write(text, syntax),
                    Err(PseudoError::Unreadable(errors.clone())),
                    "what is not read is not written"
                );
            }
            return;
        }
    };

    // Its escapes alone may make a message longer than one that is read.
    match same.write(text, syntax) {
        Ok(kept) => {
            assert_eq!(same.write(&kept, syntax).as_ref(), Ok(&kept));
            told(&source, &kept, syntax);
        }
        Err(refused) => assert_eq!(refused, PseudoError::PseudoTooLong),
    }

    let written = match options.write(text, syntax) {
        Ok(written) => written,
        Err(refused) => {
            assert_eq!(refused, PseudoError::PseudoTooLong);
            return;
        }
    };
    assert!(written.len() <= Message::MOST_BYTES);
    told(&source, &written, syntax);
    match options.write(&written, syntax) {
        Ok(twice) => told(&source, &twice, syntax),
        Err(refused) => assert_eq!(refused, PseudoError::PseudoTooLong),
    }
});

/// `text` as a plain message of Laravel, written with `options` once and
/// again, and with `same`, which change nothing.
fn plain(text: &str, options: &Pseudo, same: &Pseudo) {
    if text.len() > Message::MOST_BYTES {
        for options in [options, same] {
            assert_eq!(options.laravel(text), Err(PseudoError::PseudoTooLong));
        }
        return;
    }
    assert_eq!(same.laravel(text).as_deref(), Ok(text));
    let written = match options.laravel(text) {
        Ok(written) => written,
        Err(refused) => {
            assert_eq!(refused, PseudoError::PseudoTooLong);
            return;
        }
    };
    assert!(written.len() <= Message::MOST_BYTES);
    segmented(text, &written);
    match options.laravel(&written) {
        Ok(twice) => segmented(text, &twice),
        Err(refused) => assert_eq!(refused, PseudoError::PseudoTooLong),
    }
}

/// `text` written with `options`, and with `same`, which change nothing,
/// around ranges its own first bytes say.
fn around(text: &str, options: &Pseudo, same: &Pseudo) {
    let mut places = text.bytes().map(usize::from);
    let mut keep = Vec::new();
    while let (true, Some(start), Some(end)) = (keep.len() < 3, places.next(), places.next()) {
        keep.push(start..end);
    }
    let mut at = 0;
    let placed = keep.iter().all(|range| {
        let after = range.start >= at;
        at = range.end;
        after && text.get(range.clone()).is_some()
    });
    let refused = if text.len() > Message::MOST_BYTES {
        Some(PseudoError::PseudoTooLong)
    } else if placed {
        None
    } else {
        Some(PseudoError::KeepOutOfPlace)
    };
    if let Some(refused) = refused {
        for options in [options, same] {
            assert_eq!(options.keeping(text, &keep), Err(refused.clone()));
        }
        return;
    }
    assert_eq!(same.keeping(text, &keep).as_deref(), Ok(text));
    let written = match options.keeping(text, &keep) {
        Ok(written) => written,
        Err(refused) => {
            assert_eq!(refused, PseudoError::PseudoTooLong);
            return;
        }
    };
    assert!(written.len() <= Message::MOST_BYTES);
    let mut rest = written.as_str();
    for range in keep {
        let kept = text.get(range).expect("it is in its place");
        let (_, after) = rest.split_once(kept).expect("what is kept is written");
        rest = after;
    }
}

/// `written` has the segments and conditions of `source`, and its
/// placeholders.
fn segmented(source: &str, written: &str) {
    let conditions = |text: &str| -> Vec<Condition> {
        let read = Choice::parse(text);
        let segments = read.segments().iter();
        segments.map(|segment| segment.condition).collect()
    };
    assert_eq!(conditions(written), conditions(source));
    let names = |text: &str| -> Option<Vec<(PlaceholderKind, String)>> {
        let found = placeholder::laravel(text).ok()?.into_iter();
        Some(found.map(|one| (one.kind, one.format)).collect())
    };
    // Past the most placeholders that are read there is nothing to hold.
    let (Some(needed), Some(held)) = (names(source), names(written)) else {
        return;
    };
    assert_eq!(held, needed, "no placeholder is lost, made or changed");
}

/// `written` is a message that takes what `source` takes.
fn told(source: &Message, written: &str, syntax: Syntax) {
    let read = Message::parse(written, syntax).expect("what is written is read");
    let needs = |message: &Message| -> Vec<_> {
        let needed = message.arguments().into_iter();
        needed
            .map(|argument| (argument.name, argument.kinds))
            .collect()
    };
    assert_eq!(needs(&read), needs(source));
    assert_eq!(read.compare(source), [], "it translates its source");
    assert_eq!(source.compare(&read), [], "its source translates it");
}
