use core::net::IpAddr;

use lunarlight_ip::Range;
use lunarlight_secret::SecretText;

use super::{Client, END_TO_END, Forwarding, HOP_BY_HOP, client, end_to_end};
use crate::Headers;

const PROXY: &str = "10.80.96.3";

fn ip(text: &str) -> IpAddr {
    text.parse()
        .unwrap_or_else(|_| unreachable!("{text} is an address"))
}

fn trusted(ranges: &[&str]) -> Vec<Range> {
    ranges
        .iter()
        .map(|range| Range::read(range).unwrap())
        .collect()
}

/// The client of a request from `peer` whose proxies write
/// `X-Forwarded-For` as `values`, the one `PROXY` trusted.
fn listed(peer: &str, values: &[&str]) -> IpAddr {
    let headers = Headers::received(values.iter().map(|value| ("X-Forwarded-For", *value)));
    client(
        ip(peer),
        &headers,
        Forwarding::XForwardedFor,
        &trusted(&[format!("{PROXY}/32").as_str()]),
    )
    .address()
}

/// The client of a request from `peer` whose proxies write `Forwarded` as
/// `values`, those of `10.0.0.0/8` trusted.
fn forwarded(peer: &str, values: &[&str]) -> Client {
    let headers = Headers::received(values.iter().map(|value| ("Forwarded", *value)));
    client(
        ip(peer),
        &headers,
        Forwarding::Forwarded,
        &trusted(&["10.0.0.0/8"]),
    )
}

#[test]
fn the_client_is_whoever_connected_where_that_is_not_a_trusted_proxy() {
    assert_eq!(listed("192.168.1.20", &["1.2.3.4"]), ip("192.168.1.20"));
    assert_eq!(
        forwarded("192.168.1.20", &["for=1.2.3.4"]).address(),
        ip("192.168.1.20")
    );
    let nobody = client(
        ip(PROXY),
        &Headers::received([("X-Forwarded-For", "1.2.3.4")]),
        Forwarding::XForwardedFor,
        &[],
    );
    assert_eq!(nobody.address(), ip(PROXY));
}

#[test]
fn a_trusted_proxy_is_believed_for_the_rightmost_entry_it_sent() {
    assert_eq!(
        listed(PROXY, &["6.6.6.6, 192.168.1.20"]),
        ip("192.168.1.20")
    );
    assert_eq!(
        listed(PROXY, &["6.6.6.6", "192.168.1.21 , "]),
        ip("192.168.1.21")
    );
    assert_eq!(listed(PROXY, &["[fe80::1]:51000"]), ip("fe80::1"));
    assert_eq!(listed(PROXY, &["[fe80::1]"]), ip("fe80::1"));
    assert_eq!(listed(PROXY, &["fe80::1"]), ip("fe80::1"));
    assert_eq!(listed(PROXY, &["192.168.1.20:443"]), ip("192.168.1.20"));
}

#[test]
fn the_walk_goes_on_through_every_trusted_proxy() {
    let walked = |peer: &str, value: &str| {
        let headers = Headers::received([("X-Forwarded-For", value)]);
        let trusted = trusted(&["10.0.0.0/8", "2001:db8::/32"]);
        client(ip(peer), &headers, Forwarding::XForwardedFor, &trusted).address()
    };
    assert_eq!(
        walked("10.0.0.1", "6.6.6.6, 192.0.2.7, 10.0.0.3, 10.0.0.2"),
        ip("192.0.2.7")
    );
    assert_eq!(
        walked("10.0.0.1", "192.0.2.7, 2001:db8::5"),
        ip("192.0.2.7")
    );
    // Where every entry is a trusted proxy, the leftmost is the client.
    assert_eq!(walked("10.0.0.1", "10.0.0.9, 10.0.0.2"), ip("10.0.0.9"));
}

