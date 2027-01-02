use std::net::IpAddr;

use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_secret::{Secret, SecretText};

use super::*;
use crate::resolver::ResolverError;

/// HTTPS's tunnels, for whoever asks.
fn https() -> Tunnels {
    Tunnels::https(Admits::Anyone)
}

/// What HTTPS's tunnels make of `head`.
fn read(head: &str) -> Result<Option<Tunnel>, TunnelError> {
    https().read(head.as_bytes())
}

/// The refusal of a secret bound to another host.
fn misdirected() -> InwardError {
    let key: Secret<String> = Secret::named("API_KEY", "tok-4f9a");
    let key = key.only_to(["api.example"]).unwrap();
    InwardError::Misdirected(key.misdirected(Some("evil.example"), true).unwrap())
}

/// The value of the field `name` of `tunnel`'s head, where it has one.
fn field_of(tunnel: &Tunnel, name: &str) -> Option<String> {
    tunnel
        .headers()
        .get(name)
        .map(|value| value.expose().to_string())
}

/// The kind `head` is refused for.
fn refused(head: &str) -> &'static str {
    read(head).unwrap_err().kind()
}

#[test]
fn a_tunnel_to_a_hosts_port_443_is_read_with_where_its_head_ends() {
    let head = "CONNECT api.out-there:443 HTTP/1.1\r\nHost: api.out-there:443\r\n\r\n";
    let tunnel = read(head).unwrap().unwrap();
    assert_eq!(tunnel.dial(), &Dial::plain("api.out-there", 443).unwrap());
    assert_eq!(tunnel.head(), head.len());
    assert_eq!(
        field_of(&tunnel, "host").as_deref(),
        Some("api.out-there:443")
    );
    let hello = [head.as_bytes(), b"\x16\x03\x01 hello"].concat();
    let tunnel = https().read(&hello).unwrap().unwrap();
    assert_eq!(tunnel.head(), head.len(), "what follows is the tunnel's");
}

#[test]
fn a_tunnel_is_read_as_its_target_writes_its_host() {
    for (head, host) in [
        (
            "CONNECT API.Out-There:443 HTTP/1.0\r\n\r\n",
            "API.Out-There",
        ),
        ("CONNECT 192.88.99.10:443 HTTP/1.0\r\n\r\n", "192.88.99.10"),
        ("CONNECT [2000::7]:443 HTTP/1.0\r\n\r\n", "2000::7"),
        (
            "CONNECT api.out-there:0443 HTTP/1.0\r\n\r\n",
            "api.out-there",
        ),
    ] {
        let tunnel = read(head).unwrap().unwrap();
        assert_eq!(tunnel.dial().host(), host, "{head:?}");
        assert_eq!(tunnel.dial().port(), 443, "{head:?}");
        assert!(
            !tunnel.dial().opens_secured(),
            "what it carries is TLS of its own"
        );
    }
}

#[test]
fn the_empty_lines_before_a_request_are_passed_over_and_counted_in_its_head() {
    let head = "\r\n\r\nCONNECT api.out-there:443 HTTP/1.0\r\n\r\n";
    assert_eq!(read(head).unwrap().unwrap().head(), head.len());
}

#[test]
fn a_head_not_ended_yet_asks_for_more() {
    for part in [
        "",
        "\r\n",
        "\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.1",
        "CONNECT api.out-there:443 HTTP/1.1\r\nHost: api.out-there\r\n",
        "CONNECT api.out-there:443 HTTP/1.1\r\nHost: api.out-there\r\n\r",
        "GET / HTTP/1.1\r\n",
    ] {
        assert_eq!(read(part), Ok(None), "{part:?}");
    }
}

#[test]
fn a_head_longer_than_allowed_is_refused_whether_or_not_it_ended() {
    let head = "CONNECT api.out-there:443 HTTP/1.0\r\n\r\n";
    let fits = https().within(head.len());
    assert!(fits.read(head.as_bytes()).unwrap().is_some());
    let short = https().within(head.len() - 1);
    assert_eq!(short.read(head.as_bytes()), Err(TunnelError::TooLong));
    let unended = &head.as_bytes()[..head.len() - 1];
    assert_eq!(short.read(unended), Err(TunnelError::TooLong));
    let waiting = &head.as_bytes()[..head.len() - 2];
    assert_eq!(short.read(waiting), Ok(None));
    let filling = [b'a'; Tunnels::MOST_HEAD];
    assert_eq!(https().read(&filling), Err(TunnelError::TooLong));
    assert_eq!(https().read(&filling[1..]), Ok(None));
    assert_eq!(https().most(), 8 * 1024);
    assert_eq!(short.most(), head.len() - 1);
}

