use super::*;

fn read(text: &str) -> SetCookie {
    SetCookie::parse(text).unwrap()
}

#[test]
fn a_set_cookie_is_read_with_every_attribute_rfc_6265_names() {
    let cookie = read(
        " SID = 31d4d96e407aad42 ; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Max-Age=3600; \
         Domain=.Example.COM; Path=/docs; Secure; HttpOnly; SameSite=lax; Priority=High",
    );
    assert_eq!(cookie.name(), "SID");
    assert_eq!(cookie.value().expose(), "31d4d96e407aad42");
    assert_eq!(
        cookie.expires_at().map(Timestamp::as_second),
        Some(1_623_233_894)
    );
    assert_eq!(cookie.max_age_seconds(), Some(3600));
    assert_eq!(cookie.domain_named(), Some("example.com"));
    assert_eq!(cookie.path_named(), Some("/docs"));
    assert!(cookie.is_secure() && cookie.is_http_only());
    assert_eq!(cookie.same_site_named(), Some(SameSite::Lax));
}

#[test]
fn a_bare_cookie_has_no_attribute_and_keeps_its_quotes_and_its_empty_value() {
    let cookie = read("a=\"b c\"");
    assert_eq!(cookie.value().expose(), "\"b c\"");
    assert_eq!(cookie.expires_at(), None);
    assert_eq!(cookie.max_age_seconds(), None);
    assert_eq!(cookie.domain_named(), None);
    assert_eq!(cookie.path_named(), None);
    assert!(!cookie.is_secure() && !cookie.is_http_only());
    assert_eq!(cookie.same_site_named(), None);
    assert_eq!(read("a=").value().expose(), "");
    assert_eq!(read("a=b=c").value().expose(), "b=c");
}

#[test]
fn an_attribute_that_cannot_be_read_is_read_past_and_the_last_that_can_holds() {
    let cookie = read(
        "a=b; Expires=tomorrow; Max-Age=1e3; Domain=; Path=docs; SameSite=sometimes; \
         max-age=10; MAX-AGE=-5; path=/x; samesite=STRICT",
    );
    assert_eq!(cookie.expires_at(), None);
    assert_eq!(cookie.max_age_seconds(), Some(0));
    assert_eq!(cookie.domain_named(), None);
    assert_eq!(cookie.path_named(), Some("/x"));
    assert_eq!(cookie.same_site_named(), Some(SameSite::Strict));
    // A path or a same-site that cannot be read is the default, in the
    // place of the one before it (RFC 6265, section 5.2.4; RFC 6265bis,
    // section 5.6.7).
    let reset = read("a=b; Path=/x; PATH=y; SameSite=Strict; samesite=never");
    assert_eq!(reset.path_named(), None);
    assert_eq!(reset.same_site_named(), None);
    assert_eq!(
        read("a=b; Max-Age=99999999999999999999").max_age_seconds(),
        Some(MOST_MAX_AGE)
    );
    assert_eq!(
        read("a=b; Max-Age=-99999999999999999999").max_age_seconds(),
        Some(0)
    );
    assert_eq!(read("a=b; Max-Age=-").max_age_seconds(), None);
    assert_eq!(
        read("a=b; Max-Age=34560000").max_age_seconds(),
        Some(34_560_000)
    );
    assert_eq!(
        read("a=b; Max-Age=34560001").max_age_seconds(),
        Some(MOST_MAX_AGE)
    );
    assert_eq!(read("a=b; Max-Age=+5").max_age_seconds(), None);
    assert_eq!(
        read("a=b; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Expires=never")
            .expires_at()
            .map(Timestamp::as_second),
        Some(1_623_233_894)
    );
    assert_eq!(
        read("a=b; SameSite=None").same_site_named(),
        Some(SameSite::None)
    );
}

