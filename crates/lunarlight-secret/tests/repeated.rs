//! That a text is read once, whatever it repeats: a text is a stranger's, and
//! one that is read again for each piece of it costs the square of its length.
//! The pieces are those of `vectors/secret/repeated/`, which every language
//! reads for a test like this one.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "how long a call takes is what is asked, by the machine's own clock"
)]

use std::time::{Duration, Instant};

use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::{path_without_credentials, withheld, withheld_text};
use serde_json::Value;

/// How long a text is, which is read in a small part of [`LONG`], and in many
/// times it once for each piece.
const BYTES: usize = 40_000;

/// How long one text may take before it is held to a shorter one.
const LONG: Duration = Duration::from_secs(2);

/// How long `bytes` of `front` and then of `piece` take to be shown.
fn took(front: &str, piece: &str, bytes: usize) -> Duration {
    let text = front.repeat(bytes) + &piece.repeat(bytes / piece.len());
    let start = Instant::now();
    let shown = [
        withheld(&text),
        withheld_text(&text),
        SecretText::plain(format!("https://a/{text}")).without_credentials(),
        path_without_credentials(&text),
    ];
    let took = start.elapsed();
    assert!(shown.iter().all(|shown| shown.len() < 8 * bytes));
    took
}

/// A busy machine takes longer for every text, so one that takes long is held
/// to a text of a quarter of it: read once it takes four times that, and read
/// for each piece sixteen times.
#[test]
fn a_long_text_is_read_once_whatever_it_repeats() {
    let vector: Value =
        serde_json::from_str(include_str!("../../../vectors/secret/repeated/pieces.json")).unwrap();
    let pieces = vector["input"]["repeated"].as_array().unwrap();
    assert!(pieces.len() > 1);
    for piece in pieces.iter().map(|piece| piece.as_str().unwrap()) {
        for front in ["", "a"] {
            let whole = took(front, piece, BYTES);
            if whole > LONG {
                let quarter = took(front, piece, BYTES / 4);
                assert!(
                    whole < quarter * 8,
                    "{piece:?} behind {front:?} took {whole:?}, and a quarter of it {quarter:?}"
                );
            }
        }
    }
}
