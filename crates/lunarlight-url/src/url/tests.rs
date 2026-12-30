use std::collections::HashSet;

use super::*;

fn url(input: &str) -> Url {
    Url::parse(input).unwrap()
}

#[test]
fn each_part_is_a_slice_of_the_text() {
    let url = url("https://user:pass@example.com:8080/a/b?c=d#e");
    assert_eq!(
        url.expose_href(),
        "https://user:pass@example.com:8080/a/b?c=d#e"
    );
    assert_eq!(url.scheme(), "https");
    assert!(url.is_special());
    assert_eq!(url.host(), Some(Host::Domain("example.com")));
    assert_eq!(url.host_str(), Some("example.com"));
    assert_eq!(url.port(), Some(8080));
    assert_eq!(url.port_or_known_default(), Some(8080));
    assert_eq!(url.path(), "/a/b");
    assert_eq!(
        url.path_segments().map(Iterator::collect::<Vec<_>>),
        Some(vec!["a", "b"])
    );
    assert_eq!(url.query(), Some("c=d"));
    assert_eq!(url.fragment(), Some("e"));
    let login = url.userinfo().unwrap();
    assert_eq!(login.expose_username(), "user");
    assert_eq!(login.expose_password(), Some("pass"));
    assert!(login.has_password());
}

#[test]
fn every_position_bounds_its_part() {
    let url = url("https://user:pass@example.com:8080/a/b?c=d#e");
    let between = |from: Position, to: Position| url.expose_slice(from..to);
    assert_eq!(
        between(Position::BeforeScheme, Position::AfterScheme),
        Some("https")
    );
    assert_eq!(
        between(Position::BeforeUsername, Position::AfterUsername),
        Some("user")
    );
    assert_eq!(
        between(Position::BeforePassword, Position::AfterPassword),
        Some("pass")
    );
    assert_eq!(
        between(Position::BeforeHost, Position::AfterHost),
        Some("example.com")
    );
    assert_eq!(
        between(Position::BeforePort, Position::AfterPort),
        Some("8080")
    );
    assert_eq!(
        between(Position::BeforePath, Position::AfterPath),
        Some("/a/b")
    );
    assert_eq!(
        between(Position::BeforeQuery, Position::AfterQuery),
        Some("c=d")
    );
    assert_eq!(
        between(Position::BeforeFragment, Position::AfterFragment),
        Some("e")
    );
    assert_eq!(url.expose_slice(..), Some(url.expose_href()));
    assert_eq!(
        url.expose_slice(Position::AfterPath..=Position::BeforeQuery),
        Some("?")
    );
    assert_eq!(
        url.expose_slice(Position::AfterPath..Position::BeforePath),
        None
    );
}

#[test]
fn an_absent_part_is_empty_where_the_one_before_it_ends() {
    let url = url("mailto:someone@example.com");
    assert!(url.has_opaque_path());
    assert_eq!(url.path_segments().map(|_| ()), None);
    assert_eq!(url.host(), None);
    assert_eq!(url.host_str(), None);
    assert_eq!(url.userinfo(), None);
    assert_eq!(url.query(), None);
    assert_eq!(url.fragment(), None);
    assert_eq!(url.port_or_known_default(), None);
    for (position, at) in [
        (Position::BeforeUsername, 7),
        (Position::AfterPassword, 7),
        (Position::BeforeHost, 7),
        (Position::AfterPort, 7),
        (Position::BeforePath, 7),
        (Position::AfterPath, 26),
        (Position::BeforeQuery, 26),
        (Position::AfterQuery, 26),
        (Position::BeforeFragment, 26),
    ] {
        assert_eq!(url.position(position), at, "{position:?}");
    }
    let bare = self::url("http://h");
    assert_eq!(bare.port_or_known_default(), Some(80));
    assert_eq!(
        bare.slice(Position::BeforePort..Position::AfterPort),
        Some("")
    );
    assert_eq!(bare.slice(Position::BeforeQuery..), Some(""));
    let query = self::url("http://h/?q");
    assert_eq!(
        query.position(Position::AfterQuery),
        query.expose_href().len()
    );
    assert_eq!(query.fragment(), None);
    let empty = self::url("http://h/?#");
    assert_eq!((empty.query(), empty.fragment()), (Some(""), Some("")));
}

