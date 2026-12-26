//! How often a whole message is written, to be measured, while a post is
//! cut.

use super::*;

/// How many whole messages are written to cut a post of `words` words for
/// `target`.
fn whole_messages(target: &Target, words: usize) -> usize {
    let written = Cell::new(0_usize);
    let profile = target.vendor.profile();
    let head = target.headed(&post("t", ""), &profile, Vec::new()).unwrap();
    let (parts, _) = target
        .chunked(&profile, &"word ".repeat(words), |message, part| {
            let (text, first) = (Text::of(message), part == Part::First);
            let whole = || {
                written.set(written.get().saturating_add(1));
                target.whole(&head, &text, first)
            };
            target.passed(&head, &text, first, &whole).is_none()
        })
        .unwrap();
    assert!(parts.len() > 1, "{} parts", parts.len());
    written.get()
}

#[test]
fn a_whole_message_is_written_only_where_a_bound_holds_it() {
    let discord = crate::testing::discord();
    for words in [2_000, 8_000] {
        assert_eq!(whole_messages(&slack(), words), 0);
        assert_eq!(whole_messages(&discord, words), 0);
    }
    let bounded = slack().limits(Limits::new().message(2_000));
    let (few, many) = (
        whole_messages(&bounded, 2_000),
        whole_messages(&bounded, 8_000),
    );
    assert!(few > 0, "a bound on the whole message is measured");
    assert!(many <= few * 5, "{few} messages, then {many}");
}

#[test]
fn a_text_past_its_own_bound_is_refused_before_its_message_is_written() {
    let target = teams_hook(1_000).limits(Limits::new().message(1_000).first(3).rest(3));
    let profile = target.vendor.profile();
    let head = target.headed(&post("t", ""), &profile, Vec::new()).unwrap();
    let written = Cell::new(0_usize);
    let whole = || {
        written.set(written.get() + 1);
        1_001
    };
    for (body, passed, messages) in [("four", (4, 3), 0), ("two", (1_001, 1_000), 1)] {
        let text = Text::of(&Message::from_parts(body.to_owned(), None));
        assert_eq!(target.passed(&head, &text, true, &whole), Some(passed));
        assert_eq!(written.get(), messages, "{body}");
    }
}
