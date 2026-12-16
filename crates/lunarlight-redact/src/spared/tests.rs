//! The references and the values handed.

use super::*;
use crate::testing::{joined, known};

/// No place.
const NONE: [Range<usize>; 0] = [];

fn reading() -> Spared {
    Spared::new(Some(Keys::none().named(&["secret"]))).unwrap()
}

fn handing(values: &[&str]) -> Spared {
    Spared::new(None).unwrap().handing(&known(values)).unwrap()
}

#[test]
fn a_name_is_words_of_capitals_or_of_digits_joined_by_underscores() {
    for name in [
        "A",
        "TOKEN",
        "SERVER_TOKEN",
        "S3_KEY",
        "DISCORD_2_WEBHOOK",
        "OAUTH2",
        "ABCDEFGHIJKLMNO",
        "ABCDEFGHIJKLMN5",
        "V_1234567890",
    ] {
        assert!(is_reference(name.as_bytes()), "{name}");
    }
    for value in [
        "",
        "token",
        "Token",
        "SERVER_token",
        "2FA_KEY",
        "2_KEY",
        "_TOKEN",
        "TOKEN_",
        "SERVER__TOKEN",
        "SERVER-TOKEN",
        "SERVER.TOKEN",
        "S3K",
        "JBSWY3DPEHPK3PXP",
        "ABCDEFGHIJKLMNOP",
        "ABCDEFGHIJKLMNO5",
        "A_1234567890123456",
        "SERVER TOKEN",
    ] {
        assert!(!is_reference(value.as_bytes()), "{value}");
    }
}

#[test]
fn a_name_is_at_most_sixty_four_bytes() {
    let words = |count: usize| vec!["ABCDEFG"; count].join("_");
    // Eight words of seven and the seven between them are 63.
    let longest = format!("{}A", words(8));
    assert_eq!(longest.len(), LONGEST_REFERENCE);
    assert!(is_reference(longest.as_bytes()));
    let longer = format!("{}_A", words(8));
    assert!(!is_reference(longer.as_bytes()));
}

#[test]
fn a_value_stands_alone_where_nothing_that_goes_on_one_is_beside_it() {
    let text = b" T ";
    assert!(alone(text, &(1..2)));
    assert!(alone(b"T", &(0..1)));
    for sign in GLUED.bytes().chain(*b"a0Z") {
        let before = [sign, b'T'];
        let after = [b'T', sign];
        assert!(!alone(&before, &(1..2)), "{}", char::from(sign));
        assert!(!alone(&after, &(0..1)), "{}", char::from(sign));
    }
    // `=` ends the key before a value, and pads Base64 after one.
    assert!(alone(b"token=T", &(6..7)));
    assert!(!alone(b"T=", &(0..1)));
    for sign in *b"\"'<>()[]{},;&!?# \t\n" {
        assert!(alone(&[sign, b'T', sign], &(1..2)), "{}", char::from(sign));
    }
}

#[test]
fn a_scheme_before_a_value_is_left_with_it() {
    let at = |text: &str, value: &str| {
        let start = text.rfind(value).unwrap();
        with_scheme(text.as_bytes(), &(start..start + value.len()))
    };
    assert_eq!(at("Authorization: Bearer T", "T"), 15);
    assert_eq!(at("Bearer T", "T"), 0);
    assert_eq!(at("authorization: bEaReR \t T", "T"), 15);
    assert_eq!(at("Authorization: Basic T", "T"), 15);
    assert_eq!(at("Authorization: DPoP T", "T"), 15);
    assert_eq!(at("Authorization: Token T", "T"), 21);
    assert_eq!(at("Authorization: BearerT", "T"), 21);
    assert_eq!(at("x9Bearer T", "T"), 9);
    assert_eq!(at("x-Bearer T", "T"), 2);
    assert_eq!(at("T", "T"), 0);
    assert_eq!(at(" T", "T"), 1);
}

#[test]
fn a_range_is_held_only_within_one_place() {
    let places = Places::new(vec![10..20, 0..5, 12..30, 40..41]);
    for held in [0..5, 1..4, 10..20, 12..30, 15..29, 40..41] {
        assert!(places.hold(&held), "{held:?}");
    }
    for loose in [
        0..6,
        5..6,
        9..12,
        10..30,
        20..31,
        30..31,
        39..41,
        40..42,
        50..51,
    ] {
        assert!(!places.hold(&loose), "{loose:?}");
    }
    assert!(!Places::default().hold(&(0..1)));
    // One place may hold a range that a later one, within it, does not.
    assert!(Places::new(vec![0..50, 10..20]).hold(&(15..40)));
}

