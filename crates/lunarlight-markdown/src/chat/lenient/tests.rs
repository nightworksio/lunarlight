use lunarlight_lines::Measure;
use std::cell::Cell;

use super::*;
use crate::chat::Profile;
use crate::chat::examples::{all, backslash, html, plain};
use crate::chat::judged::check_literal as literal_inert;
use crate::{Kind, Limits};

fn room(profile: Profile, most: usize) -> Profile {
    profile.length(Measure::Chars, most)
}

/// A profile that refuses every Markdown longer than `bytes`.
fn narrow(profile: Profile, bytes: usize) -> Profile {
    profile.limits(Limits::default().bytes(bytes))
}

fn bodies(parts: &[Message]) -> Vec<&str> {
    parts.iter().map(Message::body).collect()
}

#[test]
fn markdown_that_is_read_is_written_as_convert_writes_it() {
    for profile in all() {
        let markdown = "a *b* [c](https://example.org/c)\n\n- d";
        let written = profile.convert_or_literal(markdown);
        assert_eq!(written.written(), &profile.convert(markdown).unwrap());
        assert_eq!(written.refused(), None);
        assert_eq!(written.into_written(), profile.convert(markdown).unwrap());
    }
}

#[test]
fn markdown_that_is_refused_is_written_as_its_text_and_says_why() {
    for profile in all() {
        let profile = narrow(profile, 8);
        let text = "**@everyone** <b>now</b>";
        let written = profile.convert_or_literal(text);
        assert_eq!(written.written(), &profile.literal(text));
        assert_eq!(literal_inert(written.written(), &profile), Ok(()));
        let refused = written.refused().unwrap();
        assert_eq!(refused.reason(), Kind::TooLarge { limit: 8 });
        assert_eq!(Some(refused), profile.convert(text).err().as_ref());
    }
    for (text, kind) in [
        ("1. ~~~\n- a", "open_block"),
        (&*"> ".repeat(200), "too_deep"),
    ] {
        let written = backslash().convert_or_literal(text);
        assert_eq!(written.refused().map(Error::kind), Some(kind));
        assert_eq!(written.written(), &backslash().literal(text));
    }
}

#[test]
fn markdown_that_is_read_is_cut_with_every_piece_cut_as_a_last_resort() {
    let markdown = "see [the notes](https://example.org/n) now";
    let profile = room(plain(), 21);
    assert!(profile.chunk(markdown).is_err());
    let written = profile.chunk_or_literal(markdown);
    assert_eq!(written.refused(), None);
    assert_eq!(
        written.written(),
        &profile
            .last_resort(LastResort::Cut)
            .chunk(markdown)
            .unwrap()
    );
    assert_eq!(profile.cuts(), LastResort::Refuse);
}

#[test]
fn a_refused_text_is_cut_at_line_ends_then_words_then_graphemes_then_characters() {
    let cut = |text: &str, most: usize| -> Vec<String> {
        let written = narrow(room(plain(), most), 1).chunk_or_literal(text);
        assert_eq!(written.refused().map(Error::kind), Some("too_large"));
        written
            .into_written()
            .into_iter()
            .map(|part| part.body)
            .collect()
    };
    assert_eq!(cut("one two\nthree four", 12), ["one two", "three four"]);
    assert_eq!(cut("one two three four", 12), ["one two", "three four"]);
    assert_eq!(cut("one  \n\n  two", 4), ["one", "two"]);
    assert_eq!(cut("abcdefgh", 3), ["abc", "def", "gh"]);
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(cut(&format!("{family}{family}"), 6), [family, family]);
    assert_eq!(cut(family, 3), ["👨\u{200d}👩", "\u{200d}👧"]);
    assert_eq!(cut("   \n ", 3), [""]);
}

#[test]
fn a_character_no_part_holds_is_a_part_of_its_own() {
    let profile = narrow(room(backslash(), 1), 1);
    let parts = profile.chunk_or_literal("a*b").into_written();
    assert_eq!(bodies(&parts), ["a", "\\*", "b"]);
    let parts = plain().chunk_fitting_or_literal("ab c", |_, _| false);
    assert_eq!(bodies(parts.written()), ["a", "b", "c"]);
    let parts = narrow(plain(), 1).chunk_fitting_or_literal("ab c", |_, _| false);
    assert_eq!(bodies(parts.written()), ["a", "b", "c"]);
}

#[test]
fn a_caller_s_test_holds_the_first_part_and_the_later_ones_apart() {
    let fits = |message: &Message, part: Part| {
        message.body.len() <= if part == Part::First { 8 } else { 4 }
    };
    let written = narrow(plain(), 1).chunk_fitting_or_literal("aaaa bbb cccc dddd", fits);
    assert_eq!(bodies(written.written()), ["aaaa bbb", "cccc", "dddd"]);
    let profile = narrow(html(), 1).length(Measure::Bytes, 16);
    let parts = profile.chunk_or_literal("a <b> c").into_written();
    // Its body of five bytes and its HTML of eleven fill a part of 16.
    assert_eq!(bodies(&parts), ["a <b>", "c"]);
    assert_eq!(parts[0].html(), Some("a &lt;b&gt;"));
}

#[test]
fn every_part_of_a_refused_text_fits_shows_its_text_and_keeps_it_in_order() {
    let text = "**@here** <script>x</script> [a](javascript:b) `c`\n\n#tag &amp; done ".repeat(40);
    for profile in all() {
        let profile = narrow(room(profile, 30), 64);
        let written = profile.chunk_or_literal(&text);
        assert!(written.refused().is_some());
        for part in written.written() {
            assert!(part.size(Measure::Chars) <= 30, "{part:?}");
            assert_eq!(literal_inert(part, &profile), Ok(()), "{part:?}");
        }
    }
    let parts = narrow(room(plain(), 30), 64)
        .chunk_or_literal(&text)
        .into_written();
    let shown: String = bodies(&parts).concat().replace('\u{200B}', "");
    let squeezed: String = text.split_whitespace().collect();
    assert_eq!(shown.split_whitespace().collect::<String>(), squeezed);
}

#[test]
fn a_long_refused_text_is_measured_about_as_often_as_its_parts_have_digits() {
    let text = "word ".repeat(20_000);
    let measured = Cell::new(0_usize);
    let fits = |message: &Message, _: Part| {
        measured.set(measured.get() + message.body.len());
        message.body.len() <= 100
    };
    let written = narrow(plain(), 1).chunk_fitting_or_literal(&text, fits);
    assert_eq!(written.written().len(), 1_000);
    // Each part of about a hundred bytes is measured as about seven times
    // its length, its length having seven binary digits, and a few more.
    assert!(measured.get() <= 32 * text.len(), "{}", measured.get());
}
