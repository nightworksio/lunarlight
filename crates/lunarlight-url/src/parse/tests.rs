use super::*;

#[test]
fn a_port_is_read_in_decimal_however_many_zeros_lead_it() {
    assert_eq!(port("0"), Some(0));
    assert_eq!(port("000"), Some(0));
    assert_eq!(port("00080"), Some(80));
    assert_eq!(port("65535"), Some(65535));
    assert_eq!(port("65536"), None);
    assert_eq!(port("100000"), None);
    assert_eq!(port("0000000000000000065535"), Some(65535));
}

#[test]
fn a_drive_letter_is_a_letter_and_a_colon_or_a_bar() {
    assert!(drive("C:") && drive("c|"));
    assert!(!drive("C") && !drive("1:") && !drive("C:/") && !drive(""));
    assert!(normalized_drive("C:") && !normalized_drive("C|"));
    let chars = |text: &str| -> Vec<char> { text.chars().collect() };
    for starts in ["C:", "C|/x", "c:\\", "C:?", "C:#"] {
        assert!(starts_with_drive(&chars(starts)), "{starts}");
    }
    for starts in ["C", "C:x", "1:", ""] {
        assert!(!starts_with_drive(&chars(starts)), "{starts}");
    }
}

#[test]
fn a_dot_segment_is_read_escaped_or_not() {
    for single in [".", "%2e", "%2E"] {
        assert!(single_dot(single) && !double_dot(single), "{single}");
    }
    for double in ["..", ".%2e", "%2E.", "%2e%2E"] {
        assert!(double_dot(double) && !single_dot(double), "{double}");
    }
    assert!(!single_dot("..") && !double_dot("...") && !single_dot("%2"));
}

#[test]
fn the_special_schemes_have_their_ports() {
    assert_eq!(default_port("http"), Some(80));
    assert_eq!(default_port("wss"), Some(443));
    assert_eq!(default_port("ftp"), Some(21));
    assert_eq!(default_port("file"), None);
    assert_eq!(default_port("gopher"), None);
    assert!(is_special("file") && !is_special("HTTP") && !is_special("git"));
}

#[test]
fn a_text_without_a_scheme_needs_a_base_that_takes_it() {
    assert_eq!(parse("a", None), Err(Error::NoBase));
    let opaque = parse("mailto:x", None).unwrap();
    assert_eq!(parse("a", Some(&opaque)), Err(Error::NoBase));
    assert!(parse("#a", Some(&opaque)).is_ok());
    let base = parse("http://h/", None).unwrap();
    assert_eq!(
        parse("a", Some(&base)).map(|record| record.path),
        Ok(Path::Segments(vec!["a".to_owned()]))
    );
}

#[test]
fn the_control_characters_at_either_end_and_the_breaks_within_are_dropped() {
    assert_eq!(
        prepared(" \u{0}\tht\ntp:x \r\n"),
        "http:x".chars().collect::<Vec<_>>()
    );
    assert!(control_or_space(' ') && control_or_space('\u{1f}') && !control_or_space('!'));
}

#[test]
fn a_drive_letter_is_written_with_a_colon_only_as_the_first_segment() {
    let path = |input: &str| parse(input, None).map(|record| record.path);
    assert_eq!(
        path("file:///c|/x"),
        Ok(Path::Segments(vec!["c:".to_owned(), "x".to_owned()]))
    );
    assert_eq!(
        path("file:///x/c|"),
        Ok(Path::Segments(vec!["x".to_owned(), "c|".to_owned()]))
    );
}

#[test]
fn a_special_url_of_its_base_s_scheme_with_no_slashes_is_read_against_the_base() {
    let base = parse("http://h/a/b", None).unwrap();
    let joined = parse("http:x/", Some(&base)).unwrap();
    assert_eq!(joined.host, Some(Host::Domain("h".to_owned())));
    assert_eq!(
        joined.path,
        Path::Segments(vec!["a".to_owned(), "x".to_owned(), String::new()])
    );
    let other = parse("http://g/y", Some(&base)).unwrap();
    assert_eq!(other.host, Some(Host::Domain("g".to_owned())));
}

#[test]
fn an_opaque_path_ends_where_its_query_its_fragment_or_the_text_does() {
    let path = |input: &str| parse(input, None).map(|record| record.path);
    for (input, written) in [
        ("mailto:a b", "a b"),
        ("mailto:a b ?q", "a b%20"),
        ("mailto:a #f", "a%20"),
        ("mailto:\u{e9}", "%C3%A9"),
        ("mailto:", ""),
    ] {
        assert_eq!(path(input), Ok(Path::Opaque(written.to_owned())), "{input}");
    }
}

#[test]
fn each_at_sign_of_a_login_but_the_last_is_written_into_the_password() {
    let input = format!("http://:{}h/", "@".repeat(4096));
    let url = parse(&input, None).unwrap();
    assert_eq!(url.password.expose(), &"%40".repeat(4095));
    assert!(url.username.is_empty());
    let url = parse("http://a@b:c@d:e@h/", None).unwrap();
    assert_eq!(url.username, "a%40b");
    assert_eq!(url.password.expose(), "c%40d%3Ae");
}

#[test]
fn a_password_is_the_url_s_whether_its_host_follows_or_not() {
    let url = parse("http://u:p@h/", None).unwrap();
    assert_eq!(url.password.expose(), "p");
    assert_eq!(parse("http://u:p@/", None), Err(Error::HostMissing));
    let url = parse("http://h/", None).unwrap();
    assert!(url.password.expose().is_empty());
}
