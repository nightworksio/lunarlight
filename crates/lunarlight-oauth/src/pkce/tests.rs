use lunarlight_testkit::FakeRandom;

use super::*;

/// The 32 octets of RFC 7636, appendix B.
const RFC_7636: [u8; DRAWN_BYTES] = [
    116, 24, 223, 180, 151, 153, 224, 37, 79, 250, 96, 125, 216, 173, 187, 186, 22, 212, 37, 77,
    105, 214, 191, 240, 91, 88, 5, 88, 83, 132, 141, 121,
];

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

#[test]
fn the_verifier_and_challenge_of_rfc_7636_appendix_b() {
    let verifier = Verifier::from_bytes(&RFC_7636);
    assert_eq!(
        verifier.secret().expose(),
        "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    );
    assert_eq!(
        verifier.challenge(),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    let read = Verifier::new(secret("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")).unwrap();
    assert_eq!(read, verifier);
}

#[test]
fn a_verifier_and_a_state_are_drawn_from_the_random_source() {
    let random = FakeRandom::of(RFC_7636.repeat(2));
    assert_eq!(
        Verifier::drawn(&random).unwrap(),
        Verifier::from_bytes(&RFC_7636)
    );
    assert_eq!(
        State::drawn(&random).unwrap().secret().expose(),
        "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    );
    let empty = FakeRandom::of(Vec::new());
    assert_eq!(
        Verifier::drawn(&empty).map(|_| ()),
        Err(Error::new(Reason::Unrandom))
    );
    assert_eq!(
        State::drawn(&empty).map(|_| ()),
        Err(Error::new(Reason::Unrandom))
    );
}

#[test]
fn a_verifier_is_43_to_128_unreserved_characters() {
    for text in ["a".repeat(43), "a".repeat(128), "-._~AZaz09".repeat(5)] {
        assert!(Verifier::new(secret(&text)).is_ok(), "{text}");
    }
    for text in [
        "a".repeat(42),
        "a".repeat(129),
        format!("{}+", "a".repeat(42)),
        format!("{}/", "a".repeat(42)),
        format!("{} ", "a".repeat(42)),
        format!("{}é", "a".repeat(42)),
    ] {
        assert_eq!(
            Verifier::new(secret(&text)),
            Err(Error::new(Reason::Setting)),
            "{text}"
        );
    }
}

#[test]
fn a_state_is_printable_ascii_and_compared_whole() {
    let state = State::new(secret("xyz")).unwrap();
    assert!(state.is("xyz"));
    for other in ["xy", "xyz ", "XYZ", ""] {
        assert!(!state.is(other), "{other}");
    }
    assert!(State::new(secret("a b~")).is_ok());
    assert!(State::new(secret(&"a".repeat(MOST_STATE_CHARS))).is_ok());
    for text in [
        String::new(),
        "a".repeat(MOST_STATE_CHARS + 1),
        "a\nb".to_owned(),
        "é".to_owned(),
        "\u{7f}".to_owned(),
    ] {
        assert_eq!(
            State::new(secret(&text)),
            Err(Error::new(Reason::Setting)),
            "{text:?}"
        );
    }
    assert_eq!(
        State::from_bytes(&RFC_7636).secret().expose(),
        "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    );
}

#[test]
fn neither_is_shown() {
    let verifier = Verifier::from_bytes(&RFC_7636);
    let state = State::from_bytes(&RFC_7636);
    for shown in [format!("{verifier:?}"), format!("{state:?}")] {
        assert!(!shown.contains("dBjftJ"), "{shown}");
    }
}
