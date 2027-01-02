use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jiff::Timestamp;
use zeroize::Zeroize;

use super::*;
use crate::bound::Bound;

fn token() -> Secret<String> {
    Secret::named("DISCORD_TOKEN", "hunter2")
}

#[test]
fn secrets_are_equal_by_their_name_and_their_whole_value() {
    assert_eq!(token(), token());
    assert_ne!(token(), Secret::named("DISCORD_TOKEN", "hunter3"));
    assert_ne!(token(), Secret::named("DISCORD_TOKEN", "hunter"));
    assert_ne!(token(), Secret::named("DISCORD_TOKEN", "hunter22"));
    assert_ne!(token(), Secret::named("OTHER", "hunter2"));
    assert_ne!(token(), Secret::new("hunter2"));
    assert_eq!(Secret::<String>::new("hunter2"), Secret::new("hunter2"));
    assert_eq!(Secret::<Vec<u8>>::new([1, 2]), Secret::new([1, 2]));
}

#[test]
fn a_secret_named_where_there_is_a_name_is_the_one_named_or_unnamed() {
    let named: Secret<String> = Secret::named_if(Some("DISCORD_TOKEN"), "hunter2");
    assert_eq!(named, token());
    assert_eq!(named.name(), Some("DISCORD_TOKEN"));
    let unnamed: Secret<Vec<u8>> = Secret::named_if(None, [1, 2]);
    assert_eq!(unnamed, Secret::new([1, 2]));
    assert_eq!(unnamed.name(), None);
    assert_eq!(unnamed.redacted(), REDACTED);
}

#[test]
fn every_byte_counts_whatever_the_bytes_before_it() {
    // Two differences that cancel each other when folded with the wrong
    // operator, and one byte that differs from a zero in a single bit.
    assert!(same(b"hunter2", b"hunter2"));
    assert!(same(b"", b""));
    assert!(!same(b"xy", b"yx"));
    assert!(!same(b"aa", b"bb"));
    assert!(!same(&[0, 1], &[0, 0]));
    assert!(!same(&[1, 2], &[2, 1]));
    assert!(!same(b"hunter2", b"hunter"));
    assert!(!same(b"hunter", b"hunter2"));
    assert!(!same(b"", b"h"));
    assert!(!same(b"h", b""));
}

#[test]
fn a_held_value_repeated_or_cut_short_is_not_the_one_held() {
    // The held bytes are compared again from the first once they run out,
    // so a value presented as the held one twice over differs by its
    // length alone.
    assert!(!same(b"ab", b"abab"));
    assert!(!same(b"abab", b"ab"));
    assert!(!same(b"a", b"aaaa"));
    assert!(!same(b"", b"aaaa"));
}

#[test]
fn an_empty_held_value_is_compared_as_one_zero_byte_and_matches_only_nothing() {
    // The stand-in an empty value is read as is never a value that was
    // held: a zero byte presented against it differs by its length.
    assert!(!same(b"", &[0]));
    assert!(!same(b"", &[0, 0]));
    assert!(same(b"", b""));
}

#[test]
fn a_secret_matches_its_value_and_nothing_else_whatever_its_name_or_expiry() {
    let secret = token().with_expires(Timestamp::UNIX_EPOCH);
    assert!(secret.matches(b"hunter2"));
    assert!(Secret::<Vec<u8>>::new([1, 2]).matches(&[1, 2]));
    for presented in [
        &b"hunter"[..],
        b"hunter22",
        b"hunter2hunter2",
        b"Hunter2",
        b"",
    ] {
        assert!(!secret.matches(presented), "{presented:?}");
    }
    assert!(Secret::<String>::new("").matches(b""));
}

#[test]
fn a_secret_shows_its_name_and_never_its_value() {
    let secret = token();
    assert_eq!(secret.name(), Some("DISCORD_TOKEN"));
    assert_eq!(secret.expose(), "hunter2");
    assert_eq!(format!("{secret:?}"), "[REDACTED:DISCORD_TOKEN]");
    assert_eq!(format!("{secret}"), "[REDACTED:DISCORD_TOKEN]");
    assert_eq!(secret.redacted(), "[REDACTED:DISCORD_TOKEN]");
}

#[test]
fn a_secret_with_no_name_shows_the_marker_alone() {
    let secret: Secret<Vec<u8>> = Secret::new(b"hunter2".to_vec());
    assert_eq!(secret.name(), None);
    assert_eq!(secret.expose(), b"hunter2");
    assert_eq!(format!("{secret:?}"), REDACTED);
    assert_eq!(format!("{secret}"), REDACTED);
    assert_eq!(secret.redacted(), "[REDACTED]");
}

#[test]
fn a_search_for_the_marker_s_opening_finds_a_named_secret_too() {
    assert_eq!(REDACTED, format!("{REDACTED_PREFIX}]"));
    assert_eq!(NAMED, format!("{REDACTED_PREFIX}:"));
    assert!(token().redacted().starts_with(REDACTED_PREFIX));
    assert!(REDACTED.starts_with(REDACTED_PREFIX));
}

