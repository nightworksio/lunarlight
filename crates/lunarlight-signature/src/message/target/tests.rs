use super::*;

fn read(uri: &str) -> Option<(String, String, &str, Option<&str>, String)> {
    Target::read(uri).map(|target| {
        let whole = target.uri();
        (
            target.scheme,
            target.authority,
            target.path,
            target.query,
            whole,
        )
    })
}

#[test]
fn a_target_is_split_into_what_rfc_9421_derives() {
    assert_eq!(
        read("https://Example.com:443/foo?param=Value&Pet=dog"),
        Some((
            "https".to_owned(),
            "example.com".to_owned(),
            "/foo",
            Some("param=Value&Pet=dog"),
            "https://example.com/foo?param=Value&Pet=dog".to_owned()
        ))
    );
    assert_eq!(
        read("HTTP://www.example.com:8080/path/to?a=1#frag"),
        Some((
            "http".to_owned(),
            "www.example.com:8080".to_owned(),
            "/path/to",
            Some("a=1"),
            "http://www.example.com:8080/path/to?a=1".to_owned()
        ))
    );
}

#[test]
fn an_empty_path_is_a_slash_and_an_absent_query_is_none() {
    assert_eq!(
        read("https://example.com"),
        Some((
            "https".to_owned(),
            "example.com".to_owned(),
            "/",
            None,
            "https://example.com/".to_owned()
        ))
    );
    assert_eq!(
        read("https://example.com?"),
        Some((
            "https".to_owned(),
            "example.com".to_owned(),
            "/",
            Some(""),
            "https://example.com/?".to_owned()
        ))
    );
    assert_eq!(
        read("https://example.com#top").map(|parts| parts.4),
        Some("https://example.com/".to_owned())
    );
    // What follows the first `#` is the fragment, a `?` in it too.
    assert_eq!(
        read("https://example.com#top?x=1").map(|parts| parts.4),
        Some("https://example.com/".to_owned())
    );
}

#[test]
fn the_path_and_query_are_kept_as_they_were_sent() {
    assert_eq!(
        read("https://example.com/a/../b%2F/c d?x=%41&y=Z").map(|parts| (parts.2, parts.3)),
        Some(("/a/../b%2F/c d", Some("x=%41&y=Z")))
    );
}

#[test]
fn only_the_scheme_s_own_port_or_an_empty_one_is_left_out() {
    for (uri, authority) in [
        ("http://example.com:80/", "example.com"),
        ("http://example.com:443/", "example.com:443"),
        ("https://example.com:80/", "example.com:80"),
        ("https://example.com:/", "example.com"),
        ("wss://example.com:443/", "example.com:443"),
        ("https://[2001:DB8::1]:443/", "[2001:db8::1]"),
        ("https://[2001:db8::1]/", "[2001:db8::1]"),
        ("https://[2001:db8::1]:8443/", "[2001:db8::1]:8443"),
    ] {
        assert_eq!(
            read(uri).map(|parts| parts.1),
            Some(authority.to_owned()),
            "{uri}"
        );
    }
}

#[test]
fn what_is_no_absolute_uri_with_a_host_is_not_read() {
    for uri in [
        "",
        "/foo",
        "example.com/foo",
        "mailto:a@b",
        "https:/example.com",
        "https://user:pass@example.com/",
        "https://@example.com/",
        "https:///path",
        "https://:443/",
        "https://example.com:44a/",
        "1https://example.com/",
        "ht_tp://example.com/",
        "://example.com/",
        "a/b://example.com/",
        "a?b://example.com/",
    ] {
        assert_eq!(read(uri), None, "{uri}");
    }
    assert!(read("a+b-c.d://example.com/").is_some());
}
