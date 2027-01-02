//! `lunarlight_markdown::chat::Profile::convert` and `literal` never stop
//! the process, whatever the Markdown and whichever the markup. A message
//! has HTML exactly where its profile writes it, Markdown is refused only
//! for its size, its depth or one of the two shapes `parse` refuses, and a
//! text written to be shown as it is holds nothing a target reads as
//! markup. Written whatever it holds, the Markdown is what `convert`
//! writes, or, exactly where `convert` refuses it, the text as `literal`
//! writes it, with the refusal beside it.

#![no_main]

#[path = "markdown_profile.rs"]
mod profiles;

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::Kind;
use lunarlight_markdown::chat::Escape;

fuzz_target!(|data: &[u8]| {
    let Some((choice, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let profile = profiles::profile(*choice);
    let written = profile.convert_or_literal(text);
    match profile.convert(text) {
        Ok(message) => {
            assert_eq!(message.html().is_some(), profile.writes_html());
            assert_eq!(written.refused(), None);
            assert_eq!(written.written(), &message);
        }
        Err(error) => {
            assert_eq!(written.refused(), Some(&error));
            assert_eq!(written.written(), &profile.literal(text));
            assert!(
                matches!(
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

    let shown = profile.literal(text);
    assert_eq!(shown.html().is_some(), profile.writes_html());
    let body = shown.body();
    match profile.escape() {
        Escape::Backslash => {
            // Every mark is behind a backslash, but for the `@` that is
            // broken from what follows instead.
            let mut characters = body.chars();
            while let Some(character) = characters.next() {
                if character == '\\' {
                    characters.next();
                } else {
                    assert!(
                        !character.is_ascii_punctuation() || character == '@',
                        "{character:?} in {body:?}"
                    );
                }
            }
        }
        Escape::Entities => assert!(!body.contains(['<', '>']), "{body:?}"),
        Escape::Neutral => {}
    }
    if let Some(markup) = shown.html() {
        assert!(!markup.contains(['<', '>']), "{markup:?}");
    }
});