#[test]
fn a_head_is_read_to_no_more_than_the_most_allowed() {
    assert_eq!(Tunnels::MOST_ALLOWED, 64 * 1024);
    for most in [Tunnels::MOST_ALLOWED, Tunnels::MOST_ALLOWED + 1, usize::MAX] {
        let tunnels = https().within(most);
        assert_eq!(tunnels.most(), Tunnels::MOST_ALLOWED, "{most}");
    }
    let filling = vec![b'a'; Tunnels::MOST_ALLOWED];
    let tunnels = https().within(usize::MAX);
    assert_eq!(tunnels.read(&filling), Err(TunnelError::TooLong));
    assert_eq!(tunnels.read(&filling[1..]), Ok(None));
}

#[test]
fn a_head_that_is_no_http_1_request_is_refused() {
    for head in [
        "CONNECT api.out-there:443 HTTP/1.1 extra\r\n\r\n",
        "CONNECT  api.out-there:443 HTTP/1.1\r\n\r\n",
        "CONNECT api.out-there:443\r\n\r\n",
        "CONNECT api.out-there:443 SPDY/3\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.10\r\n\r\n",
        "CONNECT api.out-there:443 http/1.1\r\n\r\n",
        "CONN(ECT api.out-there:443 HTTP/1.1\r\n\r\n",
        "CONNECT api.out-there:443\u{7f} HTTP/1.1\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.1\nHost: api.out-there\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.1\r\nHost: api.out-there\rX: y\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.1\r\nHost : api.out-there\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.1\r\nHost: api.out-there\r\n folded\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.1\r\nno colon\r\n\r\n",
        "CONNECT api.out-there:443 HTTP/1.1\r\n: no name\r\n\r\n",
        "\n\r\n\r\n",
    ] {
        assert_eq!(read(head).err(), Some(TunnelError::Head), "{head:?}");
    }
    let unread = b"CONNECT api.out-there:443 HTTP/1.0\r\nX: \xff\r\n\r\n";
    assert_eq!(https().read(unread), Err(TunnelError::Head));
}

#[test]
fn a_fields_value_is_read_without_the_space_around_it() {
    let head = "CONNECT api.out-there:443 HTTP/1.0\r\nX-Note:\t a b \t\r\nX-Empty:\r\n\r\n";
    let tunnel = read(head).unwrap().unwrap();
    assert_eq!(field_of(&tunnel, "x-note").as_deref(), Some("a b"));
    assert_eq!(field_of(&tunnel, "x-empty").as_deref(), Some(""));
}

#[test]
fn a_field_is_shown_where_the_tunnels_say_so() {
    let head = "CONNECT api.out-there:443 HTTP/1.0\r\nX-Note: a\r\nDate: b\r\n\r\n";
    let shown = |tunnels: &Tunnels| {
        let tunnel = tunnels.read(head.as_bytes()).unwrap().unwrap();
        tunnel.headers().to_string()
    };
    assert_eq!(shown(&https()), "X-Note: [REDACTED]\nDate: b");
    let named = ShownHeaders::NONE.with("X-Note").unwrap();
    let named = https().showing(named);
    assert_eq!(shown(&named), "X-Note: a\nDate: [REDACTED]");
}

#[test]
fn another_version_or_method_is_refused_by_its_own_kind() {
    assert_eq!(
        refused("CONNECT api.out-there:443 HTTP/2.0\r\n\r\n"),
        "version"
    );
    assert_eq!(
        refused("CONNECT api.out-there:443 HTTP/0.9\r\n\r\n"),
        "version"
    );
    for head in [
        "GET https://api.out-there/ HTTP/1.1\r\nHost: api.out-there\r\n\r\n",
        "GET /health HTTP/1.1\r\nHost: proxy\r\n\r\n",
        "connect api.out-there:443 HTTP/1.1\r\nHost: api.out-there\r\n\r\n",
        "POST api.out-there:443 HTTP/1.1\r\nHost: api.out-there\r\n\r\n",
    ] {
        assert_eq!(refused(head), "method", "{head:?}");
    }
}

