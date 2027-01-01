//! `lunarlight_shortcuts` reads any text as the keys of a shortcut, as a
//! person's own choice of them is kept, without stopping the process, and
//! keys it read are the ones it writes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_shortcuts::{Keys, MOST_STROKES, Platform, written};

fuzz_target!(|text: &str| {
    let Ok(keys) = Keys::read(text) else {
        return;
    };
    assert!((1..=MOST_STROKES).contains(&keys.strokes().len()));
    for platform in Platform::ALL {
        let _ = written(&keys, platform, &|word: &str| word.to_owned());
    }
    assert_eq!(Keys::read(&keys.to_string()), Ok(keys));
});
