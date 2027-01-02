use std::fmt::{self, Write as _};

use lunarlight_secret::SecretText;

use super::*;

/// A writer that takes nothing, so what is written to it hands on its error.
struct Refusing;

impl fmt::Write for Refusing {
    fn write_str(&mut self, _: &str) -> fmt::Result {
        Err(fmt::Error)
    }
}

fn list(hosts: &[&str]) -> Hosts {
    Hosts::new(hosts).unwrap()
}

/// The place, the fault's name and the byte of the entry `Hosts` refuses.
fn refused<S: AsRef<str>>(entries: impl IntoIterator<Item = S>) -> (usize, &'static str, usize) {
    let refused = Hosts::new(entries).unwrap_err();
    (refused.place(), refused.reason().name(), refused.at())
}

fn admitted(hosts: &Hosts, url: &str) -> Result<(), InwardError> {
    hosts.admit(&Destination::of(&SecretText::plain(url)).unwrap())
}

#[test]
fn a_host_is_matched_by_the_name_a_resolver_is_asked_for() {
    let hosts = list(&["API.Example", "XN--BCHER-KVA.example", "cdn.example."]);
    assert_eq!(
        hosts.iter().collect::<Vec<_>>(),
        ["api.example", "cdn.example", "xn--bcher-kva.example"]
    );
    for url in [
        "https://api.example/x",
        "https://API.EXAMPLE/x",
        "https://api.example./x",
        "https://api.example:8443/x",
        "http://api.example/x",
        "https://bücher.example/",
        "https://xn--bcher-kva.example/",
        "https://cdn.example/",
        "https://cdn.example./",
    ] {
        assert_eq!(admitted(&hosts, url), Ok(()), "{url}");
    }
}

/// No wildcard, and no neighbour: only the name itself.
#[test]
fn a_host_beneath_above_or_beside_a_listed_one_is_refused_and_named() {
    let hosts = list(&["api.example"]);
    for (url, host) in [
        ("https://www.api.example/", "www.api.example"),
        ("https://example/", "example"),
        (
            "https://api.example.evil.example/",
            "api.example.evil.example",
        ),
        ("https://evilapi.example/", "evilapi.example"),
        ("https://192.88.99.10/", "192.88.99.10"),
    ] {
        assert_eq!(
            admitted(&hosts, url),
            Err(InwardError::Unlisted(host.to_owned())),
            "{url}"
        );
    }
    // A second dot after the name is an empty label, and names no host to
    // list.
    let past_the_root = SecretText::plain("https://api.example../");
    assert!(matches!(
        Destination::of(&past_the_root),
        Err(InwardError::Nameless)
    ));
}

/// A list writes an address as an address is written; a request may spell
/// it any way its URL reads it.
#[test]
fn an_address_is_matched_however_a_request_writes_it() {
    let hosts = list(&["192.88.99.10", "[2000::7]", "2000::8"]);
    assert_eq!(
        hosts.iter().collect::<Vec<_>>(),
        ["192.88.99.10", "[2000::7]", "[2000::8]"]
    );
    for url in [
        "https://192.88.99.10/",
        "https://3227017994/",
        "https://0xc0.88.99.10/",
        "https://192.88.25354/",
        "https://[2000:0::7]/",
        "https://[2000::8]/",
    ] {
        assert_eq!(admitted(&hosts, url), Ok(()), "{url}");
    }
    assert_eq!(
        admitted(&hosts, "https://[2000::9]/"),
        Err(InwardError::Unlisted("[2000::9]".to_owned()))
    );
}

#[test]
fn an_empty_list_lets_nothing_through() {
    let hosts = Hosts::new(Vec::<String>::new()).unwrap();
    assert_eq!(hosts, Hosts::default());
    assert_eq!(
        admitted(&hosts, "https://api.example/"),
        Err(InwardError::Unlisted("api.example".to_owned()))
    );
}

/// Read as a name, each says which byte of which entry is wrong.
#[test]
fn an_entry_that_is_not_a_host_on_its_own_is_refused_by_its_place() {
    for (entries, expected) in [
        (&["api.example", ""][..], (2, "empty", 0)),
        (&["https://api.example"], (1, "character", 5)),
        (
            &["api.example", "cdn.example", "api.example:443"],
            (3, "character", 11),
        ),
        (&["api.example/v1"], (1, "character", 11)),
        (&["ana:word@api.example"], (1, "character", 3)),
        (&["*.api.example"], (1, "character", 0)),
        (&["api.*"], (1, "character", 4)),
        (&[" api.example"], (1, "character", 0)),
        (&["[2000::7"], (1, "address", 0)),
        (&["2000::7]"], (1, "character", 4)),
        (&["api.example", "-api.example"], (2, "hyphen", 0)),
    ] {
        assert_eq!(refused(entries), expected, "{entries:?}");
    }
}