#[test]
fn a_target_that_is_not_a_host_and_a_port_alone_is_refused() {
    for (target, kind) in [
        ("api.out-there", "port"),
        ("api.out-there:", "port"),
        ("api.out-there:0", "port"),
        ("api.out-there:65536", "port"),
        ("api.out-there:443:443", "port"),
        ("api.out-there:https", "port"),
        ("*", "port"),
        ("/", "target"),
        ("https://api.out-there:443", "target"),
        ("api.out-there:443/", "target"),
        ("api.out-there:443?", "target"),
        ("api.out-there:443#", "target"),
        (":443", "target"),
        ("[::1:443", "target"),
        ("a_b.out-there:443", "host"),
        ("127.1:443", "host"),
        ("[api.out-there]:443", "host"),
        ("user@api.out-there:443", "addressed"),
        ("user:pass@api.out-there:443", "addressed"),
        ("@api.out-there:443", "addressed"),
    ] {
        let head = format!("CONNECT {target} HTTP/1.0\r\n\r\n");
        assert_eq!(refused(&head), kind, "{target}");
    }
}

#[test]
fn http_1_1_names_its_host_once_and_1_0_at_most_once() {
    let target = "CONNECT api.out-there:443";
    for head in [
        format!("{target} HTTP/1.1\r\n\r\n"),
        format!("{target} HTTP/1.1\r\nHost: a.out-there\r\nHost: a.out-there\r\n\r\n"),
        format!("{target} HTTP/1.0\r\nHost: a.out-there\r\nhost: a.out-there\r\n\r\n"),
        format!("{target} HTTP/1.1\r\nHost:\r\n\r\n"),
        format!("{target} HTTP/1.1\r\nHost: a.out-there:x\r\n\r\n"),
    ] {
        assert_eq!(refused(&head), "host_header", "{head:?}");
    }
    for head in [
        format!("{target} HTTP/1.0\r\n\r\n"),
        format!("{target} HTTP/1.0\r\nHost: api.out-there\r\n\r\n"),
        format!("{target} HTTP/1.1\r\nhost: api.out-there:443\r\n\r\n"),
        format!("{target} HTTP/1.9\r\nHOST: [2000::7]\r\n\r\n"),
    ] {
        assert!(read(&head).unwrap().is_some(), "{head:?}");
    }
}

#[test]
fn a_host_may_be_left_out_where_the_caller_says_and_is_still_no_more_than_one() {
    let target = "CONNECT api.out-there:443";
    let read = |head: String| https().without_host().read(head.as_bytes());
    for head in [
        format!("{target} HTTP/1.1\r\n\r\n"),
        format!("{target} HTTP/1.1\r\nHost: a.out-there\r\n\r\n"),
        format!("{target} HTTP/1.0\r\n\r\n"),
    ] {
        let tunnel = read(head).unwrap().unwrap();
        assert_eq!(tunnel.dial().host(), "api.out-there");
    }
    for head in [
        format!("{target} HTTP/1.1\r\nHost: a.out-there\r\nHost: a.out-there\r\n\r\n"),
        format!("{target} HTTP/1.1\r\nHost:\r\n\r\n"),
    ] {
        assert_eq!(read(head).unwrap_err(), TunnelError::HostHeader);
    }
    // The limits beside it stay as they were.
    let tunnels = Tunnels::to([25], Admits::Anyone).within(99).without_host();
    assert_eq!(tunnels.ports().collect::<Vec<_>>(), [25]);
    assert_eq!(tunnels.most(), 99);
}

#[test]
fn a_connect_that_says_it_carries_content_is_refused() {
    for field in [
        "Content-Length: 0",
        "content-length: 5",
        "Transfer-Encoding: chunked",
    ] {
        let head = format!("CONNECT api.out-there:443 HTTP/1.0\r\n{field}\r\n\r\n");
        assert_eq!(refused(&head), "content", "{field}");
    }
}

