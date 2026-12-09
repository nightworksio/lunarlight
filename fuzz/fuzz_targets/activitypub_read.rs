//! Whatever another server sends as an actor's or a key's document, as an
//! activity, as a `WebFinger` answer or as `NodeInfo`, reading it answers or
//! refuses and never stops the process: a key that is taken is held by the
//! actor its id names, or claimed by an owner on the key's own origin;
//! every inbox an actor's document names is on the actor's own origin; and
//! a `WebFinger` answer and a `NodeInfo` document read back as themselves
//! once written.
//!
//! The input is an id, a NUL, and the document.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_activitypub::nodeinfo::{Located, NodeInfo};
use lunarlight_activitypub::webfinger::{Jrd, Resource};
use lunarlight_activitypub::{
    Activity, Actor, Context, Found, Limits, Rules, document_of, key,
};

fuzz_target!(|data: &[u8]| {
    let (named, body) = match data.iter().position(|&byte| byte == 0) {
        Some(at) => (&data[..at], &data[at + 1..]),
        None => (&[][..], data),
    };
    let named = String::from_utf8_lossy(named);
    for context in [Context::Required, Context::Assumed] {
        let rules = Rules {
            context,
            ..Rules::new()
        };
        match key(body, &named, &rules) {
            Ok(Found::Held(owned)) => {
                assert_eq!(owned.actor(), document_of(&named));
                assert_eq!(owned.key_id(), named);
            }
            Ok(Found::Claimed(claimed)) => {
                assert!(rules.ids.same_origin(claimed.owner(), &named));
                if let Ok(owned) = claimed.clone().confirm(body, &rules) {
                    assert_eq!(owned.actor(), claimed.owner());
                }
            }
            Err(error) => drop(error.to_string()),
        }
        if let Ok(actor) = Actor::read(body, &named, &rules) {
            assert_eq!(actor.id(), named);
            assert!(rules.ids.same_origin(actor.inbox(), &named));
            if let Some(shared) = actor.shared_inbox() {
                assert!(rules.ids.same_origin(shared, &named));
            }
        }
        drop(Activity::read(body, &rules));
    }
    // What is written escapes what was read, and may be longer.
    let back = Limits::default()
        .bytes(body.len().saturating_mul(6).saturating_add(1024))
        .depth(8);
    if let Ok(jrd) = Jrd::read(body, Limits::default()) {
        let written = jrd.to_json();
        assert_eq!(Jrd::read(written.as_bytes(), back).as_ref(), Ok(&jrd));
        if let Ok(resource) = Resource::parse(&named) {
            let _ = jrd.names(&resource);
        }
    }
    if let Ok(info) = NodeInfo::read(body, Limits::default()) {
        // What is written is schema 2.1, and a server that does not say
        // whether anyone may sign up is written as one where none may.
        let mut written = NodeInfo::read(info.to_json().as_bytes(), back).unwrap();
        written.version.clone_from(&info.version);
        if info.open_registrations.is_none() {
            assert_eq!(written.open_registrations, Some(false));
            written.open_registrations = None;
        }
        assert_eq!(written, info);
    }
    let _ = Located::read(body, Limits::default());
});
