//! `secret`: a value held as a handle, which leaves only through expose.

use std::ptr;

use lunarlight_c::secret::{
    LunarlightSecret, lunarlight_secret_bound, lunarlight_secret_bound_to,
    lunarlight_secret_expose, lunarlight_secret_free, lunarlight_secret_host,
    lunarlight_secret_hosts, lunarlight_secret_name, lunarlight_secret_new,
    lunarlight_secret_redacted, lunarlight_secret_same, lunarlight_secret_with_expires_ms,
};

use super::surface::{self, Failure, Owned, called};
use super::{NOT_UTF8, NOWHERE, answered, declined, nowhere, said};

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

/// `secret`, which expires `milliseconds` after the Unix epoch.
fn expiring(secret: &Owned<LunarlightSecret>, milliseconds: i64) -> Owned<LunarlightSecret> {
    let made = called(|out, failure| {
        lunarlight_secret_with_expires_ms(secret.lent(), milliseconds, out, failure)
    });
    Owned::new(made.unwrap(), lunarlight_secret_free)
}

#[test]
fn a_secret_that_carries_its_expiry_is_a_handle_of_its_own_and_shown_as_any() {
    let one = made(b"hunter2", Some("A"));
    let expiring = expiring(&one, 60_000);
    assert_eq!(exposed(&expiring), b"hunter2");
    assert_eq!(redacted(&expiring), "[REDACTED:A]");
    assert!(!same(&one, &expiring), "the expiry is a part of it");
    assert!(same(&expiring, &self::expiring(&one, 60_000)));
    assert!(!same(&expiring, &self::expiring(&one, 60_001)));
    assert_eq!(
        exposed(&one),
        b"hunter2",
        "the one it was made of is the host's"
    );
    let refused =
        called(|out, failure| lunarlight_secret_with_expires_ms(None, 0, out, failure)).map(drop);
    assert_eq!(said(&declined(refused)), ("request", "the secret is null"));
    for past in [-377_705_023_201_001, 253_402_207_201_000] {
        let refused = called(|out, failure| {
            lunarlight_secret_with_expires_ms(one.lent(), past, out, failure)
        });
        assert_eq!(declined(refused.map(drop)).kind, "request");
    }
}

/// The hosts `secret` is bound to, as JSON, where it is bound to any.
fn hosts_of(secret: &Owned<LunarlightSecret>) -> Option<String> {
    let bound = called(|out, failure| lunarlight_secret_bound(secret.lent(), out, failure));
    surface::text_or_none(bound.unwrap())
}

/// `secret`, bound to the hosts the JSON list `hosts` writes.
fn bound(
    secret: &Owned<LunarlightSecret>,
    hosts: &[u8],
) -> Result<Owned<LunarlightSecret>, Failure> {
    let made = called(|out, failure| {
        // SAFETY: the list is lent for the call.
        unsafe {
            lunarlight_secret_bound_to(
                secret.lent(),
                hosts.as_ptr(),
                hosts.len(),
                false,
                out,
                failure,
            )
        }
    });
    made.map(|made| Owned::new(made, lunarlight_secret_free))
}

#[test]
fn a_secret_that_is_bound_to_hosts_is_a_handle_of_its_own_and_shown_as_any() {
    let one = made(b"hunter2", Some("A"));
    let here = bound(&one, br#"["api.example"]"#).unwrap();
    assert_eq!(exposed(&here), b"hunter2");
    assert_eq!(redacted(&here), "[REDACTED:A]");
    assert_eq!(hosts_of(&one), None);
    assert_eq!(
        hosts_of(&here).as_deref(),
        Some(r#"{"hosts":["api.example"],"plain":false}"#)
    );
    assert!(!same(&one, &here), "its hosts are a part of it");
    assert!(same(&here, &bound(&one, br#"["API.example."]"#).unwrap()));
    let refused = bound(&one, br#"["https://u:hunter3@api.example"]"#).map(drop);
    let refused = declined(refused);
    assert_eq!(refused.kind, "not_a_host");
    assert!(!refused.message.contains("hunter3"), "{}", refused.message);
    let unread = bound(&one, NOT_UTF8).map(drop);
    assert_eq!(
        said(&declined(unread)),
        ("request", "the text is not UTF-8")
    );
}

#[test]
fn a_secret_that_is_not_there_is_refused_and_names_nothing() {
    let one = made(b"hunter2", None);
    for refused in [
        called(|out, failure| lunarlight_secret_name(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_secret_bound(None, out, failure)).map(drop),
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

/// What the JSON list `written` says of the hosts a secret is bound to.
fn hosts(written: &str) -> Result<String, Failure> {
    answered(|out, failure| {
        // SAFETY: the list is lent for the call.
        unsafe { lunarlight_secret_hosts(written.as_ptr(), written.len(), out, failure) }
    })
}

/// The host the bytes `written` name, in the form it is matched in.
fn host(written: &[u8]) -> Result<Option<String>, Failure> {
    let read = called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_secret_host(written.as_ptr(), written.len(), out, failure) }
    });
    read.map(surface::text_or_none)
}

#[test]
fn the_hosts_a_secret_is_bound_to_are_read_as_the_bridge_reads_them() {
    assert_eq!(
        hosts(r#"["cdn.example.", "API.example", "api.example", "[2001:db8:0::7]"]"#).unwrap(),
        r#"["api.example","cdn.example","[2001:db8::7]"]"#
    );
    assert_eq!(hosts("[]").unwrap(), "[]");
    let refused = declined(hosts(
        r#"["api.example", "https://user:hunter2@api.example"]"#,
    ));
    assert_eq!(refused.kind, "not_a_host");
    assert_eq!(
        serde_json::Value::Object(refused.detail),
        serde_json::json!({ "place": 2, "reason": "character", "at": 5 })
    );
    assert!(!refused.message.contains("hunter2"), "{}", refused.message);
    assert!(
        refused.message.starts_with("host number 2 "),
        "{}",
        refused.message
    );
    assert_eq!(declined(hosts("{}")).kind, "request");
    assert_eq!(declined(hosts("")).kind, "request");
}

#[test]
fn the_host_of_a_request_is_read_or_is_none() {
    assert_eq!(
        host(b"API.Example.").unwrap().as_deref(),
        Some("api.example")
    );
    assert_eq!(
        host(b"[2001:DB8:0::7]").unwrap().as_deref(),
        Some("[2001:db8::7]")
    );
    for unread in [&b""[..], b"api.example:443", b"a..b", b"xn--a.example"] {
        assert_eq!(host(unread).unwrap(), None);
    }
    assert_eq!(
        said(&declined(host(NOT_UTF8))),
        ("request", "the text is not UTF-8")
    );
}

#[test]
fn a_reading_of_hosts_with_nowhere_to_answer_is_refused() {
    let lost = nowhere(|failure| {
        // SAFETY: the list is lent for the call.
        unsafe { lunarlight_secret_hosts(b"[]".as_ptr(), 2, None, failure) }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
    let lost = nowhere(|failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_secret_host(b"a".as_ptr(), 1, None, failure) }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
    let null = called(|out, failure| {
        // SAFETY: a null pointer with a length is what is tested: it is
        // refused, and never read.
        unsafe { lunarlight_secret_hosts(ptr::null(), 2, out, failure) }
    });
    assert_eq!(
        said(&declined(null.map(surface::text))),
        ("request", "a pointer to bytes of a length above 0 is null")
    );
}