/// The refusal of `port` at `api.out-there`, which is not one allowed.
fn unlisted(port: u16) -> TunnelError {
    TunnelError::UnlistedPort {
        host: "api.out-there".to_owned(),
        port,
    }
}

#[test]
fn a_tunnel_goes_only_to_a_port_allowed() {
    let head = "CONNECT api.out-there:25 HTTP/1.0\r\n\r\n";
    assert_eq!(refused(head), "unlisted_port");
    let mail = Tunnels::to([25, 587], Admits::Anyone);
    assert_eq!(
        mail.read(head.as_bytes()).unwrap().unwrap().dial().port(),
        25
    );
    assert_eq!(mail.ports().collect::<Vec<_>>(), [25, 587]);
    let head = "CONNECT api.out-there:443 HTTP/1.0\r\n\r\n";
    assert_eq!(mail.read(head.as_bytes()).unwrap_err(), unlisted(443));
    let none = Tunnels::to([], Admits::Anyone);
    assert_eq!(none.read(head.as_bytes()), Err(unlisted(443)));
    assert_eq!(https().ports().collect::<Vec<_>>(), [443]);
}

#[test]
fn the_faults_are_found_in_the_order_a_head_is_read() {
    // A head that is no request is refused before what it asks is read.
    let bad = "GET / HTTP/2.0\r\nHost : x\r\n\r\n";
    assert_eq!(refused(bad), "head");
    // The version before the method, the method before the target.
    assert_eq!(refused("GET api.out-there HTTP/2.0\r\n\r\n"), "version");
    assert_eq!(refused("GET api.out-there HTTP/1.1\r\n\r\n"), "method");
    // Who asks before the target and all that comes after it, so a client
    // that is not let in learns nothing of what is allowed.
    let asking = Tunnels::https(Admits::Logins(Vec::new()));
    for (head, kind) in [
        ("GET / HTTP/2.0\r\nHost : x\r\n\r\n", "head"),
        ("GET api.out-there HTTP/2.0\r\n\r\n", "version"),
        ("GET api.out-there HTTP/1.1\r\n\r\n", "method"),
        ("CONNECT api.out-there HTTP/1.1\r\n\r\n", "login"),
        ("CONNECT user@api.out-there:443 HTTP/1.0\r\n\r\n", "login"),
        ("CONNECT api.out-there:443 HTTP/1.1\r\n\r\n", "login"),
        ("CONNECT api.out-there:25 HTTP/1.0\r\n\r\n", "login"),
        ("CONNECT api.out-there:443 HTTP/1.0\r\n\r\n", "login"),
    ] {
        let refused = asking.read(head.as_bytes()).unwrap_err();
        assert_eq!(refused.kind(), kind, "{head:?}");
    }
    // The target before the Host, the Host before content, and content
    // before the port.
    let target = "CONNECT api.out-there HTTP/1.1\r\n\r\n";
    assert_eq!(refused(target), "port");
    let host = "CONNECT api.out-there:25 HTTP/1.1\r\nContent-Length: 0\r\n\r\n";
    assert_eq!(refused(host), "host_header");
    let content = "CONNECT api.out-there:25 HTTP/1.0\r\nContent-Length: 0\r\n\r\n";
    assert_eq!(refused(content), "content");
}