#[test]
fn a_path_that_would_read_as_a_host_keeps_a_dot_before_it() {
    let url = url("web+demo:/.//not-a-host/");
    assert_eq!(url.expose_href(), "web+demo:/.//not-a-host/");
    assert_eq!(url.path(), "//not-a-host/");
    assert_eq!(
        url.expose_slice(Position::AfterPort..Position::BeforePath),
        Some("/.")
    );
    assert_eq!(
        url.join("x").unwrap().expose_href(),
        "web+demo:/.//not-a-host/x"
    );
}

#[test]
fn a_login_is_shown_by_nothing_but_what_exposes_it() {
    let url = url("https://user:pass@example.com/a");
    assert_eq!(url.to_string(), "https://[REDACTED]@example.com/a");
    assert_eq!(
        format!("{url:?}"),
        "Url(\"https://[REDACTED]@example.com/a\")"
    );
    let login = url.userinfo().unwrap();
    assert_eq!(format!("{login:?} {login}"), "[REDACTED] [REDACTED]");
    assert_eq!(url.slice(..), None);
    assert_eq!(url.slice(..Position::AfterScheme), Some("https"));
    assert_eq!(
        url.slice(Position::BeforeUsername..Position::AfterUsername),
        None
    );
    assert_eq!(
        url.slice(Position::BeforePassword..Position::AfterPassword),
        None
    );
    assert_eq!(url.slice(Position::AfterPassword..), Some("@example.com/a"));
    assert_eq!(url.slice(..Position::BeforeUsername), Some("https://"));
    for alone in ["https://token@example.com/", "https://:token@example.com/"] {
        let url = self::url(alone);
        assert_eq!(
            url.to_string(),
            "https://[REDACTED]@example.com/",
            "{alone}"
        );
        assert!(!format!("{url:?}").contains("token"));
    }
    let token = self::url("https://token@example.com/");
    assert_eq!(
        token.userinfo().map(|login| login.has_password()),
        Some(false)
    );
    let plain = self::url("https://example.com/");
    assert_eq!(plain.to_string(), "https://example.com/");
    let queried = self::url("https://example.com/a?token=given#top");
    assert_eq!(
        format!("{queried} {queried:?}"),
        "https://example.com/a?[REDACTED] Url(\"https://example.com/a?[REDACTED]\")"
    );
    assert_eq!(queried.query(), Some("token=given"));
    assert_eq!(plain.slice(..), Some("https://example.com/"));
}

#[test]
fn a_url_is_joined_against_its_base() {
    let base = url("https://user:pass@example.com:8080/a/b?q#f");
    for (input, joined) in [
        ("c", "https://user:pass@example.com:8080/a/c"),
        ("../c", "https://user:pass@example.com:8080/c"),
        ("/c", "https://user:pass@example.com:8080/c"),
        ("?r", "https://user:pass@example.com:8080/a/b?r"),
        ("#g", "https://user:pass@example.com:8080/a/b?q#g"),
        ("", "https://user:pass@example.com:8080/a/b?q"),
        ("//other/c", "https://other/c"),
        ("http://other", "http://other/"),
    ] {
        assert_eq!(base.join(input).unwrap().expose_href(), joined, "{input}");
    }
    let file = url("file:///C:/a/b");
    assert_eq!(file.join("/c").unwrap().expose_href(), "file:///C:/c");
    assert_eq!(file.join("..").unwrap().expose_href(), "file:///C:/");
    assert_eq!(url("sc://h/a").join("b").unwrap().expose_href(), "sc://h/b");
    assert_eq!(url("data:x").join("#y").unwrap().expose_href(), "data:x#y");
    assert_eq!(url("data:x").join("y"), Err(Error::NoBase));
}

