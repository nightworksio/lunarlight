//! `lunarlight_prose::kind` says what any text is without stopping the
//! process, and answers as it promises.
//!
//! The first three bytes are the thresholds, and the fourth says what
//! stands before the text when it is asked a second time: a run of one
//! character that ends a few bytes short of the bound, so that the bound
//! falls inside the text however short the fuzzer's input is.
//!
//! A text has one answer however often it is asked. Only its first `MOST_READ`
//! bytes are read, so that part alone, cut where a character ends, has the
//! same answer, and so does that part without the white space around it.
//! It is blank exactly where nothing but white space is read. The
//! thresholds decide between prose and other and nothing else: a text that
//! is a token is the same token under thresholds that ask for nothing, and
//! one that is prose or other is prose under them.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_prose::{Kind, MOST_READ, Thresholds, kind};

/// What the run before the text is made of: a digit, white space, a letter,
/// and a character of two bytes, which the bound can fall inside of.
const FILLS: [&str; 4] = ["1", " ", "a", "\u{e9}"];

/// The thresholds that ask for nothing.
const FREE: Thresholds = Thresholds {
    least_letters: 0,
    least_words: 0,
    least_letter_share: 0.0,
};

fuzz_target!(|data: &[u8]| {
    let Some((&[letters, words, share, fill], rest)) = data.split_first_chunk::<4>() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let thresholds = Thresholds {
        least_letters: u32::from(letters),
        least_words: u32::from(words),
        // From none of the characters to nearly twice all of them, which
        // no text meets.
        least_letter_share: f64::from(share) / 128.0,
    };
    told(text, &thresholds);
    let piece = FILLS.get(usize::from(fill % 4)).copied().unwrap_or("1");
    let short = usize::from(fill / 4);
    let before = piece.repeat(MOST_READ.saturating_sub(short) / piece.len());
    told(&format!("{before}{text}"), &thresholds);
});

/// Asks what `text` is, and holds the answer to what the crate promises.
fn told(text: &str, thresholds: &Thresholds) {
    let answer = kind(text, thresholds);
    assert_eq!(kind(text, thresholds), answer);
    assert!(!answer.name().is_empty());

    let mut end = text.len().min(MOST_READ);
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    let read = text.get(..end).unwrap_or_default();
    assert_eq!(kind(read, thresholds), answer);
    assert_eq!(kind(read.trim(), thresholds), answer);
    assert_eq!(answer == Kind::Blank, read.trim().is_empty());

    let free = kind(text, &FREE);
    if matches!(answer, Kind::Prose | Kind::Other) {
        assert_eq!(free, Kind::Prose);
    } else {
        assert_eq!(free, answer);
    }
}
