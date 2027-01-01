//! `lunarlight_cassette` reads any text as a cassette without stopping the
//! process, within its limit, and a cassette it writes is written the same
//! once it is read back.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_cassette::{Cassette, Limits, ReadError};

fuzz_target!(|text: &str| {
    let short = Limits::new().bytes(64);
    if text.len() > 64 {
        assert!(matches!(
            Cassette::from_json(text, short),
            Err(ReadError::TooLong { limit: 64 })
        ));
    }
    let Ok(cassette) = Cassette::from_json(text, Limits::new()) else {
        return;
    };
    // What is read may be written longer than a file may be.
    if let Ok(written) = cassette.to_json() {
        let again = Cassette::from_json(&written, Limits::new()).expect("what is written reads");
        assert_eq!(again.to_json(), Ok(written));
    }
});