#[test]
fn a_host_is_read_as_a_domain_an_address_or_opaque() {
    assert_eq!(
        url("http://127.1/").host(),
        Some(Host::Ipv4(Ipv4Addr::LOCALHOST))
    );
    assert_eq!(
        url("http://[::1]/").host(),
        Some(Host::Ipv6(Ipv6Addr::LOCALHOST))
    );
    assert_eq!(url("http://[::1]/").host_str(), Some("[::1]"));
    assert_eq!(url("sc://H%41/").host(), Some(Host::Opaque("H%41")));
    assert_eq!(url("file:///x").host(), Some(Host::Empty));
    assert_eq!(url("file://localhost/x").host(), Some(Host::Empty));
    assert_eq!(url("sc:/x").host(), None);
}

#[test]
fn only_a_special_scheme_is_special_and_only_a_path_after_no_slash_is_opaque() {
    assert!(url("file:///x").is_special() && !url("file:///x").has_opaque_path());
    assert!(!url("sc://h/x").is_special() && !url("sc:/x").has_opaque_path());
    assert!(!url("mailto:x").is_special() && url("mailto:x").has_opaque_path());
}

#[test]
fn a_url_is_compared_and_hashed_by_its_text() {
    let one: Url = "HTTP://Example.com:80".parse().unwrap();
    let other = url("http://example.com/");
    assert_eq!(one, other);
    assert_ne!(one, url("http://example.com/x"));
    let hashed = |value: &dyn Fn(&mut std::hash::DefaultHasher)| {
        let mut state = std::hash::DefaultHasher::new();
        value(&mut state);
        state.finish()
    };
    assert_eq!(
        hashed(&|state| one.hash(state)),
        hashed(&|state| "http://example.com/".hash(state))
    );
    let set: HashSet<Url> = [one, other].into_iter().collect();
    assert_eq!(set.len(), 1);
    assert_eq!("".parse::<Url>(), Err(Error::NoBase));
}

#[test]
fn an_origin_is_a_tuple_or_opaque() {
    let origin = |input: &str| url(input).origin().to_string();
    assert_eq!(
        origin("https://u:p@example.com:8443/a?b"),
        "https://example.com:8443"
    );
    assert_eq!(origin("http://example.com:80/"), "http://example.com");
    assert_eq!(origin("ws://[::1]:1/"), "ws://[::1]:1");
    assert_eq!(
        origin("blob:https://example.com/uuid"),
        "https://example.com"
    );
    assert_eq!(origin("blob:ftp://example.com/"), "null");
    assert_eq!(origin("blob:x"), "null");
    assert_eq!(origin("file:///x"), "null");
    assert_eq!(origin("data:,x"), "null");
    let a = url("https://example.com/a").origin();
    assert!(a.is_tuple() && a.same_origin(&url("https://example.com/b").origin()));
    assert!(!a.same_origin(&url("https://example.com:1/").origin()));
    assert!(!a.same_origin(&url("http://example.com/").origin()));
    assert!(!a.same_origin(&url("https://other.example/").origin()));
    let opaque = url("data:,x").origin();
    assert!(!opaque.is_tuple() && !opaque.same_origin(&opaque) && !a.same_origin(&opaque));
}

#[test]
fn a_text_with_a_login_is_held_as_a_secret_and_one_without_as_it_is() {
    let held = |input: &str| matches!(url(input).serialization, Text::Login(_));
    assert!(held("https://user@example.com/"));
    assert!(held("https://:pa55@example.com/"));
    assert!(held("https://user:pa55@example.com/"));
    assert!(!held("https://example.com/?user:pa55@"));
    assert!(!held("mailto:user@example.com"));
    // A login taken off by a join leaves a text held as it is.
    let joined = url("https://user:pa55@example.com/").join("//example.org/");
    assert!(!matches!(joined.unwrap().serialization, Text::Login(_)));
    assert_eq!(
        url("https://user:pa55@example.com/").expose_href(),
        "https://user:pa55@example.com/"
    );
}
