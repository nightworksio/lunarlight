use lunarlight_testkit::Seeded;

use super::*;

#[test]
fn a_word_starts_where_the_case_changes_into_a_capital() {
    let cases: &[(&str, &[&str])] = &[
        ("userId", &["user", "Id"]),
        ("UserId", &["User", "Id"]),
        ("userID", &["user", "ID"]),
        ("HTTPServer", &["HTTP", "Server"]),
        ("XMLHttpRequest", &["XML", "Http", "Request"]),
        ("ABc", &["A", "Bc"]),
        ("aBC", &["a", "BC"]),
        ("OAuth", &["O", "Auth"]),
        ("IPv4Address", &["I", "Pv4", "Address"]),
        ("iOS", &["i", "OS"]),
        ("x", &["x"]),
        ("X", &["X"]),
        ("ALL_CAPS", &["ALL", "CAPS"]),
    ];
    for (text, expected) in cases {
        assert_eq!(&words(text), expected, "{text}");
    }
}

#[test]
fn a_digit_carries_on_its_word_and_starts_none() {
    let cases: &[(&str, &[&str])] = &[
        ("utf8", &["utf8"]),
        ("base64url", &["base64url"]),
        ("HTTP2", &["HTTP2"]),
        ("getHTTP2Response", &["get", "HTTP2", "Response"]),
        ("Int32Array", &["Int32", "Array"]),
        ("Vector3D", &["Vector3D"]),
        ("2fa", &["2fa"]),
        ("2FA", &["2FA"]),
        ("2Fa", &["2", "Fa"]),
        ("3DSecure", &["3D", "Secure"]),
        ("v1.2.3", &["v1", "2", "3"]),
        ("123", &["123"]),
    ];
    for (text, expected) in cases {
        assert_eq!(&words(text), expected, "{text}");
    }
}

#[test]
fn every_character_but_an_ascii_letter_or_digit_parts_words() {
    let cases: &[(&str, &[&str])] = &[
        ("user-id", &["user", "id"]),
        ("user_id", &["user", "id"]),
        ("__init__", &["init"]),
        ("user.name", &["user", "name"]),
        ("$ref", &["ref"]),
        ("@type", &["type"]),
        ("a  b", &["a", "b"]),
        ("caf\u{e9}", &["caf"]),
        ("na\u{ef}ve", &["na", "ve"]),
        ("\u{540d}\u{524d}", &[]),
        ("", &[]),
        ("--", &[]),
        ("end-", &["end"]),
        ("lower\u{130}Upper", &["lower", "Upper"]),
    ];
    for (text, expected) in cases {
        assert_eq!(&words(text), expected, "{text}");
    }
}

#[test]
fn each_casing_joins_the_words_its_way() {
    let cases = [
        (
            "HTTPServer",
            [
                "httpServer",
                "http-server",
                "HttpServer",
                "HTTP_SERVER",
                "http_server",
            ],
        ),
        (
            "user_id",
            ["userId", "user-id", "UserId", "USER_ID", "user_id"],
        ),
        (
            "XMLHttpRequest",
            [
                "xmlHttpRequest",
                "xml-http-request",
                "XmlHttpRequest",
                "XML_HTTP_REQUEST",
                "xml_http_request",
            ],
        ),
        (
            "user 2fa",
            ["user2fa", "user-2fa", "User2fa", "USER_2FA", "user_2fa"],
        ),
        (
            "v1.2 beta",
            [
                "v1_2Beta",
                "v1-2-beta",
                "V1_2Beta",
                "V1_2_BETA",
                "v1_2_beta",
            ],
        ),
        ("x y", ["xY", "x-y", "XY", "X_Y", "x_y"]),
        ("", ["", "", "", "", ""]),
        ("a", ["a", "a", "A", "A", "a"]),
    ];
    for (text, expected) in cases {
        for (casing, expected) in Casing::ALL.into_iter().zip(expected) {
            assert_eq!(casing.of(text), expected, "{text} in {casing:?}");
        }
    }
}

#[test]
fn a_casing_is_named_as_the_vectors_name_it() {
    let names: Vec<&str> = Casing::ALL.iter().map(|casing| casing.name()).collect();
    assert_eq!(
        names,
        ["camel", "kebab", "pascal", "screaming_snake", "snake"]
    );
    for casing in Casing::ALL {
        assert_eq!(Casing::named(casing.name()), Some(casing));
    }
    assert_eq!(Casing::named("Snake"), None);
    assert_eq!(Casing::named(""), None);
}

#[test]
fn a_name_joined_by_marks_splits_back_into_its_words() {
    let pieces = [
        "a", "B", "c", "D", "1", "2", "_", "-", " ", ".", "\u{e9}", "HTTP", "Server", "id", "x9",
    ];
    let mut random = Seeded::new(0x0c0d_e9e0_0c0d_e9e0);
    for _ in 0..5_000 {
        let text = random.text(&pieces);
        let found = words(&text);
        let lower: Vec<String> = found.iter().map(|word| word.to_ascii_lowercase()).collect();
        let upper: Vec<String> = found.iter().map(|word| word.to_ascii_uppercase()).collect();
        for word in &found {
            assert!(!word.is_empty() && word.bytes().all(|byte| byte.is_ascii_alphanumeric()));
        }
        for (casing, expected) in [
            (Casing::Snake, &lower),
            (Casing::Kebab, &lower),
            (Casing::ScreamingSnake, &upper),
        ] {
            let cased = casing.of(&text);
            assert_eq!(&words(&cased), expected, "{text:?} as {cased:?}");
            assert_eq!(casing.of(&cased), cased, "{text:?}");
        }
        for casing in [Casing::Camel, Casing::Pascal] {
            let cased = casing.of(&text);
            assert!(
                cased
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            );
            // Two runs of digits never run into one number.
            let digits: Vec<String> = found
                .iter()
                .flat_map(|word| word.split(|c: char| !c.is_ascii_digit()))
                .filter(|run| !run.is_empty())
                .map(str::to_owned)
                .collect();
            let again: Vec<String> = cased
                .split(|c: char| !c.is_ascii_digit())
                .filter(|run| !run.is_empty())
                .map(str::to_owned)
                .collect();
            assert_eq!(digits, again, "{text:?} as {cased:?}");
        }
    }
}

#[test]
fn what_stands_between_two_words_is_the_casings_and_a_mark_between_two_digits() {
    assert_eq!(Casing::Snake.between("a", "b"), "_");
    assert_eq!(Casing::ScreamingSnake.between("A", "B"), "_");
    assert_eq!(Casing::Kebab.between("a", "b"), "-");
    for casing in [Casing::Camel, Casing::Pascal] {
        assert_eq!(casing.between("user", "Id"), "");
        // Only a digit at each side is kept apart: the last of the one,
        // the first of the other.
        assert_eq!(casing.between("v1", "2"), "_");
        assert_eq!(casing.between("v1", "a2"), "");
        assert_eq!(casing.between("1v", "2"), "");
        assert_eq!(casing.between("v", "2"), "");
        assert_eq!(casing.between("v1", "x"), "");
    }
}
