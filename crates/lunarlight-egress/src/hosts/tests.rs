use lunarlight_secret::SecretText;

use super::*;

fn list(hosts: &[&str]) -> Hosts {
    Hosts::new(hosts).unwrap()
}

fn admitted(hosts: &Hosts, url: &str) -> Result<(), Inward> {
    hosts.admit(&Destination::of(&SecretText::plain(url)).unwrap())
}

#[test]
fn a_host_is_matched_by_the_name_a_resolver_is_asked_for() {
    let hosts = list(&["API.Example", "bücher.example", "cdn.example."]);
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
        ("https://api.example../", "api.example."),
        ("https://192.88.99.10/", "192.88.99.10"),
    ] {
        assert_eq!(
            admitted(&hosts, url),
            Err(Inward::Unlisted(host.to_owned())),
            "{url}"
        );
    }
}

#[test]
fn an_address_is_matched_however_it_is_written() {
    let hosts = list(&["0xc0.88.99.10", "[2000::7]", "2000::8"]);
    assert_eq!(
        hosts.iter().collect::<Vec<_>>(),
        ["192.88.99.10", "[2000::7]", "[2000::8]"]
    );
    for url in [
        "https://192.88.99.10/",
        "https://3227017994/",
        "https://[2000:0::7]/",
        "https://[2000::8]/",
    ] {
        assert_eq!(admitted(&hosts, url), Ok(()), "{url}");
    }
    assert_eq!(
        admitted(&hosts, "https://[2000::9]/"),
        Err(Inward::Unlisted("[2000::9]".to_owned()))
    );
}

#[test]
fn an_empty_list_lets_nothing_through() {
    let hosts = Hosts::new(Vec::<String>::new()).unwrap();
    assert_eq!(hosts, Hosts::default());
    assert_eq!(
        admitted(&hosts, "https://api.example/"),
        Err(Inward::Unlisted("api.example".to_owned()))
    );
}

#[test]
fn an_entry_that_is_not_a_host_on_its_own_is_refused_by_its_place() {
    for (entries, place) in [
        (&["api.example", ""][..], 2),
        (&["https://api.example"], 1),
        (&["api.example", "cdn.example", "api.example:443"], 3),
        (&["api.example/v1"], 1),
        (&["ana:word@api.example"], 1),
        (&["*.api.example"], 1),
        (&["api.*"], 1),
        (&[" api.example"], 1),
        (&["[2000::7"], 1),
        (&["2000::7]"], 1),
    ] {
        assert_eq!(Hosts::new(entries), Err(NotAHost { place }), "{entries:?}");
    }
}

#[test]
fn a_refused_entry_is_named_by_its_place_and_never_by_what_it_says() {
    let refused = Hosts::new(["api.example", "https://ana:word@api.example"]).unwrap_err();
    assert_eq!(refused.kind(), "not_a_host");
    assert_eq!(
        refused.to_string(),
        "host number 2 on the list is not a name or an address on its own"
    );
}

#[test]
fn a_host_is_looked_up_on_the_list_by_the_same_rule() {
    let hosts = list(&["api.example", "192.88.99.10"]);
    for listed in ["api.example", "API.example.", "192.88.99.10", "0xc058630a"] {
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