#[test]
fn an_entry_naming_nobody_readable_stops_the_walk_at_the_hop_before_it() {
    for value in [
        "",
        " , ",
        "unknown",
        "1.2.3",
        "010.0.0.1",
        "fe80::1%eth0",
        "[::1",
        "1.2.3.4:",
        "1.2.3.4:123456",
        "1.2.3.4:_x",
    ] {
        assert_eq!(listed(PROXY, &[value]), ip(PROXY), "{value:?}");
    }
    assert_eq!(listed(PROXY, &[]), ip(PROXY));
    assert_eq!(listed(PROXY, &["192.0.2.7, unknown"]), ip(PROXY));
    let headers = Headers::received([("X-Forwarded-For", "6.6.6.6, junk, 10.0.0.2")]);
    let walked = client(
        ip("10.0.0.1"),
        &headers,
        Forwarding::XForwardedFor,
        &trusted(&["10.0.0.0/8"]),
    );
    assert_eq!(walked.address(), ip("10.0.0.2"));
}

#[test]
fn an_address_mapped_into_ipv6_is_read_as_itself() {
    assert_eq!(
        listed("::ffff:10.80.96.3", &["192.168.1.20"]),
        ip("192.168.1.20")
    );
    assert_eq!(
        listed("::ffff:192.168.1.9", &["1.2.3.4"]),
        ip("192.168.1.9")
    );
    assert_eq!(listed(PROXY, &["::ffff:192.168.1.20"]), ip("192.168.1.20"));
}

#[test]
fn only_the_header_the_caller_names_is_read() {
    let headers = Headers::received([
        ("Forwarded", "for=6.6.6.6"),
        ("X-Forwarded-For", "192.0.2.7"),
    ]);
    let trusted = trusted(&["10.0.0.0/8"]);
    let by = |forwarding| client(ip("10.0.0.1"), &headers, forwarding, &trusted).address();
    assert_eq!(by(Forwarding::XForwardedFor), ip("192.0.2.7"));
    assert_eq!(by(Forwarding::Forwarded), ip("6.6.6.6"));
    assert_eq!(Forwarding::Forwarded.name(), "Forwarded");
    assert_eq!(Forwarding::XForwardedFor.name(), "X-Forwarded-For");
}

