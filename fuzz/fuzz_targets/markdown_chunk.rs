//! `lunarlight_markdown::chat::Profile::chunk` never stops the process,
//! and every part it cuts fits: the first within the room of the first,
//! each later one within the room of the rest, as the profile's measure
//! counts them. There is always a part, and a text is refused only for a
//! piece that cannot be cut, or for what `convert` refuses. Where the
//! profile cuts as a last resort, no piece is refused, and a part that
//! does not fit shows one character alone. Cut whatever it holds, a text
//! is never refused, has a part, and is written as itself exactly where
//! `convert` refuses it, each part fitting but a character of its own.

#![no_main]

#[path = "markdown_profile.rs"]
mod profiles;

use libfuzzer_sys::fuzz_target;
use lunarlight_lines::Measure;
use lunarlight_markdown::Kind;
use lunarlight_markdown::chat::{Escape, LastResort, Message};

fuzz_target!(|data: &[u8]| {
    let [choice, measure, first, rest, text @ ..] = data else {
        return;
    };
    let Ok(text) = std::str::from_utf8(text) else {
        return;
    };
    let last = if measure & 4 == 0 {
        LastResort::Refuse
    } else {
        LastResort::Cut
    };
    let measure = [
        Measure::Chars,
        Measure::Bytes,
        Measure::Utf16,
        Measure::Graphemes,
    ][usize::from(measure % 4)];
    // From a part of one to one of a few hundred: narrow enough that most
    // texts are cut, and that some cannot be.
    let (first, rest) = (usize::from(*first) + 1, usize::from(*rest) + 1);
    let profile = profiles::profile(*choice)
        .length(measure, rest)
        .first(first)
        .last_resort(last);
    match profile.chunk(text) {
        Ok(parts) => {
            assert!(!parts.is_empty());
            for (index, part) in parts.iter().enumerate() {
                let room = if index == 0 { first } else { rest };
                let alone = last == LastResort::Cut && one(part, profile.escape());
                assert!(
                    part.size(measure) <= room || alone,
                    "part {index}: {part:?}"
                );
                assert_eq!(part.html().is_some(), profile.writes_html());
            }
        }
        Err(error) => {
            let narrow =
                last == LastResort::Refuse && matches!(error.reason(), Kind::TooNarrow { .. });
            assert!(
                narrow
                    || matches!(
                        error.reason(),
                        Kind::TooLarge { .. }
                            | Kind::TooDeep { .. }
                            | Kind::TooManyLines { .. }
                            | Kind::TooManyMarks
                            | Kind::OpenBlock
                            | Kind::LooseUnderline
                            | Kind::UnclearTitle
                    ),
                "{error:?}"
            );
            assert!(error.at() <= text.len(), "{error:?}");
        }
    }

    let lenient = profile.chunk_or_literal(text);
    assert_ne!(lenient.written().len(), 0);
    assert_eq!(lenient.refused().is_some(), profile.convert(text).is_err());
    for (index, part) in lenient.written().iter().enumerate() {
        let room = if index == 0 { first } else { rest };
        let alone = one(part, profile.escape());
        assert!(
            part.size(measure) <= room || alone,
            "part {index}: {part:?}"
        );
        assert_eq!(part.html().is_some(), profile.writes_html());
    }
});

/// Whether `part` shows one character at most: its body and its HTML, each
/// read with what the writer adds around a character taken off, the
/// paragraph's tags, the break after a sigil, a backslash before a mark,
/// and an entity for what it stands for.
fn one(part: &Message, escape: Escape) -> bool {
    let shows = |text: &str| {
        let text = text
            .replace("<p>", "")
            .replace("</p>", "")
            .replace('\u{200B}', "")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&");
        let mut count = 0_usize;
        let mut characters = text.chars();
        while let Some(character) = characters.next() {
            if character == '\\' && escape == Escape::Backslash {
                characters.next();
            }
            count += 1;
        }
        count
    };
    shows(part.body()) <= 1 && part.html().is_none_or(|html| shows(html) <= 1)
}
