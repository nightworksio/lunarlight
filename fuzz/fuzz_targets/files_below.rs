//! `lunarlight_files` reads any text as a path below a directory without
//! stopping the process, and what it takes names a file below it.
//!
//! No segment is empty, `.`, `..` or holds a NUL or a `/`, and a path read
//! again from what it is kept as is itself. A name every platform takes is
//! one any reading takes, and a portable one is taken by both.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_files::{Below, Names, Reading, Separators};

fuzz_target!(|text: &str| {
    for names in [Names::Any, Names::Everywhere, Names::Portable] {
        for separators in [Separators::Slash, Separators::Both] {
            let reading = Reading::new().names(names).separators(separators);
            let Ok(below) = Below::with(text, reading) else {
                continue;
            };
            assert!(!below.segments().is_empty());
            for segment in below.segments() {
                assert!(!segment.is_empty() && segment != "." && segment != "..");
                assert!(!segment.contains(['\0', '/']));
                assert!(separators == Separators::Slash || !segment.contains('\\'));
            }
            assert_eq!(below.segments().join("/"), below.as_str());
            assert_eq!(Below::with(below.as_str(), reading), Ok(below));
        }
    }
    let taken = |names| Below::with(text, names).is_ok();
    assert!(!taken(Names::Portable) || taken(Names::Everywhere));
    assert!(!taken(Names::Everywhere) || taken(Names::Any));
});
