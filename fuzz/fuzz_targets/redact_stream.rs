//! `lunarlight_redact::Stream` answers as `Redactor::text` does, wherever its
//! input is cut, and neither stops the process.
//!
//! The first byte chooses the rules, the longest line the stream reads whole
//! and whether markers are drawn from their values, the second how many of the bytes after it are the lengths of the
//! pieces, used in turn, and the rest is the text. Pieces end anywhere, in
//! the middle of a character as readily as of a secret, because a read's
//! buffer does.
//!
//! What the pieces come out as, put together, is what the text comes out as
//! in one piece, always. Where no line is longer than the stream reads whole,
//! it is also what `Redactor::text` answers, byte for byte. A scan names a
//! place in the text for each secret taken out of it, in their order. A
//! difference is a finding: it becomes a case in the crate's tests and in `vectors/redact/`.

#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use lunarlight_redact::{Builder, Keys, MarkerKey, Redactor};
use lunarlight_secret::Secret;

/// Values a caller hands over as known: one that spans lines, one that
/// overlaps itself, and one that is part of the marker.
const KNOWN: [&str; 3] = ["s3cr3t\nnext", "abab", "DACT"];

/// A longest line short enough for the fuzzer to write past.
const SHORT: usize = 24;

/// The rules that ship, with known values and without, known values alone,
/// and all of them behind another marker.
fn builders() -> [Builder; 4] {
    let known = || Vec::from(KNOWN.map(Secret::new));
    [
        Redactor::builder(),
        Redactor::builder().known(known()),
        Redactor::builder()
            .keys(Keys::none())
            .shapes(Vec::new())
            .known(known()),
        Redactor::builder().marker("<x>").known(known()),
    ]
}

/// Each of them, writing one marker, and then drawing its markers. Built
/// once: building compiles the shapes, which is far more work than one input.
static REDACTORS: LazyLock<[[Redactor; 4]; 2]> = LazyLock::new(|| {
    let key = MarkerKey::new(Secret::new(vec![7; MarkerKey::SHORTEST])).expect("a key");
    let built = |builder: Builder| builder.build().expect("the rules build");
    [
        builders().map(built),
        builders().map(|builder| built(builder.marker_key(key.clone()))),
    ]
});

fuzz_target!(|data: &[u8]| {
    let Some((&choice, rest)) = data.split_first() else {
        return;
    };
    let Some((&count, rest)) = rest.split_first() else {
        return;
    };
    let Some((sizes, text)) = rest.split_at_checked(usize::from(count % 16)) else {
        return;
    };
    let Ok(text) = std::str::from_utf8(text) else {
        return;
    };
    let redactor = &REDACTORS[usize::from((choice >> 3) & 1)][usize::from(choice % 4)];
    let longest = if choice & 4 == 0 { 64 * 1024 } else { SHORT };

    let mut stream = redactor.stream().longest_line(longest);
    let mut pieces = Vec::new();
    let mut at = 0;
    // Lengths of nothing alone would never reach the end.
    let sizes = if sizes.iter().any(|size| *size != 0) {
        sizes
    } else {
        &[u8::MAX][..]
    };
    for size in sizes.iter().cycle() {
        if at >= text.len() {
            break;
        }
        let end = text.len().min(at + usize::from(*size));
        pieces.extend(stream.push(&text.as_bytes()[at..end]));
        at = end;
    }
    pieces.extend(stream.finish());

    let mut whole = redactor.stream().longest_line(longest);
    let mut once = whole.push(text.as_bytes());
    once.extend(whole.finish());
    assert!(pieces == once, "the stream answers by where it was cut");

    let answered = redactor.text(text);
    if text.split(['\n', '\r']).all(|line| line.len() <= longest) {
        assert_eq!(
            String::from_utf8_lossy(&pieces),
            answered,
            "the stream answers otherwise than the text"
        );
    }

    let seen = redactor.scan(text);
    assert_eq!(seen.len(), redactor.taken(text).len());
    let offsets = || seen.iter().map(|found| found.place().offset());
    assert!(offsets().is_sorted(), "a scan is out of order");
    assert!(
        offsets().all(|at| at <= text.len()),
        "a place is past the text"
    );
});
