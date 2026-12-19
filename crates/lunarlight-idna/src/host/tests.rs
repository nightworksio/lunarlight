use super::*;

/// The fault `text` is refused for, read as a resolver reads a name, its
/// root's dot taken.
fn refused(text: &str) -> (Fault, usize) {
    check(text, Rules::new().rooted()).unwrap_err()
}

#[test]
fn a_name_of_letters_digits_and_hyphens_is_one() {
    for text in [
        "localhost",
        "api.example",
        "API.Example",
        "a-1.b2",
        "xn--bcher-kva.example",
        "1.example",
        "a.1b",
        "api.0xg",
    ] {
        assert_eq!(check(text, Rules::new()), Ok(()), "{text}");
        assert_eq!(check(text, Rules::new().rooted()), Ok(()), "{text}");
        assert!(is_host_name(text), "{text}");
    }
}

#[test]
fn what_is_not_a_name_is_refused_with_its_kind_and_place() {
    for (text, fault, at) in [
        ("", Fault::Empty, 0),
        (".", Fault::Empty, 0),
        (".lead", Fault::EmptyLabel, 0),
        ("a..b", Fault::EmptyLabel, 2),
        ("trail..", Fault::EmptyLabel, 6),
        ("-a", Fault::Hyphen, 0),
        ("a-", Fault::Hyphen, 1),
        ("ok.-a.b", Fault::Hyphen, 3),
        ("ok.a-.b", Fault::Hyphen, 4),
        ("-", Fault::Hyphen, 0),
        ("*", Fault::Character, 0),
        ("a.*.b", Fault::Character, 2),
        ("**.a", Fault::Character, 0),
        ("1.2.3.4:80", Fault::Character, 7),
        ("door:80", Fault::Character, 4),
        ("[::1]", Fault::Character, 0),
        ("a_b.example", Fault::Character, 1),
        ("bücher.example", Fault::Character, 1),
        ("a b", Fault::Character, 1),
        ("a\u{0}b", Fault::Character, 1),
        ("1.2.3.4", Fault::Numeric, 6),
        ("10.1", Fault::Numeric, 3),
        ("10.1.", Fault::Numeric, 3),
        ("123", Fault::Numeric, 0),
        ("api.0x7f", Fault::Numeric, 4),
        ("api.0X7F", Fault::Numeric, 4),
        ("api.0x", Fault::Numeric, 4),
    ] {
        assert_eq!(refused(text), (fault, at), "{text:?}");
    }
}

#[test]
fn the_first_fault_from_the_left_is_named() {
    assert_eq!(refused("-a.b_c"), (Fault::Hyphen, 0));
    assert_eq!(refused("a_.b-"), (Fault::Character, 1));
    assert_eq!(refused("a-.b_"), (Fault::Hyphen, 1));
    assert_eq!(refused("a..1"), (Fault::EmptyLabel, 2));
    assert_eq!(refused("a.b_.1"), (Fault::Character, 3));
}

#[test]
fn a_label_is_at_most_63_bytes() {
    let longest = "a".repeat(MOST_LABEL_BYTES);
    assert_eq!(check(&longest, Rules::new()), Ok(()));
    let longer = "a".repeat(MOST_LABEL_BYTES + 1);
    assert_eq!(refused(&longer), (Fault::LabelTooLong, 63));
    assert_eq!(refused(&format!("x.{longer}")), (Fault::LabelTooLong, 65));
    assert_eq!(refused(&format!("{longest}_")), (Fault::LabelTooLong, 63));
    assert_eq!(refused(&format!("{longest}-")), (Fault::LabelTooLong, 63));
}

#[test]
fn a_name_is_at_most_253_bytes_without_its_root() {
    let label = "a".repeat(MOST_LABEL_BYTES);
    // Labels of 63, 63, 63 and 61 bytes and three dots make 253.
    let longest = format!("{label}.{label}.{label}.{}", "a".repeat(61));
    assert_eq!(longest.len(), MOST_BYTES);
    assert_eq!(check(&longest, Rules::new()), Ok(()));
    assert_eq!(check(&format!("{longest}."), Rules::new().rooted()), Ok(()));
    assert_eq!(refused(&format!("{longest}a")), (Fault::TooLong, 253));
    assert_eq!(refused(&format!("{longest}a.")), (Fault::TooLong, 253));
    assert_eq!(refused(&"_".repeat(300)), (Fault::TooLong, 253));
    // A length is in bytes: a character beyond ASCII is two of them.
    assert_eq!(refused(&"é".repeat(127)), (Fault::TooLong, 253));
    assert_eq!(
        check(&format!("{longest}."), Rules::new()),
        Err((Fault::TooLong, 253))
    );
}