#[test]
fn a_domain_of_a_dot_alone_is_no_domain_in_the_place_of_the_one_before() {
    // The empty domain is the host that set the cookie (RFC 6265, section
    // 5.3), so a cookie never names one.
    assert_eq!(read("a=b; Domain=.").domain_named(), None);
    assert_eq!(read("a=b; Domain=a.example; Domain=.").domain_named(), None);
    let blanks = read("a=b; Domain=.Shop.Example; Domain=. \t ;");
    assert_eq!(blanks.domain_named(), None);
    // An empty one is read past, and the one before it holds.
    let empty = read("a=b; Domain=a.example; Domain=");
    assert_eq!(empty.domain_named(), Some("a.example"));
    let later = read("a=b; Domain=.; Domain=A.example");
    assert_eq!(later.domain_named(), Some("a.example"));
    // Whatever is read is written back as it is held.
    let written = read("a=b; Domain=x; Domain=.").header();
    assert_eq!(written.expose().as_str(), "a=b");
}

#[test]
fn a_domain_no_host_is_within_makes_the_text_no_cookie_where_it_is_the_one_that_holds() {
    // One `.` is taken off and no more, and what is left reads back as
    // another domain where it starts with a `.` or a blank.
    for text in [
        "a=b; Domain=..Example",
        "a=b; Domain=..",
        "a=b; Domain=...",
        "a=b; Domain=. x",
        "a=b; Domain=.\tx",
        "a=b; Domain=b.example; Domain=..a",
        "a=b; Domain=..a; Domain=",
        "a=b; Domain=..a; Path=/; Secure",
    ] {
        assert_eq!(SetCookie::parse(text), None, "{text:?}");
    }
    // The last is the one that holds, so one before it is not judged.
    let later = read("a=b; Domain=..a; Domain=b.example");
    assert_eq!(later.domain_named(), Some("b.example"));
    assert_eq!(read("a=b; Domain=..a; Domain=.").domain_named(), None);
    assert_eq!(read("a=b; Domain=. x; Domain=.x").domain_named(), Some("x"));
    // A `.` or a blank past the first character is kept.
    assert_eq!(read("a=b; Domain=a..b").domain_named(), Some("a..b"));
    assert_eq!(read("a=b; Domain=a b.").domain_named(), Some("a b."));
}

#[test]
fn what_is_read_is_read_the_same_from_what_it_writes() {
    for text in [
        "a=b",
        " a b = \"1, 2\" ; Domain=.A_b.Example ; Path=/x y ; Secure ; HttpOnly ; SameSite=none",
        "a==; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Max-Age=-1; Path=x",
        "a=b; Max-Age=99999999999; Domain=.; Path=/; SameSite=Lax; Other",
        "a=\t1\t2\t; Domain=a..b.; Path=/\u{e9}\tx",
        "a=b; Domain=xn--caf-dma.example; Max-Age=0",
        "a=b; Domain=\u{c9}.example",
    ] {
        let read = read(text);
        let again = SetCookie::parse(&read.header().expose());
        assert_eq!(again, Some(read), "{text:?}");
    }
}

#[test]
fn a_text_with_a_control_character_is_no_cookie_wherever_it_stands() {
    let controls = (0..=0x1f_u8).chain([0x7f]).filter(|byte| *byte != b'\t');
    for control in controls.map(char::from) {
        for text in [
            format!("a{control}c=b"),
            format!("a=b{control}c"),
            format!("a=b; Domain=a{control}.example"),
            format!("a=b; Path=/x{control}y"),
            format!("a=b; Expires=Wed, 09 Jun 2021 10:18:14 GMT{control}"),
            format!("a=b; Other={control}"),
            format!("a=b;{control}"),
            format!("{control}a=b"),
        ] {
            assert_eq!(SetCookie::parse(&text), None, "{text:?}");
        }
    }
    // A tab is none of them, and the first byte past them is kept.
    assert_eq!(read("a=1\t2").value().expose(), "1\t2");
    assert_eq!(read("a=1 2").value().expose(), "1 2");
    assert_eq!(read("a=\u{80}").value().expose(), "\u{80}");
    assert_eq!(read("a=~").value().expose(), "~");
}