#[test]
fn each_refusal_has_its_kind_and_status() {
    let address = IpAddr::from([10, 0, 0, 7]);
    let Err(DialError::Host(host)) = Dial::plain("a_b", 1) else {
        panic!("a_b is no host name")
    };
    for (refusal, kind, status) in [
        (TunnelError::Head, "head", 400),
        (TunnelError::Cut, "cut", 400),
        (TunnelError::Late, "late", 408),
        (TunnelError::TooLong, "too_long", 431),
        (TunnelError::Version, "version", 505),
        (TunnelError::Method, "method", 405),
        (TunnelError::Login, "login", 407),
        (TunnelError::Target, "target", 400),
        (TunnelError::Port, "port", 400),
        (TunnelError::Host(host), "host", 400),
        (TunnelError::HostHeader, "host_header", 400),
        (TunnelError::Content, "content", 400),
        (unlisted(25), "unlisted_port", 403),
        (TunnelError::Inward(InwardError::Nameless), "nameless", 400),
        (
            TunnelError::Inward(InwardError::Addressed),
            "addressed",
            400,
        ),
        (
            TunnelError::Inward(InwardError::Unresolved(ResolverError::new("no answer"))),
            "unresolved",
            403,
        ),
        (TunnelError::Inward(InwardError::Nowhere), "nowhere", 403),
        (
            TunnelError::Inward(InwardError::Internal(address)),
            "internal",
            403,
        ),
        (
            TunnelError::Inward(InwardError::SpecialUse("local")),
            "special_use",
            403,
        ),
        (
            TunnelError::Inward(InwardError::Unlisted("api.out-there".to_owned())),
            "unlisted",
            403,
        ),
        (TunnelError::Inward(InwardError::OneLabel), "one_label", 403),
        (
            TunnelError::Inward(InwardError::Cleartext),
            "cleartext",
            403,
        ),
        (TunnelError::Inward(misdirected()), "misdirected", 403),
        (TunnelError::Inward(InwardError::Own(address)), "own", 403),
        (TunnelError::Unreached, "unreached", 502),
        (TunnelError::TimedOut, "timed_out", 504),
    ] {
        assert_eq!(refusal.kind(), kind);
        assert_eq!(refusal.status(), status, "{kind}");
    }
}

#[test]
fn an_answer_says_its_status_and_why_and_closes_the_connection() {
    let answer = String::from_utf8(unlisted(25).answer()).unwrap();
    assert_eq!(
        answer,
        "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 32\r\nConnection: close\r\n\r\nno tunnel is opened to that port"
    );
    let answer = String::from_utf8(TunnelError::Method.answer()).unwrap();
    assert_eq!(
        answer,
        "HTTP/1.1 405 Method Not Allowed\r\nAllow: CONNECT\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 29\r\nConnection: close\r\n\r\nonly CONNECT is answered here"
    );
    let answer = String::from_utf8(TunnelError::Login.answer()).unwrap();
    assert_eq!(
        answer,
        "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"proxy\", charset=\"UTF-8\"\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 48\r\nConnection: close\r\n\r\nthe request carries no login that is let in here"
    );
    for (refusal, line) in [
        (TunnelError::Head, "HTTP/1.1 400 Bad Request\r\n"),
        (TunnelError::Late, "HTTP/1.1 408 Request Timeout\r\n"),
        (
            TunnelError::TooLong,
            "HTTP/1.1 431 Request Header Fields Too Large\r\n",
        ),
        (TunnelError::Unreached, "HTTP/1.1 502 Bad Gateway\r\n"),
        (TunnelError::TimedOut, "HTTP/1.1 504 Gateway Timeout\r\n"),
        (
            TunnelError::Version,
            "HTTP/1.1 505 HTTP Version Not Supported\r\n",
        ),
    ] {
        let answer = String::from_utf8(refusal.answer()).unwrap();
        assert!(answer.starts_with(line), "{answer}");
        assert!(!answer.contains("Allow:"), "{answer}");
        assert!(!answer.contains("Proxy-Authenticate:"), "{answer}");
        let said = refusal.to_string();
        assert!(answer.ends_with(&format!("\r\n\r\n{said}")), "{answer}");
        let length = format!("Content-Length: {}\r\n", said.len());
        assert!(answer.contains(&length), "{answer}");
    }
    assert_eq!(OPENED, b"HTTP/1.1 200 Connection established\r\n\r\n");
}

#[test]
fn an_answer_says_what_its_caller_words_and_keeps_its_status_and_fields() {
    let answer = String::from_utf8(TunnelError::Login.answer_saying("wie ben je?")).unwrap();
    assert_eq!(
        answer,
        "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"proxy\", charset=\"UTF-8\"\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 11\r\nConnection: close\r\n\r\nwie ben je?"
    );
    // Its length is counted in bytes, and a line in it is the body's.
    let answer = String::from_utf8(unlisted(25).answer_saying("né\r\nX: 1")).unwrap();
    assert!(
        answer.ends_with("Content-Length: 9\r\nConnection: close\r\n\r\nné\r\nX: 1"),
        "{answer}"
    );
}