#[test]
fn the_root_s_dot_is_taken_where_the_rules_take_it_and_only_one() {
    assert_eq!(check("api.example.", Rules::new().rooted()), Ok(()));
    assert_eq!(
        check("api.example.", Rules::new()),
        Err((Fault::EmptyLabel, 12))
    );
    assert!(!is_host_name("api.example."));
    assert_eq!(refused("api.example.."), (Fault::EmptyLabel, 12));
    assert_eq!(check(".", Rules::new()), Err((Fault::EmptyLabel, 0)));
}

#[test]
fn a_wildcard_is_the_first_label_of_a_longer_name_where_the_rules_take_it() {
    let wild = Rules::new().wildcard();
    for text in ["*.example", "*.a.b", "*.xn--bcher-kva.example"] {
        assert_eq!(check(text, wild), Ok(()), "{text}");
        assert_eq!(
            check(text, Rules::new()),
            Err((Fault::Character, 0)),
            "{text}"
        );
    }
    for (text, fault, at) in [
        ("*", Fault::Character, 0),
        ("*.", Fault::EmptyLabel, 2),
        ("a.*", Fault::Character, 2),
        ("a.*.b", Fault::Character, 2),
        ("**.a", Fault::Character, 0),
        ("*a.b", Fault::Character, 0),
        ("*.*.b", Fault::Character, 2),
        ("*.10", Fault::Numeric, 2),
        ("*.-a", Fault::Hyphen, 2),
    ] {
        assert_eq!(check(text, wild), Err((fault, at)), "{text:?}");
    }
    assert_eq!(
        check("*.example.", wild.rooted()),
        Ok(()),
        "a wildcard with the root's dot"
    );
    assert_eq!(check("*.", wild.rooted()), Err((Fault::Character, 0)));
    let label = "a".repeat(MOST_LABEL_BYTES);
    let longest = format!("*.{label}.{label}.{label}.{}", "a".repeat(59));
    assert_eq!(longest.len(), MOST_BYTES);
    assert_eq!(check(&longest, wild), Ok(()));
    assert_eq!(
        check(&format!("{longest}a"), wild),
        Err((Fault::TooLong, 253))
    );
}

#[test]
fn a_number_is_digits_or_0x_and_hexadecimal_digits() {
    for label in ["", "0", "123", "0x", "0X", "0x7f", "0XAbC"] {
        assert!(is_number(label), "{label:?}");
    }
    for label in ["a", "1a", "0xg", "x7f", "00x1", "1-2"] {
        assert!(!is_number(label), "{label:?}");
    }
}

#[test]
fn a_fault_says_its_kind_and_what_is_wrong() {
    let mut sentences = std::collections::BTreeSet::new();
    for (fault, kind, said) in [
        (Fault::Empty, "empty", "is empty"),
        (Fault::TooLong, "too_long", "is longer than a name is"),
        (Fault::EmptyLabel, "empty_label", "has an empty label"),
        (
            Fault::LabelTooLong,
            "label_too_long",
            "has a label longer than a label is",
        ),
        (
            Fault::Character,
            "character",
            "holds a character other than a letter, digit, hyphen or dot",
        ),
        (
            Fault::Hyphen,
            "hyphen",
            "has a label that begins or ends with a hyphen",
        ),
        (
            Fault::Numeric,
            "numeric",
            "ends in a number, which is read as an address",
        ),
    ] {
        assert_eq!(fault.kind(), kind);
        assert_eq!(fault.to_string(), format!("the host name {said}"));
        assert!(sentences.insert(said));
    }
}

#[test]
fn the_rules_are_the_grammar_alone_unless_a_caller_adds_one() {
    assert_eq!(Rules::default(), Rules::new());
    assert_ne!(Rules::new().rooted(), Rules::new());
    assert_ne!(Rules::new().wildcard(), Rules::new());
}
