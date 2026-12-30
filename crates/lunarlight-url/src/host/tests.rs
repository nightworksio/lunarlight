use super::*;

fn written(input: &str) -> Option<String> {
    Host::parse(input).ok().map(|host| host.to_string())
}

#[test]
fn a_domain_is_lowered_and_its_escapes_read() {
    assert_eq!(written("EXAMPLE.com").as_deref(), Some("example.com"));
    assert_eq!(written("ex%41mple").as_deref(), Some("example"));
    assert_eq!(written("B\u{fc}cher").as_deref(), Some("xn--bcher-kva"));
    assert_eq!(written("xn--bcher-kva").as_deref(), Some("xn--bcher-kva"));
    // An ASCII name is never refused for what UTS #46 would say of it.
    assert_eq!(written("xn--a").as_deref(), Some("xn--a"));
    assert_eq!(written("a..b.").as_deref(), Some("a..b."));
    assert_eq!(Host::parse(""), Err(Error::EmptyHost));
    assert_eq!(Host::parse("%C2%AD"), Err(Error::EmptyHost));
    assert_eq!(Host::parse("a b"), Err(Error::ForbiddenCodePoint));
    assert_eq!(Host::parse("a%25b"), Err(Error::ForbiddenCodePoint));
    assert_eq!(Host::parse("a%00b"), Err(Error::ForbiddenCodePoint));
    assert_eq!(Host::parse("a\u{7f}"), Err(Error::ForbiddenCodePoint));
    assert_eq!(
        Host::parse("\u{fffd}"),
        Err(Error::Domain(lunarlight_idna::Error::Disallowed))
    );
}

#[test]
fn a_name_that_ends_in_a_number_is_an_ipv4_address() {
    for (input, address) in [
        ("127.0.0.1", "127.0.0.1"),
        ("127.1", "127.0.0.1"),
        ("0x7f.1", "127.0.0.1"),
        ("0X7F.0.0.01", "127.0.0.1"),
        ("2130706433", "127.0.0.1"),
        ("017700000001", "127.0.0.1"),
        ("0x", "0.0.0.0"),
        ("1.2.3.4.", "1.2.3.4"),
        ("255.255.255.255", "255.255.255.255"),
        ("1.16777215", "1.255.255.255"),
        ("1.2.65535", "1.2.255.255"),
    ] {
        assert_eq!(written(input).as_deref(), Some(address), "{input}");
    }
    for refused in [
        "1.2.3.4.5",
        "256.0.0.1",
        "1.2.3.256",
        "4294967296",
        "1..2",
        "0x1g.1",
        "09",
        "99999999999999999999999",
        "a.0x",
    ] {
        assert_eq!(Host::parse(refused), Err(Error::Ipv4), "{refused}");
    }
    // A second empty label is no root's, so the name is a domain.
    assert_eq!(written("1.2.3.4..").as_deref(), Some("1.2.3.4.."));
    assert!(!ends_in_a_number(""));
    assert!(!ends_in_a_number("."));
    assert!(!ends_in_a_number("a."));
    assert!(ends_in_a_number("a.1."));
    assert!(!ends_in_a_number("1.a"));
    assert_eq!(number(""), None);
    assert_eq!(number("0"), Some(0));
    assert_eq!(number("08"), None);
}

#[test]
fn an_ipv6_address_is_read_in_every_form_and_written_in_one() {
    for (input, address) in [
        ("[::]", "[::]"),
        ("[::1]", "[::1]"),
        ("[1::]", "[1::]"),
        ("[0:0:0:0:0:0:0:1]", "[::1]"),
        ("[1:0:0:2:0:0:0:3]", "[1:0:0:2::3]"),
        ("[1:0:0:2:0:0:3:4]", "[1::2:0:0:3:4]"),
        ("[1:2:3:4:5:6:7:8]", "[1:2:3:4:5:6:7:8]"),
        ("[1:0:3:4:5:6:7:8]", "[1:0:3:4:5:6:7:8]"),
        ("[ABCD::EF]", "[abcd::ef]"),
        ("[::ffff:192.0.2.1]", "[::ffff:c000:201]"),
        ("[::127.0.0.1]", "[::7f00:1]"),
        ("[1:2:3:4:5:6:1.2.3.4]", "[1:2:3:4:5:6:102:304]"),
        ("[0001:2::]", "[1:2::]"),
        ("[::1.2.3.255]", "[::102:3ff]"),
    ] {
        assert_eq!(written(input).as_deref(), Some(address), "{input}");
        assert_eq!(
            Host::parse_opaque(input)
                .ok()
                .map(|host| host.to_string())
                .as_deref(),
            Some(address)
        );
    }
    for refused in [
        "[",
        "[]",
        "[:]",
        "[:1]",
        "[1:]",
        "[1:::]",
        "[1::2::3]",
        "[1:2:3:4:5:6:7:8:9]",
        "[1:2:3:4:5:6:7]",
        "[12345::]",
        // Four digits are a group's most, even where a fifth adds nothing.
        "[00001::]",
        "[g::]",
        "[::1.2.3]",
        "[::1.2.3.4.5]",
        "[::01.2.3.4]",
        "[::256.0.0.1]",
        "[::1.2.3.256]",
        "[::1.2:3.4]",
        "[1:2:3:4:5:6:7:1.2.3.4]",
        "[::.1.2.3]",
        "[::1.2..3]",
        "[::1.2.3.4x]",
        "[::1:2:3:4:5:6:7:8]",
        "[::1",
    ] {
        assert_eq!(Host::parse(refused), Err(Error::Ipv6), "{refused}");
    }
}