#[test]
fn an_answer_never_names_the_internal_address_a_host_stands_for() {
    let inside = TunnelError::Inward(InwardError::Internal(IpAddr::from([10, 0, 0, 7])));
    let answer = String::from_utf8(inside.answer()).unwrap();
    assert!(!answer.contains("10.0.0.7"), "{answer}");
    assert!(answer.ends_with("\r\n\r\nthe tunnel may not be opened to that host"));
    assert_eq!(
        lunarlight_said::Says::said(&inside).json(),
        r#"{"id":"egress.tunnel.refused","arguments":{}}"#
    );
}

#[test]
fn every_refusal_for_what_a_host_stands_for_is_answered_alike() {
    // A client that could tell these apart would learn which names stand
    // for the network's inside, one name at a time. The proxy's log tells
    // them apart by their kind.
    let address = IpAddr::from([10, 0, 0, 7]);
    let alike = [
        TunnelError::Inward(InwardError::Internal(address)),
        TunnelError::Inward(InwardError::Own(address)),
        TunnelError::Inward(InwardError::Nowhere),
        TunnelError::Inward(InwardError::Unresolved(ResolverError::new("no answer"))),
    ];
    let answer = alike[0].answer();
    let kinds: Vec<_> = alike.iter().map(TunnelError::kind).collect();
    assert_eq!(kinds, ["internal", "own", "nowhere", "unresolved"]);
    for refused in &alike {
        assert_eq!(refused.answer(), answer, "{refused:?}");
        assert_eq!(
            refused.to_string(),
            "the tunnel may not be opened to that host"
        );
    }
    assert!(
        String::from_utf8(answer)
            .unwrap()
            .starts_with("HTTP/1.1 403 Forbidden\r\n")
    );
    // What the client chose, the name or the port, is told as it is.
    for (refused, said) in [
        (
            TunnelError::Inward(InwardError::SpecialUse("local")),
            "the tunnel may not be opened: its host is a special-use name, which leads nowhere on the internet",
        ),
        (
            TunnelError::Inward(InwardError::Cleartext),
            "the tunnel may not be opened: ",
        ),
    ] {
        assert!(refused.to_string().starts_with(said), "{refused}");
        assert_ne!(refused.answer(), alike[0].answer(), "{refused:?}");
    }
}

