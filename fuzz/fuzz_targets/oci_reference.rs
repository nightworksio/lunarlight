//! `lunarlight_oci::Reference::parse`, and the readers of a digest and a
//! platform beside it, never stop the process, and what each reads it
//! writes so that it reads again as itself.
//!
//! A reference read is within its bounds, its name among them with Docker
//! Hub's names filled in. Docker Hub is named one way in whatever case it
//! is written, its repository is one a registry names, and one on Docker
//! Hub has at least two parts. What its manifest is asked for by is its
//! digest, its tag or `latest`.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_oci::{DOCKER_HUB, Digest, LATEST, MOST_NAME, MOST_REFERENCE, Platform, Reference};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(digest) = Digest::parse(text) {
        assert_eq!(digest.to_string(), text);
    }
    if let Ok(platform) = Platform::parse(text) {
        assert_eq!(Platform::parse(&platform.to_string()), Ok(platform));
    }
    let reference = match Reference::parse(text) {
        Ok(reference) => reference,
        Err(error) => {
            let _ = error.to_string();
            return;
        }
    };
    assert!(text.len() <= MOST_REFERENCE);
    if reference.registry().eq_ignore_ascii_case(DOCKER_HUB) {
        assert_eq!(reference.registry(), DOCKER_HUB);
    }
    assert!(!reference.repository().is_empty());
    assert!(reference.registry().len() + 1 + reference.repository().len() <= MOST_NAME);
    if reference.registry() == DOCKER_HUB {
        assert!(reference.repository().contains('/'));
    }
    let target = reference.target();
    match (reference.digest(), reference.tag()) {
        (Some(digest), _) => assert_eq!(target, digest.to_string()),
        (None, Some(tag)) => assert_eq!(target, tag.to_string()),
        (None, None) => assert_eq!(target, LATEST),
    }
    let written = reference.to_string();
    assert_eq!(Reference::parse(&written), Ok(reference), "{written}");
});
