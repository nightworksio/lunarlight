//! `lunarlight_markdown::chat::Profile::chunk` never stops the process,
//! and every part it cuts fits: the first within the room of the first,
//! each later one within the room of the rest, as the profile's measure
//! counts them. There is always a part, and a text is refused only for a
//! piece that cannot be cut, or for what `convert` refuses.

#![no_main]

#[path = "markdown_profile.rs"]
mod profiles;

use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::Kind;
use lunarlight_markdown::chat::Measure;

fuzz_target!(|data: &[u8]| {
    let [choice, measure, first, rest, text @ ..] = data else {
        return;
    };
    let Ok(text) = std::str::from_utf8(text) else {
        return;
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
        .first(first);
    match profile.chunk(text) {
        Ok(parts) => {
            assert!(!parts.is_empty());
            for (index, part) in parts.iter().enumerate() {
                let room = if index == 0 { first } else { rest };
                assert!(part.size(measure) <= room, "part {index}: {part:?}");
                assert_eq!(part.html().is_some(), profile.writes_html());
            }
        }
        Err(error) => {
            assert!(
                matches!(
                    error.reason(),
                    Kind::TooNarrow { .. }
                        | Kind::TooLarge { .. }
                        | Kind::TooDeep { .. }
                        | Kind::OpenBlock
                        | Kind::LooseUnderline
                ),
                "{error:?}"
            );
            assert!(error.at() <= text.len(), "{error:?}");
        }
    }
});
