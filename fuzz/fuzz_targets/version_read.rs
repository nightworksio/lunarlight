//! Every reader of `lunarlight_version` never stops the process, and the
//! order it gives is an order: each version stands the same as itself, the
//! standing read from the other side is reversed, the step is the same both
//! ways, and earlier than something earlier is earlier, on every triple the
//! fuzzer writes.
//!
//! A version written as SemVer and PEP 440 write it reads again as itself.
//!
//! Each text read as a bot's title is none past the most bytes; a bump read
//! from it names a package of one word and versions with a digit, and is
//! read again from the title written back in Dependabot's form, and its step
//! in each scheme is the step between its versions read in that scheme.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_version::{Bump, Limits, MOST_TITLE_BYTES, Scheme, Standing, Step, Version};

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
    for text in &input.texts {
        bumped(text, &limits);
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

/// Every promise a bump read from `title` keeps.
fn bumped(title: &str, limits: &Limits) {
    let Some(bump) = Bump::read(title) else {
        return;
    };
    assert!(title.len() <= MOST_TITLE_BYTES);
    assert!(!bump.package.is_empty() && !bump.package.contains([' ', ',']));
    let digit = |version: &str| version.bytes().any(|byte| byte.is_ascii_digit());
    assert!(digit(&bump.to) && bump.from.as_deref().is_none_or(digit), "{title:?}");
    if let Some(from) = &bump.from
        && !from.contains(' ')
        && !bump.to.contains(' ')
    {
        let again = format!("Bump {} from {from} to {}", bump.package, bump.to);
        let read = Bump::read(&again).expect("a bump written back reads again");
        assert_eq!((&read.package, &read.to), (&bump.package, &bump.to), "{title:?}");
    }
    for scheme in SCHEMES {
        let step = bump.step(scheme, limits);
        let read = |text: &str| Version::read(scheme, text, limits).ok();
        let both = bump.from.as_deref().and_then(read).zip(read(&bump.to));
        assert_eq!(step, both.map(|(from, to)| from.step(&to)), "{title:?}");
    }
}