/// What a URL parser would also take, a list does not: an entry is written
/// by someone who means it, as the name a resolver is asked for.
#[test]
fn a_name_is_listed_only_as_dns_writes_it() {
    let long = "a".repeat(64);
    for (entry, name, at) in [
        ("bücher.example", "character", 1),
        ("a_b.example", "character", 1),
        ("a..b", "empty_label", 2),
        ("api.example..", "empty_label", 12),
        ("a-.example", "hyphen", 1),
        ("ＡＰＩ.example", "character", 0),
        (long.as_str(), "label_too_long", 63),
    ] {
        assert_eq!(refused(["api.example", entry]), (2, name, at), "{entry:?}");
    }
}

/// An A-label is taken as written, and the clients read it through UTS
/// #46: one that writes no name UTS #46 takes is a name no request
/// reaches.
#[test]
fn an_a_label_no_client_reaches_is_refused() {
    for entry in ["xn--a.example", "api.XN--A"] {
        assert_eq!(refused([entry]), (1, "unreached", 0), "{entry:?}");
    }
    assert!(Hosts::new(["xn--bcher-kva.example"]).is_ok());
}

#[test]
fn a_refused_entry_is_named_by_its_place_and_never_by_what_it_says() {
    let refused = Hosts::new(["api.example", "https://ana:word@api.example"]).unwrap_err();
    assert_eq!(refused.kind(), "not_a_host");
    assert_eq!(
        refused.reason(),
        EntryFault::Name(lunarlight_idna::host::Fault::Character)
    );
    assert_eq!(
        refused.to_string(),
        "host number 2 on the list is not a name or an address on its own: \
         the host name holds a character other than a letter, digit, \
         hyphen or dot, at byte 5"
    );
    assert!(write!(Refusing, "{refused}").is_err());
    let unreached = Hosts::new(["xn--a.example"]).unwrap_err();
    assert_eq!(
        unreached.to_string(),
        "host number 1 on the list is not a name or an address on its own: \
         the host has an A-label no client reaches, at byte 0"
    );
}

/// `127.1` is `127.0.0.1` to a URL parser, and may not be to whoever wrote
/// it, so a list holds addresses to the one spelling everyone reads alike.
#[test]
fn an_address_is_listed_only_as_an_address_is_written() {
    for entry in [
        "127.1",
        "0x7f000001",
        "0x7f.1",
        "0177.0.0.1",
        "127.000.0.1",
        "１２７.0.0.1",
        "127.0.0.1.",
        "3227017994",
        "0xc0.88.99.10",
        "api.0x7f",
        "[2000::00007]",
        "[fe80::1%1]",
    ] {
        assert_eq!(
            refused(["api.example", entry]),
            (2, "address", 0),
            "{entry:?}"
        );
    }
    let refused = Hosts::new(["127.1"]).unwrap_err();
    assert_eq!(refused.reason(), EntryFault::Address);
    assert_eq!(
        refused.to_string(),
        "host number 1 on the list is not a name or an address on its own: \
         the host is not written as an address is, at byte 0"
    );
    assert_eq!(
        lunarlight_said::Says::said(&refused).json(),
        r#"{"id":"egress.listed.host","arguments":{"place":1,"fault":{"id":"said.joined.at_byte","arguments":{"what":{"id":"egress.entry.address","arguments":{}},"at":0}}}}"#
    );
}

/// The list holds `127.0.0.1`; a request to `127.1` goes there, and is
/// judged as going there.
#[test]
fn a_request_to_an_odd_spelling_is_judged_as_the_address() {
    let hosts = list(&["127.0.0.1"]);
    for url in ["http://127.1/", "http://0x7f000001/", "http://2130706433/"] {
        assert_eq!(admitted(&hosts, url), Ok(()), "{url}");
        assert!(hosts.lists(url.trim_start_matches("http://").trim_end_matches('/')));
    }
}

#[test]
fn a_host_is_looked_up_on_the_list_by_the_same_rule() {
    let hosts = list(&[
        "api.example",
        "192.88.99.10",
        "xn--bcher-kva.example",
        "[2001:db8::1]",
    ]);
    for listed in [
        "2001:db8::1",
        "[2001:DB8:0::1]",
        "api.example",
        "API.example.",
        "192.88.99.10",
        "0xc058630a",
        "bücher.example",
        "BÜCHER.example.",
    ] {
        assert!(hosts.lists(listed), "{listed}");
    }
    for unlisted in ["www.api.example", "*.example", "", "api.example:443"] {
        assert!(!hosts.lists(unlisted), "{unlisted}");
    }
}

#[test]
fn a_host_listed_twice_is_held_once() {
    let hosts = list(&["api.example", "API.EXAMPLE."]);
    assert_eq!(hosts.iter().collect::<Vec<_>>(), ["api.example"]);
}

#[test]
fn a_host_with_more_labels_than_its_list_takes_says_so() {
    let refused = crate::OneLabel::new(["db", "api.example"]).unwrap_err();
    assert_eq!(refused.kind(), "not_a_host");
    assert_eq!(
        refused.to_string(),
        "host number 2 on the list: the host is not a name of one label, at byte 3"
    );
    assert_eq!(
        lunarlight_said::Says::said(&refused).json(),
        r#"{"id":"egress.listed.labels","arguments":{"place":2,"fault":{"id":"said.joined.at_byte","arguments":{"what":{"id":"egress.entry.labels","arguments":{}},"at":3}}}}"#
    );
}
