use std::fmt::{self, Write as _};

use lunarlight_secret::Secret;

use super::*;

/// A writer that takes nothing, so what is written to it hands on its error.
struct Refusing;

impl fmt::Write for Refusing {
    fn write_str(&mut self, _: &str) -> fmt::Result {
        Err(fmt::Error)
    }
}

fn list(origins: &[&str]) -> Origins {
    Origins::new(origins).unwrap()
}

/// The place, the fault's name and the byte of the entry `Origins` refuses.
fn refused<S: AsRef<str>>(entries: impl IntoIterator<Item = S>) -> (usize, &'static str, usize) {
    let refused = Origins::new(entries).unwrap_err();
    (refused.place(), refused.reason().name(), refused.at())
}

#[test]
fn an_origin_is_matched_in_the_form_the_url_parser_settles() {
    let origins = list(&[
        "HTTPS://CDN.Example",
        "https://cdn.example:443/",
        "http://xn--bcher-kva.example:8080",
        "https://[2000:0::7]",
    ]);
    assert_eq!(
        origins.iter().collect::<Vec<_>>(),
        [
            "http://xn--bcher-kva.example:8080",
            "https://[2000::7]",
            "https://cdn.example"
        ]
    );
    for url in [
        "https://cdn.example/a/b?c#d",
        "https://CDN.EXAMPLE:443/",
        "https://cdn.example",
        "http://bücher.example:8080/x",
        "http://xn--bcher-kva.example:8080/",
        "https://[2000::7]/x",
    ] {
        assert!(origins.lists(url), "{url}");
    }
}

/// Another scheme, port or host is another origin, the same name with a
/// trailing dot included.
#[test]
fn an_origin_beside_a_listed_one_is_not_listed() {
    let origins = list(&["https://cdn.example"]);
    for url in [
        "http://cdn.example/",
        "https://cdn.example:8443/",
        "https://eu.cdn.example/",
        "https://example/",
        "https://cdn.example./",
        "ftp://cdn.example/",
        "cdn.example",
        "",
    ] {
        assert!(!origins.lists(url), "{url}");
    }
}

#[test]
fn an_entry_that_is_not_an_origin_on_its_own_is_refused_by_its_place() {
    for entry in [
        "",
        "cdn.example",
        "ftp://cdn.example",
        "file:///etc/passwd",
        "mailto:ana@cdn.example",
        "https://ana@cdn.example",
        "https://ana:word@cdn.example",
        "https://:word@cdn.example",
        "https://@cdn.example",
        "https://cdn.example/x",
        "https://cdn.example?x",
        "https://cdn.example?",
        "https://cdn.example#x",
        "https://cdn.example/#",
        "https://cdn.example/*",
        "https://cdn.example\\x",
        "https://cdn.example:99999",
        // A bracket that no address opens closes none: the host ends at
        // the port's colon, and the port is no number.
        "https://cdn.example:1]",
        "https:cdn.example",
        "https:/cdn.example",
        " https://cdn.example",
    ] {
        assert_eq!(
            refused(["https://api.example", entry]),
            (2, "not_an_origin", 0),
            "{entry:?}"
        );
    }
}

/// What a URL parser would also take as a host, a list does not: an origin
/// is written by someone who means it, with the name a resolver is asked
/// for. The fault is the host name's, at its byte of the entry.
#[test]
fn an_origin_s_host_is_listed_only_as_dns_writes_it() {
    for (entry, name, at) in [
        ("https://", "empty", 8),
        ("https:///cdn.example", "empty", 8),
        ("https://bücher.example", "character", 9),
        ("https://a_b.example", "character", 9),
        ("http://a..b:8080", "empty_label", 9),
        ("https://cdn.example..", "empty_label", 20),
        ("https://-cdn.example", "hyphen", 8),
        ("https://ＣＤＮ.example", "character", 8),
        ("https://%63dn.example", "character", 8),
        ("https://cdn.ex\tample", "character", 14),
        ("https://*.cdn.example", "character", 8),
        ("https://[2000::7", "address", 8),
        ("https://127.1", "address", 8),
        ("http://0x7f000001:8080", "address", 7),
        ("https://[2000::00007]", "address", 8),
        ("https://xn--a.example", "unreached", 8),
    ] {
        assert_eq!(
            refused(["https://api.example", entry]),
            (2, name, at),
            "{entry:?}"
        );
    }
}