#[test]
fn a_redaction_by_a_name_is_what_a_secret_of_that_name_shows() {
    assert_eq!(redaction(Some("DISCORD_TOKEN")), token().redacted());
    assert_eq!(redaction(None), REDACTED);
    assert_eq!(redaction(Some("")), "[REDACTED:]");
    assert_eq!(redaction(Some("a]b")), "[REDACTED:a]b]");
}

#[test]
fn a_secret_serialises_as_its_redaction() {
    assert_eq!(
        serde_json::to_string(&token()).unwrap(),
        "\"[REDACTED:DISCORD_TOKEN]\""
    );
    assert_eq!(
        serde_json::to_string(&Secret::<String>::new("hunter2")).unwrap(),
        "\"[REDACTED]\""
    );
    // The value is serialised only by a caller that wrote `expose`.
    assert_eq!(
        serde_json::to_string(token().expose()).unwrap(),
        "\"hunter2\""
    );
}

/// A value that says when it was zeroed, since memory that has been freed
/// cannot be looked at.
#[derive(Clone)]
struct Watched(Arc<AtomicBool>);

impl Zeroize for Watched {
    fn zeroize(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn a_value_is_zeroed_when_its_secret_is_dropped_and_not_before() {
    let zeroed = Arc::new(AtomicBool::new(false));
    let secret: Secret<Watched> = Secret::named("WATCHED", Watched(Arc::clone(&zeroed)));
    assert!(!secret.expose().0.load(Ordering::SeqCst));
    drop(secret);
    assert!(zeroed.load(Ordering::SeqCst));
}

#[test]
fn a_clone_is_zeroed_on_its_own_drop() {
    let zeroed = Arc::new(AtomicBool::new(false));
    let secret: Secret<Watched> = Secret::new(Watched(Arc::clone(&zeroed)));
    drop(secret.clone());
    assert!(zeroed.load(Ordering::SeqCst));
    assert_eq!(secret.name(), None);
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

#[test]
fn a_secret_expires_at_its_instant_and_from_then_on() {
    let minted = token().with_expires(at(3_600));
    assert_eq!(minted.expires(), Some(at(3_600)));
    assert!(!minted.expired_at(at(0)));
    assert!(!minted.expired_at(at(3_600) - jiff::SignedDuration::from_nanos(1)));
    assert!(minted.expired_at(at(3_600)));
    assert!(minted.expired_at(at(3_601)));
}

#[test]
fn a_secret_issued_for_no_time_never_expires() {
    assert_eq!(token().expires(), None);
    assert!(!token().expired_at(Timestamp::MIN));
    assert!(!token().expired_at(Timestamp::MAX));
}

#[test]
fn an_expiry_shows_nothing_more_and_keeps_the_name_and_the_value() {
    let minted = token().with_expires(at(3_600));
    assert_eq!(minted.name(), Some("DISCORD_TOKEN"));
    assert_eq!(minted.expose(), "hunter2");
    assert_eq!(format!("{minted:?}"), "[REDACTED:DISCORD_TOKEN]");
    assert_eq!(format!("{minted}"), "[REDACTED:DISCORD_TOKEN]");
    assert_eq!(
        serde_json::to_string(&minted).unwrap(),
        "\"[REDACTED:DISCORD_TOKEN]\""
    );
    assert_eq!(minted.clone().expires(), Some(at(3_600)));
}

#[test]
fn secrets_are_equal_by_their_expiry_too() {
    let minted = token().with_expires(at(3_600));
    assert_eq!(minted, token().with_expires(at(3_600)));
    assert_ne!(minted, token());
    assert_ne!(minted, token().with_expires(at(3_601)));
    assert_eq!(token().with_expires(at(1)).with_expires(at(3_600)), minted);
}

#[test]
fn a_stand_in_holds_a_value_that_is_no_credential_and_shows_its_name() {
    let stand_in = Secret::<String>::stand_in("FORGE_TOKEN");
    assert_eq!(stand_in, Secret::named("FORGE_TOKEN", "stand-in"));
    assert_eq!(stand_in.expose(), STAND_IN);
    assert_eq!(stand_in.to_string(), "[REDACTED:FORGE_TOKEN]");
    assert_eq!(format!("{stand_in:?}"), "[REDACTED:FORGE_TOKEN]");
    let bytes = Secret::<Vec<u8>>::stand_in("KEY");
    assert_eq!(bytes.expose().as_slice(), STAND_IN.as_bytes());
    // Every rule a credential is held to takes it: printable ASCII, no
    // white space, a Bearer token.
    assert!(STAND_IN.bytes().all(|byte| byte.is_ascii_graphic()));
    assert!(
        STAND_IN
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._~+/".contains(&byte))
    );
}

fn bound_token() -> Secret<String> {
    token().only_to(["api.example"]).unwrap()
}

#[test]
fn a_secret_is_bound_to_no_hosts_until_it_is_said() {
    for unbound in [
        token(),
        Secret::new("hunter2"),
        Secret::named_if(Some("DISCORD_TOKEN"), "hunter2"),
    ] {
        assert_eq!(unbound.bound(), None);
        assert_eq!(unbound.carried(), None);
        // It may go anywhere, a URL with no host among them.
        assert_eq!(unbound.misdirected(Some("evil.example"), false), None);
        assert_eq!(unbound.misdirected(None, false), None);
    }
}

#[test]
fn a_secret_bound_to_hosts_goes_to_them_alone() {
    let bound = bound_token();
    let hosts: Vec<String> = bound
        .bound()
        .unwrap()
        .hosts()
        .map(ToString::to_string)
        .collect();
    assert_eq!(hosts, ["api.example"]);
    assert!(!bound.bound().unwrap().takes_plain());
    assert_eq!(bound.misdirected(Some("API.example."), true), None);
    let refused = bound.misdirected(Some("evil.example"), true).unwrap();
    assert_eq!(refused.kind(), "unlisted");
    assert_eq!(refused.secret(), Some("DISCORD_TOKEN"));
    assert_eq!(refused.host(), Some("evil.example"));
    assert_eq!(
        bound
            .misdirected(Some("api.example"), false)
            .unwrap()
            .kind(),
        "plain"
    );
    assert_eq!(bound.misdirected(None, true).unwrap().kind(), "hostless");
    // It is the secret it was, shown as it was.
    assert_eq!(bound.expose(), "hunter2");
    assert_eq!(bound.name(), Some("DISCORD_TOKEN"));
    assert_eq!(bound.redacted(), "[REDACTED:DISCORD_TOKEN]");
}

#[test]
fn a_host_that_is_none_is_refused_where_the_secret_is_bound() {
    let refused = token()
        .only_to(["api.example", "*.api.example"])
        .unwrap_err();
    assert_eq!((refused.place(), refused.kind()), (2, "not_a_host"));
}

#[test]
fn a_secret_bound_again_is_narrowed_and_never_widened() {
    let wide = token().only_to(["a.example", "b.example"]).unwrap();
    let narrow = wide.clone().only_to(["b.example", "c.example"]).unwrap();
    assert_eq!(narrow.misdirected(Some("b.example"), true), None);
    for host in ["a.example", "c.example"] {
        assert!(narrow.misdirected(Some(host), true).is_some(), "{host}");
    }
    // Plain where both bindings take it, and not where the first did not.
    let plain = || Bound::new(["a.example"]).unwrap().over_plain();
    let twice = token().bound_to(plain()).bound_to(plain());
    assert_eq!(twice.misdirected(Some("a.example"), false), None);
    let once = wide.bound_to(plain());
    assert!(once.misdirected(Some("a.example"), false).is_some());
    assert_eq!(once.misdirected(Some("a.example"), true), None);
    assert!(once.misdirected(Some("b.example"), true).is_some());
}

#[test]
fn a_binding_stays_with_every_clone_and_counts_in_equality() {
    let bound = bound_token();
    assert_eq!(bound.clone(), bound);
    assert_eq!(bound.clone().bound(), bound.bound());
    assert_ne!(bound, token());
    assert_ne!(bound, token().only_to(["other.example"]).unwrap());
    assert_eq!(bound, token().only_to(["API.example."]).unwrap());
    let timed = bound.clone().with_expires(Timestamp::UNIX_EPOCH);
    assert_eq!(timed.bound(), bound.bound());
}

#[test]
fn what_is_made_from_a_secret_keeps_its_name_and_its_hosts() {
    let bound = bound_token().with_expires(Timestamp::UNIX_EPOCH);
    let made: Secret<Vec<u8>> = bound.derived(*b"signed");
    assert_eq!(made.expose(), b"signed");
    assert_eq!(made.name(), Some("DISCORD_TOKEN"));
    assert_eq!(made.bound(), bound.bound());
    assert_eq!(made.expires(), None);
    assert!(made.misdirected(Some("evil.example"), true).is_some());

    let plain: Secret<String> = Secret::<String>::new("hunter2").derived("aHVudGVyMg==");
    assert_eq!(plain, Secret::new("aHVudGVyMg=="));
    assert_eq!((plain.name(), plain.bound()), (None, None));
}

#[test]
fn a_bound_secret_is_carried_by_its_name_and_its_hosts() {
    let carried = bound_token().carried().unwrap();
    assert_eq!(carried.name(), Some("DISCORD_TOKEN"));
    assert_eq!(Some(carried.bound()), bound_token().bound());
    let unnamed: Secret<String> = Secret::new("hunter2");
    let carried = unnamed.only_to(["api.example"]).unwrap().carried().unwrap();
    assert_eq!(carried.name(), None);
}
