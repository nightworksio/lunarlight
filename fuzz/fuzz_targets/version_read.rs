//! Every reader of `lunarlight_version` never stops the process, and the
//! order it gives is an order: each version stands the same as itself, the
//! standing read from the other side is reversed, the step is the same both
//! ways, and earlier than something earlier is earlier, on every triple the
//! fuzzer writes.
//!
//! Builds ordered by a form of the fuzzer's own stand as an order has them,
//! and as without it wherever the two were told apart.
//!
//! A version written as SemVer and PEP 440 write it reads again as itself.
//!
//! Each text read as a bot's title is none past the most bytes; a bump read
//! from it names a package of one word and versions with a digit, and is
//! read again from the title written back in Dependabot's form, and its step
//! in each scheme is the step between its versions read in that scheme.
//!
//! Each text read as a pattern is one or is refused with a kind; a title it
//! reads is within the most bytes, its package a run of the title and each
//! version a run with no white space, and its size told only where both
//! versions are.
//!
//! Each text read as a bot's commit message, alone and as a group's lines,
//! is none past the most bytes; the updates it reads are no more than the
//! most, each of a package of one word within its bound and versions with a
//! digit, one the block alone names has no version it goes from and may
//! have none it goes to, one the text alone names in a sentence that does
//! not read has neither, and every other one has a version it goes to; a
//! message that leaves a package out is not complete; and a message whose
//! subject reads as a title is never none.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_version::{
    BuildForm, Bump, BumpPattern, Bumps, Evidence, Limits, MOST_FIELD_BYTES, MOST_MESSAGE_BYTES,
    MOST_PATTERN_BYTES, MOST_TITLE_BYTES, MOST_UPDATES, Scheme, Standing, Step, Version,
};

const SCHEMES: [Scheme; 4] = [
    Scheme::SemVer,
    Scheme::Composer,
    Scheme::Pep440,
    Scheme::Tag,
];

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
                assert!(
                    matches!(one.step(two), Step::Same | Step::Build),
                    "{one} {two}"
                );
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
    built(&read, &input.texts[0]);
    for text in &input.texts {
        bumped(text, &limits);
        messaged(text);
    }
    let [package, from, to] = &input.texts;
    patterned(package, from);
    patterned(&format!("{package}{{package}}{from}"), to);
    messaged(&format!(
        "Bump the x group with 1 update\n\nUpdates `{package}` from {from} to {to}\n\n---\nupdated-dependencies:\n- dependency-name: {package}\n  dependency-version: {to}\n..."
    ));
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

/// Every promise the order of builds by the form `before` begins keeps.
fn built(read: &[&Version], before: &str) {
    let written = format!("{before}{{build}}");
    let form = match BuildForm::new(&written) {
        Ok(form) => form,
        Err(error) => {
            assert!(!error.kind().is_empty() && !error.to_string().is_empty());
            return;
        }
    };
    assert_eq!(form.to_string(), written);
    for one in read {
        for two in read {
            let standing = one.against_built(two, &form);
            assert_eq!(two.against_built(one, &form), standing.reversed());
            let without = one.against(two);
            assert!(
                without == standing || without == Standing::Untellable,
                "{one} {two}"
            );
        }
    }
}

/// Every promise a bump read from `title` keeps.
fn bumped(title: &str, limits: &Limits) {
    let Some(bump) = Bump::read(title) else {
        return;
    };
    assert!(title.len() <= MOST_TITLE_BYTES);
    assert!(!bump.package.is_empty() && !bump.package.contains([' ', ',']));
    assert_eq!(Bump::read_with(title, &[]).as_ref(), Some(&bump));
    let digit = |version: &str| version.bytes().any(|byte| byte.is_ascii_digit());
    let to = bump
        .to
        .as_deref()
        .expect("a bot's title says where it goes");
    assert!(
        digit(to) && bump.from.as_deref().is_none_or(digit),
        "{title:?}"
    );
    if let Some(from) = &bump.from
        && !from.contains(' ')
        && !to.contains(' ')
    {
        let again = format!("Bump {} from {from} to {to}", bump.package);
        let read = Bump::read(&again).expect("a bump written back reads again");
        assert_eq!(
            (&read.package, &read.to),
            (&bump.package, &bump.to),
            "{title:?}"
        );
    }
    for scheme in SCHEMES {
        let step = bump.step(scheme, limits);
        let read = |text: &str| Version::read(scheme, text, limits).ok();
        let both = bump.from.as_deref().and_then(read).zip(read(to));
        assert_eq!(step, both.map(|(from, to)| from.step(&to)), "{title:?}");
    }
}

/// Every promise a pattern written as `written` keeps, and the bump it
/// reads from `title`.
fn patterned(written: &str, title: &str) {
    let pattern = match BumpPattern::new(written) {
        Ok(pattern) => pattern,
        Err(error) => {
            assert!(!error.kind().is_empty() && !error.to_string().is_empty());
            return;
        }
    };
    assert!(written.len() <= MOST_PATTERN_BYTES);
    assert_eq!(pattern.as_str(), written);
    let Some(bump) = pattern.read(title) else {
        return;
    };
    assert!(title.len() <= MOST_TITLE_BYTES);
    assert!(
        !bump.package.is_empty() && title.contains(&bump.package),
        "{written:?} {title:?}"
    );
    for version in [&bump.from, &bump.to].into_iter().flatten() {
        assert!(!version.is_empty() && !version.contains(char::is_whitespace));
        assert!(title.contains(version.as_str()), "{written:?} {title:?}");
    }
    if bump.size().is_some() {
        assert!(
            bump.from.is_some() && bump.to.is_some(),
            "{written:?} {title:?}"
        );
    }
    assert_eq!(Bump::read_with(title, &[pattern]), Some(bump));
}

/// Every promise the packages read from `message` keep.
fn messaged(message: &str) {
    let first = message.lines().next().unwrap_or_default();
    let Some(bumps) = Bumps::read(message) else {
        assert!(
            message.len() > MOST_MESSAGE_BYTES || Bump::read(first).is_none(),
            "{message:?}"
        );
        return;
    };
    assert!(message.len() <= MOST_MESSAGE_BYTES);
    assert!(!bumps.updates.is_empty() && bumps.updates.len() <= MOST_UPDATES);
    assert!(
        bumps.declared.is_none() || bumps.group.is_some(),
        "{message:?}"
    );
    assert!(bumps.left_out == 0 || !bumps.complete(), "{message:?}");
    let digit = |version: &str| version.bytes().any(|byte| byte.is_ascii_digit());
    for update in &bumps.updates {
        let bump = &update.bump;
        assert!(!bump.package.is_empty() && !bump.package.contains([' ', ',']));
        assert!(bump.package.len() <= MOST_TITLE_BYTES, "{message:?}");
        assert!(update.evidence != Evidence::Metadata || bump.package.len() <= MOST_FIELD_BYTES);
        assert!(
            bump.to.as_deref().is_none_or(digit) && bump.from.as_deref().is_none_or(digit),
            "{message:?}"
        );
        assert!(
            bump.to.is_some()
                || update.evidence == Evidence::Metadata
                || (update.evidence == Evidence::Text && bump.from.is_none()),
            "{message:?}"
        );
        if update.evidence == Evidence::Metadata {
            assert!(bump.from.is_none(), "{message:?}");
        }
        for field in [&update.dependency_type, &update.update_type, &update.group] {
            assert!(
                field
                    .as_ref()
                    .is_none_or(|text| !text.is_empty() && text.len() <= MOST_FIELD_BYTES)
            );
        }
    }
}