/// A request's host is read as its URL reads it, so a name in another
/// script reaches the origin listed in its A-labels.
#[test]
fn an_origin_listed_in_a_labels_is_reached_in_any_script() {
    let origins = list(&["https://xn--bcher-kva.example", "http://[2000::7]:8080"]);
    for url in [
        "https://bücher.example/",
        "https://BÜCHER.example/x",
        "https://xn--bcher-kva.example",
        "http://[2000:0:0::7]:8080/",
    ] {
        assert!(origins.lists(url), "{url}");
    }
}

/// A request to `127.1` reaches `127.0.0.1`, and so the listed origin of
/// `127.0.0.1`.
#[test]
fn a_request_to_an_odd_spelling_of_a_listed_address_is_listed() {
    let origins = list(&["http://127.0.0.1:8080", "https://[2000::7]"]);
    for url in [
        "http://127.1:8080/",
        "http://0x7f000001:8080/x",
        "https://[2000:0::7]/",
    ] {
        assert!(origins.lists(url), "{url}");
    }
}

#[test]
fn a_refused_entry_is_named_by_its_place_and_never_shown() {
    let refused = Origins::new(["https://ana:hunter2@cdn.example"]).unwrap_err();
    assert_eq!(refused.kind(), "not_an_origin");
    assert_eq!(refused.reason(), EntryFault::Origin);
    assert_eq!(
        refused.to_string(),
        "origin number 1 on the list is not a scheme and a host, \
         with any port, on their own"
    );
    assert_eq!(
        lunarlight_said::Says::said(&refused).json(),
        r#"{"id":"egress.listed.origin","arguments":{"place":1}}"#
    );
    assert!(write!(Refusing, "{refused}").is_err());
    let named = Origins::new(["https://a_b.example"]).unwrap_err();
    assert_eq!(
        named.to_string(),
        "origin number 1 on the list is not a scheme and a host, \
         with any port, on their own: the host name holds a character \
         other than a letter, digit, hyphen or dot, at byte 9"
    );
    assert_eq!(
        lunarlight_said::Says::said(&named).id(),
        "egress.listed.origin_host"
    );
}

#[test]
fn a_request_follows_one_redirect_unless_the_origins_say_otherwise() {
    let origins = list(&["https://cdn.example"]);
    assert_eq!(origins.most(), 1);
    let more = origins.clone().redirects(3);
    assert_eq!(more.most(), 3);
    assert!(more.iter().eq(origins.iter()));
}

#[test]
fn an_empty_list_lists_nothing() {
    let origins = Origins::new(Vec::<&str>::new()).unwrap();
    assert_eq!(origins.iter().count(), 0);
    assert!(!origins.lists("https://cdn.example/"));
}

/// A redirect may lead back to where the request began, or to a listed
/// origin, and nowhere else.
#[test]
fn a_redirect_leads_to_its_own_origin_or_a_listed_one() {
    let origins = list(&["https://cdn.example"]);
    let own = "https://api.example";
    let lead = |url: &str| origins.lead(own, &SecretText::plain(url));
    assert!(lead("https://api.example/x"));
    assert!(lead("https://cdn.example/y"));
    assert!(!lead("https://other.example/"));
    assert!(!lead("http://api.example/"));
    assert!(!lead("not a url"));
    let hidden = SecretText::plain("https://cdn.example").and_secret(Secret::new("/signed"));
    assert!(origins.lead(own, &hidden));
    assert!(!origins.lead("", &SecretText::plain("https://api.example/")));
}