#[test]
fn an_opaque_host_is_kept_as_written() {
    assert_eq!(
        Host::parse_opaque("EX%41"),
        Ok(Host::Opaque("EX%41".to_owned()))
    );
    assert_eq!(
        Host::parse_opaque("\u{e9}"),
        Ok(Host::Opaque("%C3%A9".to_owned()))
    );
    assert_eq!(Host::parse_opaque(""), Ok(Host::Empty));
    for refused in ["a b", "a<b", "a^", "a|b", "a@b", "a/b", "a\\b", "a\0b"] {
        assert_eq!(
            Host::parse_opaque(refused),
            Err(Error::ForbiddenCodePoint),
            "{refused}"
        );
    }
}

#[test]
fn a_host_is_borrowed_and_owned_as_it_is() {
    for host in [
        Host::Domain("example.com".to_owned()),
        Host::Ipv4(Ipv4Addr::LOCALHOST),
        Host::Ipv6(Ipv6Addr::LOCALHOST),
        Host::Opaque("x".to_owned()),
        Host::Empty,
    ] {
        assert_eq!(host.as_ref().to_owned(), host);
        assert_eq!(host.as_ref().to_string(), host.to_string());
    }
    assert_eq!(Host::<String>::Empty.to_string(), "");
}

/// Each string `value` holds, however deep.
fn strings(value: &serde_json::Value, into: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => into.push(text.clone()),
        serde_json::Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        serde_json::Value::Object(members) => members.values().for_each(|item| strings(item, into)),
        _ => {}
    }
}

/// Every text the IPv6 reader is held to: what stands between brackets in
/// any string of this component's vectors, the web-platform-tests' among
/// them, and every text of up to four of a few pieces of an address, those
/// that are one and those that are almost one.
fn ipv6_texts() -> Vec<String> {
    let directory = format!("{}/../../vectors/url", env!("CARGO_MANIFEST_DIR"));
    let mut written = Vec::new();
    for (_, text) in lunarlight_testkit::vectors::read(directory).unwrap() {
        let vector: serde_json::Value =
            serde_json::from_str(&lunarlight_testkit::vectors::without_seams(&text)).unwrap();
        strings(&vector, &mut written);
    }
    let mut texts: Vec<String> = written
        .iter()
        .flat_map(|text| text.split('[').skip(1))
        .filter_map(|after| after.split_once(']').map(|(inside, _)| inside.to_owned()))
        .collect();
    let bracketed = texts.len();
    texts.extend(lunarlight_testkit::every_text(
        &[
            ":", "::", "0", "1", "Ff", "ffff", "00000", "g", ".", "1.2.3.4", "01", "256", "1:2:3",
            "4:5:6",
        ],
        4,
    ));
    assert!(bracketed > 100, "{bracketed}");
    texts
}

/// The reader is the URL Standard's state machine, which is how the
/// standard says it, and it reads every text as the standard library's
/// reader of the same grammar does: an address the one finds the other
/// finds, and a text the one refuses the other refuses.
#[test]
fn the_ipv6_reader_reads_as_the_standard_library_does() {
    let texts = ipv6_texts();
    let mut read = 0;
    for text in &texts {
        let ours = ipv6(text);
        assert_eq!(ours, text.parse::<Ipv6Addr>().ok(), "{text:?}");
        if let Some(address) = ours {
            read += 1;
            assert_eq!(ipv6(&Ipv6(address).to_string()), Some(address), "{text:?}");
        }
    }
    assert!(texts.len() > 10_000 && read > 50, "{} {read}", texts.len());
}