#[test]
fn an_answer_never_says_what_the_resolver_said() {
    let unresolved = ResolverError::new("no answer from 10.0.0.53 for api.corp.internal");
    let refused = TunnelError::Inward(InwardError::Unresolved(unresolved));
    let answer = String::from_utf8(refused.answer()).unwrap();
    assert!(!answer.contains("10.0.0.53"), "{answer}");
    assert!(!answer.contains("corp.internal"), "{answer}");
    assert!(answer.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{answer}");
    assert!(answer.ends_with("\r\n\r\nthe tunnel may not be opened to that host"));
    assert_eq!(refused.kind(), "unresolved");
    assert_eq!(
        lunarlight_said::Says::said(&refused).json(),
        r#"{"id":"egress.tunnel.refused","arguments":{}}"#
    );
}

#[test]
fn each_refusal_says_what_is_wrong_and_never_what_the_head_says() {
    for (refusal, said) in [
        (TunnelError::Head, "the request's head is not one of HTTP/1"),
        (
            TunnelError::Cut,
            "the connection ended before the request's head did",
        ),
        (
            TunnelError::Late,
            "the request's head did not arrive in time",
        ),
        (TunnelError::TooLong, "the request's head is too long"),
        (TunnelError::Version, "only HTTP/1 asks for a tunnel here"),
        (
            TunnelError::Login,
            "the request carries no login that is let in here",
        ),
        (
            TunnelError::Target,
            "the target is not a host and a port alone",
        ),
        (
            TunnelError::Port,
            "the target names no port a connection is made to",
        ),
        (
            TunnelError::HostHeader,
            "the request has no one Host that names a host",
        ),
        (TunnelError::Content, "a CONNECT carries no content"),
        (
            TunnelError::Unreached,
            "the tunnel's host could not be reached",
        ),
        (
            TunnelError::TimedOut,
            "the tunnel's host did not answer in time",
        ),
    ] {
        assert_eq!(refusal.to_string(), said);
        let id = lunarlight_said::Says::said(&refusal).id().to_owned();
        assert_eq!(id, format!("egress.tunnel.{}", refusal.kind()));
    }
    let host = refused("CONNECT a_secret.out-there:443 HTTP/1.0\r\n\r\n");
    assert_eq!(host, "host");
    let Err(why) = read("CONNECT a_secret.out-there:443 HTTP/1.0\r\n\r\n") else {
        panic!()
    };
    let said = why.to_string();
    assert!(
        said.starts_with("the target's host is neither an address nor a host name: "),
        "{said}"
    );
    assert!(!said.contains("secret"), "{said}");
    assert_eq!(lunarlight_said::Says::said(&why).id(), "egress.tunnel.host");
}

#[test]
fn a_connection_that_failed_is_answered_by_how_far_it_got() {
    let place = SecretText::plain("api.out-there:443");
    for (unanswered, kind) in [
        (UnansweredKind::TimedOut, "timed_out"),
        (UnansweredKind::Unconnected, "unreached"),
        (UnansweredKind::Broken, "unreached"),
        (UnansweredKind::Refused, "unreached"),
        (UnansweredKind::Unsendable, "unreached"),
    ] {
        let error = SocketError::new(unanswered, &place, "no");
        assert_eq!(
            TunnelError::unreached(&error).kind(),
            kind,
            "{unanswered:?}"
        );
    }
    for (why, kind) in [
        (UnconnectedKind::TimedOut, "timed_out"),
        (UnconnectedKind::Untrusted, "unreached"),
        (UnconnectedKind::Other, "unreached"),
    ] {
        let error = SocketError::unconnecting(&place, why, "no");
        assert_eq!(TunnelError::unreached(&error).kind(), kind, "{why:?}");
    }
}

#[test]
fn a_tunnels_debug_shows_no_credential_it_was_handed() {
    let head =
        "CONNECT api.out-there:443 HTTP/1.0\r\nProxy-Authorization: Basic dXNlcjpodW50ZXIy\r\n\r\n";
    let tunnel = read(head).unwrap().unwrap();
    let shown = format!("{tunnel:?}");
    assert!(!shown.contains("dXNlcjpodW50ZXIy"), "{shown}");
    let credential = tunnel.headers().get("proxy-authorization").unwrap();
    assert_eq!(credential.expose().as_str(), "Basic dXNlcjpodW50ZXIy");
}

#[test]
fn a_refusal_printed_for_debugging_withholds_the_host_of_an_unlisted_port() {
    let unlisted = TunnelError::UnlistedPort {
        host: "db.corp.example".to_owned(),
        port: 5432,
    };
    assert_eq!(
        format!("{unlisted:?}"),
        "UnlistedPort { host: [REDACTED], port: 5432 }"
    );
    let inward = TunnelError::Inward(InwardError::Internal("10.0.0.1".parse().unwrap()));
    assert_eq!(format!("{inward:?}"), "Inward(Internal([REDACTED]))");
    // What a client named its host is not among what its refusal shows.
    let head = "CONNECT hunter2_:443 HTTP/1.1\r\nHost: hunter2_:443\r\n\r\n";
    let host = format!("{:?}", read(head).unwrap_err());
    assert!(host.starts_with("Host("), "{host}");
    assert!(!host.contains("hunter2"), "{host}");
    for (refused, shown) in [
        (TunnelError::Head, "Head"),
        (TunnelError::Cut, "Cut"),
        (TunnelError::Late, "Late"),
        (TunnelError::TooLong, "TooLong"),
        (TunnelError::Version, "Version"),
        (TunnelError::Method, "Method"),
        (TunnelError::Login, "Login"),
        (TunnelError::Target, "Target"),
        (TunnelError::Port, "Port"),
        (TunnelError::HostHeader, "HostHeader"),
        (TunnelError::Content, "Content"),
        (TunnelError::Unreached, "Unreached"),
        (TunnelError::TimedOut, "TimedOut"),
    ] {
        assert_eq!(format!("{refused:?}"), shown);
    }
}
