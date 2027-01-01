use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_rand::Undrawn;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::testing::{run, shared, written};

/// What seals here, its nonces drawn from `seed`.
fn sealer(seed: u64) -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(seed))
}

fn seal<'k>(keys: &'k CookieKeys, purpose: &'static str, bound: &str) -> Seal<'k> {
    Seal {
        keys,
        purpose,
        bound: bound.to_owned(),
        what: "test's cookie",
    }
}

fn record(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

const HOUR: Duration = Duration::from_hours(1);

fn sealed(seal: &Seal<'_>, text: &str) -> Result<SetCookie, SignInRefusal> {
    run(seal.cookie(&sealer(1), &Jar::fixed("__Host-test"), &record(text), HOUR))
}

fn opened(seal: &Seal<'_>, value: &Secret<String>) -> Option<String> {
    let opened = run(seal.opened(&sealer(2), value));
    opened.map(|record| record.expose().clone())
}

#[test]
fn a_cookie_opens_as_what_was_sealed_and_shows_none_of_it() {
    let keys = CookieKeys::new(shared(1)).unwrap();
    let seal = seal(&keys, "a", "b");
    let cookie = sealed(&seal, "a person's name").unwrap();
    assert!(written(&cookie).ends_with("; Max-Age=3600; Path=/; Secure; HttpOnly; SameSite=Lax"));
    let bytes = decode_base64url(cookie.value().expose()).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("person"));
    assert_eq!(opened(&seal, cookie.value()).unwrap(), "a person's name");
}

#[test]
fn a_cookie_opens_for_its_own_purpose_its_own_binding_and_its_own_key_alone() {
    let keys = CookieKeys::new(shared(1)).unwrap();
    let cookie = sealed(&seal(&keys, "a", "b"), "x").unwrap();
    let value = cookie.value();
    assert!(opened(&seal(&keys, "a", "b"), value).is_some());
    assert_eq!(opened(&seal(&keys, "c", "b"), value), None);
    assert_eq!(opened(&seal(&keys, "a", "c"), value), None);
    let other = CookieKeys::new(shared(2)).unwrap();
    assert_eq!(opened(&seal(&other, "a", "b"), value), None);
}

#[test]
fn a_cookie_whose_any_byte_was_changed_opens_as_nothing() {
    let keys = CookieKeys::new(shared(1)).unwrap();
    let seal = seal(&keys, "a", "b");
    let cookie = sealed(&seal, "x").unwrap();
    let bytes = decode_base64url(cookie.value().expose()).unwrap();
    for at in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        let changed = Secret::new(encode_base64url(&changed));
        assert_eq!(opened(&seal, &changed), None, "byte {at}");
    }
    for value in ["", "x", "not base64url!", &encode_base64url(&bytes[..20])] {
        assert_eq!(opened(&seal, &record(value)), None, "{value}");
    }
}

#[test]
fn a_key_that_was_replaced_opens_what_it_sealed_while_it_is_named() {
    let before = CookieKeys::new(shared(1)).unwrap();
    let old = sealed(&seal(&before, "a", "b"), "x").unwrap();
    let both = CookieKeys::new(shared(3)).unwrap();
    let both = both.sealed_before(shared(2)).unwrap();
    let both = both.sealed_before(shared(1)).unwrap();
    assert_eq!(opened(&seal(&both, "a", "b"), old.value()).unwrap(), "x");
    // What is sealed from then on is sealed under the new one.
    let new = sealed(&seal(&both, "a", "b"), "y").unwrap();
    assert_eq!(opened(&seal(&before, "a", "b"), new.value()), None);
    // And once the old one is named no more, what it sealed is nothing.
    let after = CookieKeys::new(shared(3)).unwrap();
    assert_eq!(opened(&seal(&after, "a", "b"), old.value()), None);
    assert_eq!(opened(&seal(&after, "a", "b"), new.value()).unwrap(), "y");
}