#[test]
fn a_name_is_spared_only_under_a_key_of_the_references() {
    let spared = reading();
    assert!(spared.is_named("secret", b"SERVER_TOKEN"));
    assert!(spared.is_named("SECRET", b"SERVER_TOKEN"));
    assert!(!spared.is_named("client_secret", b"SERVER_TOKEN"));
    assert!(!spared.is_named("secret", b"server_token"));
    assert!(
        !Spared::new(None)
            .unwrap()
            .is_named("secret", b"SERVER_TOKEN")
    );
    assert!(!named(
        Some(&Keys::none().named(&["secret"])),
        b"\xff",
        b"A"
    ));
}

#[test]
fn a_document_keeps_a_name_a_marker_or_a_value_handed() {
    let spared = reading().handing(&known(&["t0ken"])).unwrap();
    assert!(spared.spares("secret", "SERVER_TOKEN"));
    assert!(spared.spares("token", "t0ken"));
    assert!(!spared.spares("token", "t0kens"));
    assert!(!spared.spares("token", " t0ken"));
    assert!(spared.spares("authorization", "Bearer [REDACTED:SERVER_TOKEN]"));
    assert!(spared.spares("token", "[REDACTED:SERVER_TOKEN]"));
    assert!(!spared.spares("token", "x [REDACTED:SERVER_TOKEN]"));
    assert!(!spared.spares("token", "[REDACTED:SERVER_TOKEN] x"));
    assert!(!spared.spares("token", "[REDACTED:server]"));
    assert!(!spared.spares("token", ""));
    let unread = handing(&["t0ken"]);
    assert!(!unread.spares("secret", "SERVER_TOKEN"));
    assert!(!unread.spares("token", "[REDACTED:SERVER_TOKEN]"));
}

#[test]
fn a_marker_names_a_secret_where_it_stands_alone_with_a_name_in_it() {
    let spared = reading();
    let found = |text: &str| spared.names(text.as_bytes());
    assert_eq!(found("Authorization: Bearer [REDACTED:A_B]"), vec![15..36]);
    assert_eq!(found("x: [REDACTED:A] [REDACTED:B]"), vec![3..15, 16..28]);
    assert_eq!(found("x: [REDACTED:A]b"), NONE);
    assert_eq!(found("x: b[REDACTED:A]"), NONE);
    assert_eq!(found("x: [REDACTED:a]"), NONE);
    assert_eq!(found(&joined("x: [REDACTED:AKIA<>IOSFODNN7EXAMPLE]")), NONE);
    assert_eq!(found("x: [REDACTED]"), NONE);
    assert_eq!(found(&format!("[REDACTED:{}]", "A".repeat(65))), NONE);
    assert_eq!(Spared::new(None).unwrap().names(b"x: [REDACTED:A]"), NONE);
    // A marker that names a secret is spelled as the secret crate shows one.
    let shown = lunarlight_secret::redaction(Some("A"));
    assert_eq!(found(&shown), vec![0..shown.len()]);
}

#[test]
fn a_value_handed_is_found_where_it_stands_alone_overlapping_others() {
    let spared = handing(&["abab", "ba"]);
    assert!(spared.hands());
    assert_eq!(spared.handed_in(b"abab"), vec![0..4]);
    assert_eq!(spared.handed_in(b"x ba ababab"), vec![2..4]);
    assert_eq!(
        spared.handed_in(b"Authorization: Bearer abab"),
        vec![15..26]
    );
    assert_eq!(Spared::default().handed_in(b"abab"), NONE);
}

#[test]
fn a_blank_value_or_one_of_several_lines_is_not_handed() {
    let spared = handing(&["", " \t", "a\nb", "a\rb"]);
    assert!(!spared.hands());
    assert_eq!(spared.handed_in(b"a\nb"), NONE);
    let one = handing(&["", "a\nb", "c"]);
    assert_eq!(one.handed_in(b"a\nb c"), vec![4..5]);
}

#[test]
fn handing_keeps_the_references_and_replaces_the_values() {
    let first = reading().handing(&known(&["one"])).unwrap();
    let second = first.handing(&known(&["two"])).unwrap();
    assert!(second.references().is_some());
    assert_eq!(second.handed_in(b"one"), NONE);
    assert_eq!(second.handed_in(b"two"), vec![0..3]);
}

#[test]
fn its_debug_counts_the_values_handed_and_shows_none() {
    let shown = format!(
        "{:?}",
        reading().handing(&known(&["hunter2hunter2"])).unwrap()
    );
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("handed: 1"), "{shown}");
    assert!(shown.contains("secret"), "{shown}");
}
