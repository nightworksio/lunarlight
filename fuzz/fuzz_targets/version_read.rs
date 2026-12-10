//! Every reader of `lunarlight_version` never stops the process, and the
//! order it gives is an order: each version stands the same as itself, the
//! standing read from the other side is reversed, the step is the same both
//! ways, and earlier than something earlier is earlier, on every triple the
//! fuzzer writes.
//!
//! A version written as SemVer and PEP 440 write it reads again as itself.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_version::{Limits, Scheme, Standing, Step, Version};

const SCHEMES: [Scheme; 4] = [Scheme::SemVer, Scheme::Composer, Scheme::Pep440, Scheme::Tag];

#[derive(Debug, Arbitrary)]
struct Input {
    scheme: u8,
    texts: [String; 3],
    other: u8,
}

fuzz_target!(|input: Input| {
    let limits = Limits::default();
    let scheme = SCHEMES[usize::from(input.scheme) % SCHEMES.len()];
    let pairs: Vec<(Version, &String)> = input
        .texts
        .iter()
        .filter_map(|text| {
            let read = Version::read(scheme, text, &limits);
            if let Err(error) = &read {
                assert!(!error.kind().is_empty());
            }
            read.ok().map(|version| (version, text))
        })
        .collect();
    let read: Vec<&Version> = pairs.iter().map(|(version, _)| version).collect();
    for (version, text) in &pairs {
        assert_eq!(version.against(version), Standing::Same, "{text:?}");
        assert_eq!(version.step(version), Step::Same, "{text:?}");
        let written = version.to_string();
        match scheme {
            Scheme::SemVer => assert_eq!(&written, *text),
            Scheme::Pep440 | Scheme::Tag => {
                // A normalized version may be longer than the one read.
                let longer = limits.length(limits.most_length() * 4);
                let again = Version::read(scheme, &written, &longer).expect("it reads again");
                assert_eq!(again.to_string(), written);
                assert_eq!(again.against(version), Standing::Same, "{text:?}");
            }
            _ => {}
        }
    }
    for one in read.iter().copied() {
        for two in read.iter().copied() {
            let standing = one.against(two);
            assert_eq!(two.against(one), standing.reversed(), "{one} {two}");
            assert_eq!(two.step(one), one.step(two), "{one} {two}");
            if standing == Standing::Same {
                assert!(matches!(one.step(two), Step::Same | Step::Build), "{one} {two}");
            }
            for three in read.iter().copied() {
                let below = |a: &Version, b: &Version| {
                    matches!(a.against(b), Standing::Earlier | Standing::Same)
                };
                if below(one, two) && below(two, three) {
                    let expected = if one.against(two) == Standing::Same
                        && two.against(three) == Standing::Same
                    {
                        Standing::Same
                    } else {
                        Standing::Earlier
                    };
                    assert_eq!(one.against(three), expected, "{one} {two} {three}");
                }
            }
        }
    }
    // A version of another scheme cannot be told apart from any of these.
    let other = SCHEMES[usize::from(input.other) % SCHEMES.len()];
    if other != scheme {
        for (version, text) in &pairs {
            if let Ok(elsewhere) = Version::read(other, text, &limits) {
                assert_eq!(version.against(&elsewhere), Standing::Untellable);
                assert_eq!(version.step(&elsewhere), Step::Untellable);
            }
        }
    }
});