#[test]
fn a_cookie_sealed_in_the_earlier_form_is_none() {
    // `x` sealed under the key of ones for `a`, bound to `b`, by Node's
    // OpenSSL.
    let earlier = "AAECAwQFBgcICQoLKB8w1R0DESb81d3sLJRH25Y";
    let bytes = decode_base64url(earlier).unwrap();
    let sealing = Sealing::new("a", b"b");
    let held = run(sealer(1).open_earlier(&shared(1), sealing, &bytes)).unwrap();
    assert_eq!(held.expose().as_slice(), b"x");
    let keys = CookieKeys::new(shared(1)).unwrap();
    assert_eq!(opened(&seal(&keys, "a", "b"), &record(earlier)), None);
}

#[test]
fn a_key_too_short_to_seal_under_is_refused_wherever_it_is_named() {
    let short = || SharedKey::new(Secret::new(vec![7; 31])).unwrap();
    let refused = SignInRefusal::Setting { what: KEY };
    assert_eq!(CookieKeys::new(short()).unwrap_err(), refused);
    let keys = CookieKeys::new(shared(1)).unwrap();
    assert_eq!(keys.sealed_before(short()).unwrap_err(), refused);
}

#[test]
fn a_cookie_is_as_long_as_a_browser_keeps_and_no_longer() {
    let keys = CookieKeys::new(shared(1)).unwrap();
    let seal = seal(&keys, "a", "b");
    let named = |name: &str, length: usize| {
        let (jar, text) = (
            Jar::named(name, "test").unwrap(),
            record(&"x".repeat(length)),
        );
        run(seal.cookie(&sealer(1), &jar, &text, HOUR))
    };
    let mut longest = 0;
    // A name of each length, as base64 grows by more than a byte at a time.
    for name in ["__Host-a", "__Host-ab", "__Host-abc", "__Host-abcd"] {
        let fits = (2_900..3_100).take_while(|length| named(name, *length).is_ok());
        let most = fits.last().unwrap();
        let cookie = named(name, most).unwrap();
        longest = longest.max(written(&cookie).len());
        assert_eq!(opened(&seal, cookie.value()).unwrap().len(), most);
        let what = "test's cookie";
        let over = named(name, most + 1).unwrap_err();
        assert_eq!(over, SignInRefusal::Overfull { what });
    }
    assert_eq!(longest, MOST_BYTES);
}

#[test]
fn a_value_longer_than_any_cookie_is_not_opened() {
    let keys = CookieKeys::new(shared(1)).unwrap();
    let seal = seal(&keys, "a", "b");
    // Sealed, 44 bytes more, and in base64 a third longer.
    let value = |plain: usize| {
        let sealing = Sealing::new("a", b"b");
        let plain = "x".repeat(plain);
        let sealed = run(sealer(1).seal(&shared(1), sealing, plain.as_bytes())).unwrap();
        record(&encode_base64url(&sealed))
    };
    let (most, over) = (value(3_028), value(3_029));
    assert_eq!(most.expose().len(), MOST_BYTES);
    assert!(opened(&seal, &most).is_some());
    assert_eq!(opened(&seal, &over), None);
}

#[test]
fn nothing_is_sealed_where_the_host_has_no_random_bytes() {
    let keys = CookieKeys::new(shared(1)).unwrap();
    let (seal, jar) = (seal(&keys, "a", "b"), Jar::fixed("__Host-test"));
    let sealer = RustCrypto::new(Undrawn);
    let refused = run(seal.cookie(&sealer, &jar, &record("x"), HOUR));
    assert_eq!(refused.unwrap_err(), SignInRefusal::Unrandom);
}

#[test]
fn the_keys_show_how_many_there_were_and_none_of_them() {
    let keys = CookieKeys::new(shared(1)).unwrap();
    let keys = keys.sealed_before(shared(2)).unwrap();
    assert_eq!(format!("{keys:?}"), "CookieKeys { older: 1, .. }");
}
