//! `lunarlight_messageformat::Pseudo::write` never stops the process in
//! either syntax, and what it writes is a message of the one it read.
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

#![no_main]

use libfuzzer_sys::fuzz_target;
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