#[test]
fn what_is_read_is_written_as_one_line_and_made_again_where_a_server_writes_it() {
    // What a server may not write and a user agent reads all the same: it
    // is kept as written, and ends no header and begins no attribute.
    let lenient = read("a b=\"1, 2\\\u{e9}\t3\"; Domain=a_b.example; Path=/x\ty");
    assert_eq!(lenient.name(), "a b");
    assert_eq!(lenient.domain_named(), Some("a_b.example"));
    assert_eq!(lenient.path_named(), Some("/x\ty"));
    let written = lenient.header();
    assert_eq!(
        written.expose().as_str(),
        "a b=\"1, 2\\\u{e9}\t3\"; Domain=a_b.example; Path=/x\ty"
    );
    assert_eq!(SetCookie::parse(&written.expose()), Some(lenient));
    // What a server may write is made again through the builder, the same.
    let strict = read("SID=31d4; Max-Age=60; Domain=.A.example; Path=/docs; Secure");
    let made = SetCookie::new(strict.name(), strict.value().clone())
        .and_then(|cookie| cookie.domain(strict.domain_named().unwrap()))
        .and_then(|cookie| cookie.path(strict.path_named().unwrap()))
        .map(|cookie| cookie.max_age(60).secure());
    assert_eq!(made, Ok(strict));
}

#[test]
fn a_text_without_a_name_or_past_the_bound_is_no_cookie() {
    for refused in ["", "a", "=b", "  =b", "; a=b", "a; b=c"] {
        assert_eq!(SetCookie::parse(refused), None, "{refused:?}");
    }
    let most = format!("a={}", "b".repeat(MOST_BYTES - 2));
    assert!(SetCookie::parse(&most).is_some());
    assert_eq!(SetCookie::parse(&format!("{most}b")), None);
}

#[test]
fn a_cookie_is_written_as_a_server_writes_one_with_its_value_held() {
    let at = Timestamp::from_second(1_623_233_894).unwrap();
    let cookie = SetCookie::new("SID", Secret::new("31d4d96e407aad42".to_owned()))
        .unwrap()
        .expires(at)
        .max_age(3600)
        .domain("Example.com")
        .unwrap()
        .path("/docs")
        .unwrap()
        .secure()
        .http_only()
        .same_site(SameSite::Strict);
    let header = cookie.header();
    assert_eq!(
        header.expose().as_str(),
        "SID=31d4d96e407aad42; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Max-Age=3600; \
         Domain=example.com; Path=/docs; Secure; HttpOnly; SameSite=Strict"
    );
    assert_eq!(
        header.redacted(),
        "SID=[REDACTED]; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Max-Age=3600; \
         Domain=example.com; Path=/docs; Secure; HttpOnly; SameSite=Strict"
    );
    assert_eq!(SetCookie::parse(&header.expose()), Some(cookie));
    let bare = SetCookie::new("a", Secret::new(String::new())).unwrap();
    assert_eq!(bare.header().expose().as_str(), "a=");
}

