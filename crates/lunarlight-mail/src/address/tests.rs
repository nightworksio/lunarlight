use super::*;

fn address(text: &str) -> Address {
    Address::parse(text).unwrap()
}

fn refused(result: Result<impl fmt::Debug, Error>) -> Kind {
    result.unwrap_err().reason()
}

#[test]
fn a_mailbox_is_written_as_an_address_alone_or_with_its_name_quoted_or_not() {
    let plain = Mailbox::parse("notes@example.org").unwrap();
    assert_eq!(plain.name(), None);
    assert_eq!(plain.address().local(), "notes");
    assert_eq!(plain.address().domain(), "example.org");
    assert_eq!(plain.address().to_string(), "notes@example.org");
    assert_eq!(plain.written(), "notes@example.org");

    for text in [
        "Release notes <notes@example.org>",
        "  \"Release notes\"  <notes@example.org>  ",
        "\"  Release notes \" <notes@example.org>",
    ] {
        let named = Mailbox::parse(text).unwrap();
        assert_eq!(named.name(), Some("Release notes"), "{text}");
        assert_eq!(named.address(), &address("notes@example.org"));
        assert_eq!(named.written(), "Release notes <notes@example.org>");
    }
    for text in [
        "<notes@example.org>",
        " \"\" <notes@example.org>",
        "   <notes@example.org>",
    ] {
        assert_eq!(Mailbox::parse(text).unwrap().name(), None, "{text}");
    }
    let unicode = Mailbox::parse("Zoë's bot ✨ <z@example.org>").unwrap();
    assert_eq!(unicode.name(), Some("Zoë's bot ✨"));
    assert_eq!(
        Mailbox::new(Some("   "), address("a@example.org"))
            .unwrap()
            .name(),
        None
    );
    assert_eq!(
        Mailbox::new(None, address("a@example.org")).unwrap().name(),
        None
    );
}

#[test]
fn every_atom_character_and_the_longest_parts_are_taken() {
    let atoms = "!#$%&'*+-/=?^_`{|}~.Az09";
    assert_eq!(address(&format!("{atoms}@a-1.example")).local(), atoms);
    let local = "l".repeat(MOST_LOCAL);
    let label = "d".repeat(MOST_LABEL);
    assert_eq!(address(&format!("{local}@{label}")).local(), local);
    let last = "e".repeat(MOST_ADDRESS - MOST_LOCAL - 1 - 2 * (MOST_LABEL + 1));
    let longest = format!("{local}@{label}.{label}.{last}");
    assert_eq!(longest.len(), MOST_ADDRESS);
    assert_eq!(address(&longest).to_string(), longest);
    assert_eq!(address("a@localhost").domain(), "localhost");
}

#[test]
fn an_address_is_refused_for_what_it_holds_and_the_reason_repeats_none_of_it() {
    let cases: &[(&str, Kind)] = &[
        ("", Kind::Empty),
        ("no-at-sign", Kind::Unaddressed),
        ("a@b@example.org", Kind::BadLocal),
        (".a@example.org", Kind::BadLocal),
        ("a.@example.org", Kind::BadLocal),
        ("a..b@example.org", Kind::BadLocal),
        ("@example.org", Kind::BadLocal),
        ("\"quoted\"@example.org", Kind::BadLocal),
        ("a b@example.org", Kind::BadLocal),
        ("jö@example.org", Kind::BadLocal),
        ("a@", Kind::BadDomain),
        ("a@-example.org", Kind::BadDomain),
        ("a@example-.org", Kind::BadDomain),
        ("a@example..org", Kind::BadDomain),
        ("a@example.org.", Kind::BadDomain),
        ("a@exa_mple.org", Kind::BadDomain),
        ("a@[192.0.2.1]", Kind::BadDomain),
        ("a@exämple.org", Kind::BadDomain),
        ("a@example.org\r\n", Kind::BadDomain),
        ("a@example.org\r\nBcc: victim@example.org", Kind::BadLocal),
    ];
    for &(text, why) in cases {
        let error = Address::parse(text).unwrap_err();
        assert_eq!(error.reason(), why, "{text:?}");
        if !text.is_empty() {
            assert!(!error.to_string().contains(text), "{text:?}");
        }
    }
    let local = format!("{}@example.org", "l".repeat(MOST_LOCAL + 1));
    assert_eq!(refused(Address::parse(&local)), Kind::BadLocal);
    let wide = format!("a@{}.org", "d".repeat(MOST_LABEL + 1));
    assert_eq!(refused(Address::parse(&wide)), Kind::BadDomain);
    let label = "d".repeat(MOST_LABEL);
    let long = format!(
        "a@{label}.{label}.{label}.{}",
        "d".repeat(MOST_ADDRESS - 2 - 3 * (MOST_LABEL + 1) + 1)
    );
    assert_eq!(long.len(), MOST_ADDRESS + 1);
    assert_eq!(refused(Address::parse(&long)), Kind::TooLong);
}

