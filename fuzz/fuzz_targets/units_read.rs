//! `lunarlight_units` reads any text as a size without stopping the
//! process, and answers each as it promises.
//!
//! A size it reads is at most the most bytes, and is the same whatever a
//! bare letter means where the text has none; written in either system to
//! any places, it reads back as near as those places hold, and the largest
//! sizes, which round past the most, are refused as too large. A text it
//! refuses is refused by the kind its text calls for, and a unit refused
//! with the symbol it meant names one there is.
//!
//! The same text read as a length of time is at most the most milliseconds,
//! and written in its largest whole unit reads back as itself; read as a
//! rate it counts at least one and is written in a form that reads back as
//! itself, and neither of two equal rates exceeds the other. Each refusal
//! is by the kind its text calls for, and a slip names a symbol there is.

#![no_main]

use core::time::Duration;
use libfuzzer_sys::fuzz_target;

use lunarlight_units::time::{self, MOST_MILLISECONDS, Rate};
use lunarlight_units::{Bare, Error, MOST_BYTES, MOST_TEXT_BYTES, Places, System, read, write};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let answers = Bare::ALL.map(|bare| read(text, bare));
    let [refused, ..] = answers;
    for answer in answers {
        match answer {
            Ok(bytes) => {
                assert!(bytes <= MOST_BYTES);
                if refused.is_ok() {
                    assert_eq!(
                        answer, refused,
                        "{text:?} is read by what a bare letter means"
                    );
                }
                written(bytes);
            }
            Err(error) => refused_for(text, error),
        }
    }
    match time::read(text) {
        Ok(length) => {
            let milliseconds = u64::try_from(length.as_millis()).expect("at most 2⁵³ − 1");
            assert!(milliseconds <= MOST_MILLISECONDS);
            let written = time::write(length).expect("a length read is within the most");
            assert_eq!(time::read(&written), Ok(length), "{text:?}");
            assert_eq!(Duration::from_millis(milliseconds), length);
        }
        Err(error) => time_refused_for(text, error),
    }
    match Rate::read(text) {
        Ok(rate) => {
            assert_eq!(Rate::read(&rate.to_string()), Ok(rate), "{text:?}");
            assert!(!rate.exceeds(&rate));
        }
        Err(error) => time_refused_for(text, error),
    }
});

/// Every promise a refusal of `text` as a length of time or a rate keeps.
fn time_refused_for(text: &str, refused: time::Error) {
    match refused {
        time::Error::TooLong => assert!(text.len() > MOST_TEXT_BYTES),
        time::Error::Empty => assert!(text.trim_ascii().is_empty()),
        time::Error::Rate => assert!(!text.contains('/')),
        time::Error::Unit { meant: Some(meant) } => {
            assert!(time::Unit::named(meant).is_some(), "{meant}")
        }
        _ => assert!(text.len() <= MOST_TEXT_BYTES && !text.trim_ascii().is_empty()),
    }
}

/// A size written in each system, to each number of places, read back.
fn written(bytes: u64) {
    for system in System::ALL {
        for places in 0..=3 {
            let places = Places::new(places).expect("at most three places");
            let text = write(bytes, system, places);
            match read(&text, Bare::Refused) {
                Ok(back) => {
                    let unit = text
                        .rsplit(' ')
                        .next()
                        .and_then(lunarlight_units::Unit::named)
                        .expect("a written size ends in its unit");
                    let tenths = 10_u64.pow(u32::from(places.get()));
                    assert!(
                        back.abs_diff(bytes) <= unit.bytes() / tenths / 2 + 1,
                        "{bytes} is written as {text} and read back as {back}"
                    );
                }
                Err(error) => assert_eq!(error, Error::TooLarge, "{text}"),
            }
        }
    }
}

/// Every promise a refusal of `text` keeps.
fn refused_for(text: &str, refused: Error) {
    match refused {
        Error::TooLong => assert!(text.len() > MOST_TEXT_BYTES),
        Error::Empty => assert!(text.trim_ascii().is_empty()),
        Error::Unit { meant: Some(meant) } => {
            assert!(lunarlight_units::Unit::named(meant).is_some(), "{meant}")
        }
        _ => assert!(text.len() <= MOST_TEXT_BYTES && !text.trim_ascii().is_empty()),
    }
}
