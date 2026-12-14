//! `secret`: a value held as a handle, which leaves only through expose.

use std::ptr;

use lunarlight_c::secret::{
    LunarlightSecret, lunarlight_secret_expose, lunarlight_secret_free, lunarlight_secret_name,
    lunarlight_secret_new, lunarlight_secret_redacted, lunarlight_secret_same,
    lunarlight_secret_with_expires,
};

use super::surface::{self, Owned, called};
use super::{NOT_UTF8, NOWHERE, declined, nowhere, said};

/// The secret whose value is `value`, named `name` where it has one.
fn made(value: &[u8], name: Option<&str>) -> Owned<LunarlightSecret> {
    let (name, name_len) = name.map_or((ptr::null(), 0), |name| (name.as_ptr(), name.len()));
    let made = called(|out, failure| {
        // SAFETY: the value and the name are lent for the call.
        unsafe { lunarlight_secret_new(value.as_ptr(), value.len(), name, name_len, out, failure) }
    });
    Owned::new(made.unwrap(), lunarlight_secret_free)
}

fn name(secret: &Owned<LunarlightSecret>) -> Option<String> {
    let named = called(|out, failure| lunarlight_secret_name(secret.lent(), out, failure));
    surface::text_or_none(named.unwrap())
}

fn redacted(secret: &Owned<LunarlightSecret>) -> String {
    let redacted = called(|out, failure| lunarlight_secret_redacted(secret.lent(), out, failure));
    surface::text(redacted.unwrap())
}

fn exposed(secret: &Owned<LunarlightSecret>) -> Vec<u8> {
    surface::bytes(
        called(|out, failure| lunarlight_secret_expose(secret.lent(), out, failure)).unwrap(),
    )
}

fn same(secret: &Owned<LunarlightSecret>, other: &Owned<LunarlightSecret>) -> bool {
    called(|out, failure| lunarlight_secret_same(secret.lent(), other.lent(), out, failure))
        .unwrap()
}

#[test]
fn a_secret_is_shown_as_its_redaction_and_leaves_only_through_expose() {
    let named = made(b"hunter2", Some("DATABASE"));
    assert_eq!(name(&named).as_deref(), Some("DATABASE"));
    assert_eq!(redacted(&named), "[REDACTED:DATABASE]");
    assert_eq!(exposed(&named), b"hunter2");
    let bytes = made(&[0, 0xff, 7], None);
    assert_eq!(name(&bytes), None);
    assert_eq!(redacted(&bytes), "[REDACTED]");
    assert_eq!(exposed(&bytes), [0, 0xff, 7]);
    let blank = made(b"", Some(""));
    assert_eq!(name(&blank).as_deref(), Some(""));
    assert_eq!(exposed(&blank), b"");
}

#[test]
fn two_secrets_are_the_same_where_their_names_and_values_are() {
    let one = made(b"hunter2", Some("A"));
    assert!(same(&one, &made(b"hunter2", Some("A"))));
    assert!(!same(&one, &made(b"hunter3", Some("A"))));
    assert!(!same(&one, &made(b"hunter2", Some("B"))));
    assert!(!same(&one, &made(b"hunter2", None)));
}

/// `secret`, which expires `expires` milliseconds after the Unix epoch.
fn expiring(secret: &Owned<LunarlightSecret>, expires: f64) -> Owned<LunarlightSecret> {
    let made =
        called(|out, failure| lunarlight_secret_with_expires(secret.lent(), expires, out, failure));
    Owned::new(made.unwrap(), lunarlight_secret_free)
}

#[test]
fn a_secret_that_carries_its_expiry_is_a_handle_of_its_own_and_shown_as_any() {
    let one = made(b"hunter2", Some("A"));
    let expiring = expiring(&one, 60_000.0);
    assert_eq!(exposed(&expiring), b"hunter2");
    assert_eq!(redacted(&expiring), "[REDACTED:A]");
    assert!(!same(&one, &expiring), "the expiry is a part of it");
    assert!(same(&expiring, &self::expiring(&one, 60_000.0)));
    assert!(!same(&expiring, &self::expiring(&one, 60_001.0)));
    assert_eq!(
        exposed(&one),
        b"hunter2",
        "the one it was made of is the host's"
    );
    let refused =
        called(|out, failure| lunarlight_secret_with_expires(None, 0.0, out, failure)).map(drop);
    assert_eq!(said(&declined(refused)), ("request", "the secret is null"));
}

#[test]
fn a_secret_that_is_not_there_is_refused_and_names_nothing() {
    let one = made(b"hunter2", None);
    for refused in [
        called(|out, failure| lunarlight_secret_name(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_secret_expose(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_secret_redacted(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_secret_same(None, one.lent(), out, failure)).map(drop),
    ] {
        assert_eq!(said(&declined(refused)), ("request", "the secret is null"));
    }
    let other = called(|out, failure| lunarlight_secret_same(one.lent(), None, out, failure));
    assert_eq!(
        said(&declined(other)),
        ("request", "the other secret is null")
    );
    let refused = nowhere(|failure| lunarlight_secret_expose(one.lent(), None, failure));
    assert_eq!(said(&refused), ("request", NOWHERE));
    let unnamed = called(|out, failure| {
        // SAFETY: the value and the name are lent for the call.
        unsafe {
            lunarlight_secret_new(
                b"x".as_ptr(),
                1,
                NOT_UTF8.as_ptr(),
                NOT_UTF8.len(),
                out,
                failure,
            )
        }
    });
    let refused = unnamed
        .map(|secret| lunarlight_secret_free(secret))
        .unwrap_err();
    assert_eq!(said(&refused), ("request", "the text is not UTF-8"));
    let lost = called(|out, failure| {
        // SAFETY: a null pointer with a length is what is tested: it is
        // refused, and never read.
        unsafe { lunarlight_secret_new(ptr::null(), 3, ptr::null(), 0, out, failure) }
    });
    let refused = lost
        .map(|secret| lunarlight_secret_free(secret))
        .unwrap_err();
    assert_eq!(
        said(&refused),
        ("request", "a pointer to bytes of a length above 0 is null")
    );
    lunarlight_secret_free(None);
}
