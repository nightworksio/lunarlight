//! `lunarlight_forge::Delivery` names any headers and reads any body
//! without stopping the process.
//!
//! The headers, the body, the forge a caller may name and the limits are
//! all the fuzzer's. A delivery named is of a forge whose header was sent
//! with a value; a body longer than is read is refused before it is read,
//! unless its event is of no kind read; and a push lists no more commits
//! than are read, each path once, and is cut short where it left any out;
//! an issue's is read from an issue's delivery alone, its number within
//! what every language reads.

#![no_main]

use std::collections::BTreeSet;

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_forge::{Delivery, Event, EventKind, EventLimits, Forge, Kind, MOST_NUMBER};
use lunarlight_http::Headers;

/// More headers than a delivery of any forge carries.
const MOST_HEADERS: usize = 16;

/// The headers each forge names its event in.
const NAMED: [(&str, Forge); 4] = [
    ("x-forgejo-event", Forge::Forgejo),
    ("x-gitea-event", Forge::Forgejo),
    ("x-gitlab-event", Forge::GitLab),
    ("x-github-event", Forge::GitHub),
];

#[derive(Debug, Arbitrary)]
struct Sent {
    headers: Vec<(String, String)>,
    forge: Option<u8>,
    bytes: Option<u16>,
    commits: Option<u8>,
    github_pushed: Option<u8>,
    body: Vec<u8>,
}

fuzz_target!(|sent: Sent| {
    let pairs: Vec<(String, String)> = sent.headers.into_iter().take(MOST_HEADERS).collect();
    let headers = Headers::received(
        pairs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    );
    let named = sent
        .forge
        .map(|pick| Forge::ALL[usize::from(pick) % Forge::ALL.len()]);
    let delivery = match named {
        Some(forge) => Delivery::from_forge(forge, &headers),
        None => Delivery::from_headers(&headers),
    };
    let delivery = match delivery {
        Ok(delivery) => delivery,
        Err(error) => {
            assert_eq!(error.reason(), Kind::NotAnEvent);
            return;
        }
    };
    assert!(named.is_none_or(|forge| forge == delivery.forge()));
    assert!(!delivery.name().is_empty());
    assert!(pairs.iter().any(|(name, value)| value == delivery.name()
        && NAMED.iter().any(
            |(header, forge)| name.eq_ignore_ascii_case(header) && *forge == delivery.forge()
        )));
    assert!(EventKind::ALL.contains(&delivery.kind()));
    let mut limits = EventLimits::new();
    if let Some(bytes) = sent.bytes {
        limits = limits.bytes(usize::from(bytes));
    }
    if let Some(commits) = sent.commits {
        limits = limits.commits(usize::from(commits));
    }
    if let Some(commits) = sent.github_pushed {
        limits = limits.github_pushed(usize::from(commits));
    }
    let read = delivery.read_within(&sent.body, &limits);
    let long = sent.body.len() > limits.most_bytes();
    match read {
        Err(error) => {
            assert!(matches!(error.reason(), Kind::TooLong | Kind::Malformed));
            assert_eq!(error.reason() == Kind::TooLong, long);
            let _ = (error.to_string(), format!("{error:?}"));
        }
        Ok(Event::Other) => assert_eq!(delivery.kind(), EventKind::Other),
        Ok(event) => {
            assert!(!long);
            if let Event::Push(push) = &event {
                assert!(push.commits().len() <= limits.most_commits());
                let paths: BTreeSet<&String> = push.paths().iter().collect();
                assert_eq!(paths.len(), push.paths().len());
                let named: BTreeSet<&String> = push
                    .commits()
                    .iter()
                    .flat_map(|commit| {
                        commit
                            .added()
                            .iter()
                            .chain(commit.modified())
                            .chain(commit.removed())
                    })
                    .collect();
                assert_eq!(named, paths);
                if push
                    .total()
                    .is_some_and(|total| total > push.commits().len() as u64)
                {
                    assert!(push.cut_short());
                }
            }
            if let Event::Issue(issue) = &event {
                assert_eq!(delivery.kind(), EventKind::Issue);
                assert!(issue.issue().number() <= MOST_NUMBER);
            }
            let _ = format!("{event:?}");
        }
    }
});