#[test]
fn a_mailbox_is_refused_for_a_control_character_stray_brackets_or_a_name_it_cannot_show() {
    let cases: &[(&str, Kind)] = &[
        ("", Kind::Empty),
        ("   ", Kind::Empty),
        ("a@example.org\r\n", Kind::Control),
        ("Name\n <a@example.org>", Kind::Control),
        ("a@example.org\u{85}", Kind::Control),
        ("Name <a@example.org> after", Kind::Unaddressed),
        ("Name a@example.org", Kind::Unaddressed),
        ("a@example.org>", Kind::Unaddressed),
        ("<a@example.org", Kind::Unaddressed),
        ("a@example.org, b@example.org", Kind::Unaddressed),
        ("Name <a b@example.org>", Kind::BadLocal),
        ("\"Na\"me\" <a@example.org>", Kind::BadName),
        ("Na\\me <a@example.org>", Kind::BadName),
        ("Na<me <a@example.org>", Kind::BadName),
        ("Na>me <a@example.org>", Kind::BadName),
        ("Line\u{2028}break <a@example.org>", Kind::BadName),
        ("Para\u{2029}graph <a@example.org>", Kind::BadName),
        ("\" <a@example.org>", Kind::BadName),
    ];
    for &(text, why) in cases {
        assert_eq!(refused(Mailbox::parse(text)), why, "{text:?}");
    }
    let at = address("a@example.org");
    assert_eq!(
        refused(Mailbox::new(Some("x\r\nBcc: v@example.org"), at.clone())),
        Kind::BadName
    );
    assert_eq!(
        refused(Mailbox::new(Some("tab\there"), at.clone())),
        Kind::BadName
    );
    let longest = "n".repeat(MOST_NAME);
    assert_eq!(
        Mailbox::new(Some(&longest), at.clone()).unwrap().name(),
        Some(longest.as_str())
    );
    let longer = "n".repeat(MOST_NAME + 1);
    assert_eq!(refused(Mailbox::new(Some(&longer), at)), Kind::BadName);
}

#[test]
fn an_address_is_the_same_mailbox_in_any_case_of_its_domain_alone() {
    let address = address("Notes@Example.org");
    assert!(address.same(&Address::parse("Notes@example.ORG").unwrap()));
    assert!(!address.same(&Address::parse("notes@example.org").unwrap()));
    assert!(!address.same(&Address::parse("Notes@example.net").unwrap()));
}