#[test]
fn a_forwarded_element_names_its_client_with_the_scheme_and_host_it_asked_for() {
    let named = forwarded(
        "10.0.0.1",
        &[r#"for=192.0.2.60;proto=HTTPS;host="api.example:8443";by=203.0.113.43"#],
    );
    assert_eq!(named.address(), ip("192.0.2.60"));
    assert_eq!(named.proto(), Some("https"));
    assert_eq!(named.host(), Some("api.example:8443"));
    let quoted = forwarded(
        "10.0.0.1",
        &[r#"For="[2001:db8:cafe::17]:4711";Host="[::1]""#],
    );
    assert_eq!(quoted.address(), ip("2001:db8:cafe::17"));
    assert_eq!(quoted.host(), Some("[::1]"));
    assert_eq!(quoted.proto(), None);
    assert_eq!(
        forwarded("10.0.0.1", &[r#"for="192.0.2.43:_port""#]).address(),
        ip("192.0.2.43")
    );
    assert_eq!(
        forwarded("10.0.0.1", &["for=192.0.2.43;"]).address(),
        ip("192.0.2.43")
    );
    assert_eq!(
        forwarded("10.0.0.1", &[";;for=192.0.2.43"]).address(),
        ip("192.0.2.43")
    );
    assert_eq!(
        forwarded("10.0.0.1", &[r#"for="\192.0.2.43""#]).address(),
        ip("192.0.2.43")
    );
}

#[test]
fn forwarded_elements_are_walked_as_a_list_across_fields() {
    let walked = forwarded(
        "10.0.0.1",
        &[
            "for=6.6.6.6, for=192.0.2.7;proto=http",
            "for=10.0.0.2;proto=https",
        ],
    );
    assert_eq!(walked.address(), ip("192.0.2.7"));
    assert_eq!(walked.proto(), Some("http"));
    let trusted_last = forwarded("10.0.0.1", &["for=10.0.0.9;host=a.example, for=10.0.0.2"]);
    assert_eq!(trusted_last.address(), ip("10.0.0.9"));
    assert_eq!(trusted_last.host(), Some("a.example"));
    assert_eq!(
        forwarded("10.0.0.1", &[" , for=192.0.2.7 ,, "]).address(),
        ip("192.0.2.7")
    );
}

#[test]
fn a_forwarded_element_that_cannot_be_read_stops_the_walk() {
    for value in [
        "for=unknown",
        "for=_hidden",
        r#"for="_hidden:80""#,
        "for=2001:db8::1",
        r#"for="2001:db8::1""#,
        r#"for="[192.0.2.1]""#,
        "for=192.0.2.43:80",
        r#"for="192.0.2.43:""#,
        r#"for="192.0.2.43:123456""#,
        r#"for="[::1]x""#,
        "proto=https",
        "for=192.0.2.43;for=192.0.2.44",
        "for=192.0.2.43;FOR=192.0.2.44",
        "for=192.0.2.43;proto=1http",
        "for=192.0.2.43;proto=",
        "for=192.0.2.43;host=a/b",
        "for=192.0.2.43;host=a.example:80",
        r#"for=192.0.2.43;host="a.example:x""#,
        r#"for=192.0.2.43;host="[::1""#,
        r#"for=192.0.2.43;host="[1.2.3.4]""#,
        "for=192.0.2.43 ;proto=http",
        "for =192.0.2.43",
        "for",
        r#"for="192.0.2.43"#,
        r#"for="192.0.2.43"x"#,
        "=192.0.2.43",
    ] {
        assert_eq!(
            forwarded("10.0.0.1", &[value]).address(),
            ip("10.0.0.1"),
            "{value:?}"
        );
    }
}

#[test]
fn what_follows_an_element_that_cannot_be_read_is_read_as_it_was_written() {
    assert_eq!(
        forwarded("10.0.0.1", &["for=junk, for=192.0.2.7"]).address(),
        ip("192.0.2.7")
    );
    assert_eq!(
        forwarded("10.0.0.1", &[r#"for="a,b", for=192.0.2.7"#]).address(),
        ip("192.0.2.7")
    );
    assert_eq!(
        forwarded("10.0.0.1", &[r#"for="a\",b", for=192.0.2.7"#]).address(),
        ip("192.0.2.7")
    );
    // A quoted string left open runs to the end of its field, and so hides
    // the element a proxy appended in the same field.
    assert_eq!(
        forwarded("10.0.0.1", &[r#"for="6.6.6.6, for=192.0.2.7"#]).address(),
        ip("10.0.0.1")
    );
    assert_eq!(
        forwarded("10.0.0.1", &[r#"for="6.6.6.6"#, "for=192.0.2.7"]).address(),
        ip("192.0.2.7")
    );
}

#[test]
fn the_headers_of_one_connection_are_dropped() {
    let headers = Headers::received([
        ("Host", "a.example"),
        ("Connection", "keep-alive, X-Hop , , Not A Token"),
        ("connection", "close"),
        ("Keep-Alive", "timeout=5"),
        ("x-hop", "1"),
        ("Close", "named"),
        ("Proxy-Connection", "keep-alive"),
        ("TE", "trailers"),
        ("Upgrade", "websocket"),
        ("Transfer-Encoding", "chunked"),
        ("Proxy-Authorization", "Basic secret"),
        ("Proxy-Authenticate", "Basic"),
        ("Trailer", "Expires"),
        ("Accept", "*/*"),
    ]);
    let kept = end_to_end(&headers);
    let names: Vec<&str> = kept.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Host", "Accept"]);
    assert_eq!(HOP_BY_HOP.len(), 9);
}

#[test]
fn what_the_server_behind_decides_by_is_passed_on_whatever_connection_lists() {
    let mut sent = vec![(
        "Connection".to_owned(),
        END_TO_END.join(", ").to_uppercase(),
    )];
    sent.extend(
        END_TO_END
            .iter()
            .map(|name| ((*name).to_owned(), "1".to_owned())),
    );
    sent.push(("X-Hop".to_owned(), "1".to_owned()));
    sent.push(("Connection".to_owned(), "x-hop".to_owned()));
    let kept = end_to_end(&Headers::received(sent));
    let names: Vec<&str> = kept.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, END_TO_END);
    assert!(
        END_TO_END
            .iter()
            .all(|name| !HOP_BY_HOP.contains(name) && *name == name.to_ascii_lowercase())
    );
}

#[test]
fn a_refused_header_stays_refused_past_a_proxy() {
    let mut headers = Headers::new();
    headers.add("Bad Name", SecretText::plain("x"));
    let refused = headers.unsendable();
    assert!(refused.is_some());
    assert_eq!(end_to_end(&headers).unsendable(), refused);
}