#[test]
fn a_name_value_domain_or_path_that_would_not_read_back_is_refused() {
    let value = |text: &str| Secret::new(text.to_owned());
    for name in ["", "a b", "a;b", "a=b", "é", "a\"b"] {
        let refused = SetCookie::new(name, value("v")).unwrap_err();
        assert_eq!(refused.reason(), CookieKind::Name, "{name:?}");
        assert_eq!(refused.kind(), "name");
    }
    for bad in ["a b", "a;b", "a,b", "a\"b", "a\\b", "é", "a\nb", "\u{7f}"] {
        let refused = SetCookie::new("a", value(bad)).unwrap_err();
        assert_eq!(refused.kind(), "value", "{bad:?}");
    }
    let cookie = SetCookie::new("a", value("b")).unwrap();
    let dotted = cookie.clone().domain(".Example.com").unwrap();
    assert_eq!(dotted.domain_named(), Some("example.com"));
    assert_eq!(
        cookie.clone().domain("a..b").unwrap().domain_named(),
        Some("a..b")
    );
    for domain in ["", ".", "..", "..example", "a b", "a;b", "a/b"] {
        assert_eq!(
            cookie.clone().domain(domain).unwrap_err().kind(),
            "attribute"
        );
    }
    for path in ["", "docs", "/a;b", "/a\nb"] {
        assert_eq!(cookie.clone().path(path).unwrap_err().kind(), "attribute");
    }
}

#[test]
fn neither_a_cookie_nor_an_error_shows_a_value() {
    let cookie = read("SID=s3cr3t; Path=/");
    assert!(!format!("{cookie:?}").contains("s3cr3t"));
    let refused = SetCookie::new("a", Secret::new("s3 cr3t".to_owned())).unwrap_err();
    assert!(!refused.to_string().contains("s3"));
    assert!(!format!("{refused:?}").contains("s3"));
    assert_eq!(
        refused.to_string(),
        "a cookie's value is printable ASCII without a space, `\"`, `,`, `;` or `\\`"
    );
    assert_eq!(
        CookieError(CookieKind::Name).to_string(),
        "a cookie's name is a token"
    );
    assert!(
        CookieError(CookieKind::Attribute)
            .to_string()
            .starts_with("a cookie's domain")
    );
}

#[test]
fn a_cookie_header_is_read_pair_by_pair() {
    let read = cookies(" SID=31d4; lang=en-US;;flag; =x;  a = \"b\" ; SID=again ");
    let shown: Vec<(&str, &str)> = read
        .iter()
        .map(|(name, value)| (name.as_str(), value.expose().as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("SID", "31d4"),
            ("lang", "en-US"),
            ("a", "\"b\""),
            ("SID", "again")
        ]
    );
    assert_eq!(cookies("").len(), 0);
    let most = format!("a={}", "b".repeat(MOST_HEADER_BYTES - 2));
    assert_eq!(cookies(&most).len(), 1);
    assert_eq!(cookies(&format!("{most}b")).len(), 0);
}

#[test]
fn a_cookie_header_is_written_with_its_values_held() {
    let (one, two) = (Secret::new("31d4".to_owned()), Secret::new("en".to_owned()));
    let header = cookie_header([("SID", &one), ("lang", &two)]).unwrap();
    assert_eq!(header.expose().as_str(), "SID=31d4; lang=en");
    assert_eq!(header.redacted(), "SID=[REDACTED]; lang=[REDACTED]");
    assert_eq!(cookie_header([]).unwrap().expose().as_str(), "");
    let space = Secret::new("a b".to_owned());
    assert_eq!(
        cookie_header([("a b", &one)]).unwrap_err().reason(),
        CookieKind::Name
    );
    assert_eq!(
        cookie_header([("a", &space)]).unwrap_err().reason(),
        CookieKind::Value
    );
}

#[test]
fn a_response_reads_every_cookie_it_sets() {
    use crate::{Headers, Response};
    let response = Response::new(
        200,
        Headers::received([
            ("Set-Cookie", "a=1; Path=/"),
            ("Content-Type", "text/plain"),
            ("set-cookie", "no cookie"),
            ("SET-COOKIE", "b=2"),
        ]),
        "",
    );
    let names: Vec<String> = response
        .cookies()
        .iter()
        .map(|cookie| cookie.name().to_owned())
        .collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn same_site_is_written_as_rfc_6265bis_writes_it() {
    assert_eq!(SameSite::Strict.written(), "Strict");
    assert_eq!(SameSite::Lax.written(), "Lax");
    assert_eq!(SameSite::None.written(), "None");
}