#[test]
fn an_address_beyond_ascii_is_taken_only_as_smtputf8_writes_one() {
    for text in [
        "jörg@example.org",
        "日本@example.org",
        "ß.Ω@example.org",
        "a@example.org",
    ] {
        let address = Address::parse_utf8(text).unwrap();
        assert_eq!(address.to_string(), text);
        assert_eq!(address.is_ascii(), text.is_ascii(), "{text}");
        assert_eq!(Address::parse(text).is_ok(), text.is_ascii(), "{text}");
    }
    assert_eq!(
        Mailbox::parse_utf8("Jörg <jörg@example.org>")
            .unwrap()
            .address()
            .local(),
        "jörg"
    );
    assert_eq!(refused(Mailbox::parse("jörg@example.org")), Kind::BadLocal);
    let hiding = [
        '\u{00ad}',
        '\u{061c}',
        '\u{180e}',
        '\u{200b}',
        '\u{200d}',
        '\u{200f}',
        '\u{202a}',
        '\u{202e}',
        '\u{2060}',
        '\u{2064}',
        '\u{2066}',
        '\u{206f}',
        '\u{feff}',
        '\u{fff9}',
        '\u{fffb}',
        '\u{e0000}',
        '\u{e0041}',
        '\u{e007f}',
        '\u{a0}',
        '\u{3000}',
        '\u{85}',
        '\u{2028}',
    ];
    for character in hiding {
        let text = format!("a{character}b@example.org");
        assert_eq!(
            refused(Address::parse_utf8(&text)),
            Kind::BadLocal,
            "{character:?}"
        );
    }
    for kept in ['\u{1f}', '\u{2010}', '\u{2070}', '\u{fffc}', '\u{e0080}'] {
        let text = format!("a{kept}b@example.org");
        assert_eq!(
            Address::parse_utf8(&text).is_ok(),
            !kept.is_control(),
            "{kept:?}"
        );
    }
    assert!(
        !Address::parse_utf8(&format!("{}@example.org", "é".repeat(32)))
            .unwrap()
            .is_ascii()
    );
    assert_eq!(
        refused(Address::parse_utf8(&format!(
            "{}a@example.org",
            "é".repeat(32)
        ))),
        Kind::BadLocal,
        "a local part is at most 64 bytes, not characters"
    );
    assert_eq!(
        refused(Address::parse_utf8("a@exämple.org")),
        Kind::BadDomain
    );
    assert_eq!(
        refused(Address::parse_utf8("jö..rg@example.org")),
        Kind::BadLocal
    );
}

#[test]
fn no_address_or_display_name_carrying_a_line_break_or_a_second_address_is_taken() {
    for attack in [
        "a@example.org,victim@example.org",
        "a@example.org;victim@example.org",
        "a@example.org victim@example.org",
        "a@example.org\tvictim@example.org",
        "a@example.org>, <victim@example.org",
        "a@example.org\r\nRCPT TO:<victim@example.org>",
        "a@example.org\0",
        "a(comment)@example.org",
        "\"a@b\"@example.org",
    ] {
        assert!(Address::parse(attack).is_err(), "{attack:?}");
        assert!(Mailbox::parse(attack).is_err(), "{attack:?}");
    }
}

#[test]
fn a_configuration_s_smtp_host_is_checked_as_a_domain_is() {
    assert!(is_host_name("smtp.example.org"));
    assert!(is_host_name("xn--bcher-kva.example"));
    assert!(!is_host_name("smtp.example.org:587"));
    assert!(!is_host_name("192.0.2.1"));
    assert!(!is_host_name("[192.0.2.1]"));
}

#[test]
fn a_host_name_is_labels_of_letters_digits_and_hyphens_within_its_bounds() {
    let label = "d".repeat(MOST_LABEL);
    // Labels of 63, 63, 63 and 61 bytes and three dots make 253 bytes: the
    // most.
    let longest = format!("{label}.{label}.{label}.{}", "d".repeat(61));
    assert_eq!(longest.len(), MOST_DOMAIN);
    for host in [
        "smtp.example.org",
        "localhost",
        "Example.ORG",
        "a-1.b2",
        "xn--bcher-kva.example",
        "1.example",
        "a",
        label.as_str(),
        longest.as_str(),
    ] {
        assert!(is_host_name(host), "{host}");
    }
    // Labels of 63, 63, 63, 60 and 1 bytes: one byte past the most, each
    // label within its own.
    let too_long = format!("{}.a", &longest[..MOST_DOMAIN - 1]);
    assert_eq!(too_long.len(), MOST_DOMAIN + 1);
    let label_too_long = format!("{label}d.example");
    for host in [
        "",
        ".",
        "example.org.",
        ".example.org",
        "a..b",
        "-a.example",
        "a-.example",
        "a_b.example",
        "bücher.example",
        "[192.0.2.1]",
        "192.0.2.1",
        "example.0x7f",
        "[IPv6:2001:db8::1]",
        "2001:db8::1",
        "a b.example",
        "example.org\n",
        "smtp.example.org:587",
        too_long.as_str(),
        label_too_long.as_str(),
    ] {
        assert!(!is_host_name(host), "{host:?}");
    }
}
