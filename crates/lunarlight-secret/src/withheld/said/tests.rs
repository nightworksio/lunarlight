use lunarlight_said::{Argument, List, Message, Name, Whole};

use super::*;

/// A stand-in for a credential, assembled so that no value that reads as one
/// is in this source.
fn credential() -> String {
    ["abcdef", "1234", "567890"].concat()
}

/// An address with a credential in it.
fn address() -> String {
    format!("https://ana:{}@indexer.example/api", credential())
}

const SHOWN: &str = "https://[REDACTED]@indexer.example/api";

/// What `message` says in English and as JSON, neither of which, nor its
/// `Debug`, holds the credential.
fn kept(message: &Message<'_>) -> (String, String) {
    let (english, kept) = QuotedSaid::of(message);
    let json = kept.said().json();
    for shown in [&english, &json, &format!("{kept:?}")] {
        assert!(!shown.contains(&credential()), "{shown}");
    }
    (english, json)
}

#[test]
fn a_credential_in_an_argument_is_withheld_from_what_is_said_too() {
    let address = address();
    let text = Message::new("acme.a", format!("{address} refused order 7"))
        .public("address", address.as_str())
        .public("order", Whole::from(7_u8));
    assert_eq!(
        kept(&text),
        (
            format!("{SHOWN} refused order 7"),
            format!(r#"{{"id":"acme.a","arguments":{{"address":"{SHOWN}","order":7}}}}"#)
        )
    );
    let tried = ["https://one.example/a".to_owned(), address.clone()];
    let list = Message::new("acme.b", format!("tried {}", List::of(&tried)))
        .public("tried", List::of(&tried));
    let (english, json) = kept(&list);
    assert_eq!(english, format!("tried https://one.example/a and {SHOWN}"));
    assert!(json.contains(&format!(r#"["https://one.example/a","{SHOWN}"]"#)));
    let within = Said::new("acme.inner").public("address", address.as_str());
    let nested =
        Message::new("acme.c", format!("not sent: {address} refused")).public("because", within);
    assert!(kept(&nested).1.contains(SHOWN));
}

/// It is asked for by whoever holds the problem, and leaves in no JSON.
#[test]
fn a_credential_in_a_private_argument_is_withheld_as_well() {
    let address = address();
    let message =
        Message::new("acme.a", format!("{address} refused")).private("address", address.as_str());
    let (_, kept) = QuotedSaid::of(&message);
    let expected = Said::new("acme.a").private("address", SHOWN);
    assert_eq!(kept.said(), &expected);
}

/// Neither the name nor the value reads as a credential apart.
#[test]
fn two_arguments_that_are_a_credential_together_are_both_withheld() {
    let value = credential();
    let message = Message::new("acme.a", format!("worker refused: api_key={value}"))
        .public("name", "api_key")
        .public("value", value.as_str())
        .public("at", Whole::from(2_u8))
        .public("kind", Name::of("worker"));
    let (english, kept) = QuotedSaid::of(&message);
    assert_eq!(english, "worker refused: api_key=[REDACTED]");
    let expected = Said::new("acme.a")
        .public("name", Argument::Withheld)
        .public("value", Argument::Withheld)
        .public("at", Argument::Withheld)
        .public("kind", Name::of("worker"));
    assert_eq!(kept.said(), &expected);
    assert_eq!(format!("{kept:?}"), format!("{expected:?}"));
}

#[test]
fn a_message_with_no_credential_is_kept_to_the_letter() {
    let two = Message::new("acme.a", "one\r\ntwo\n".to_owned()).public("text", "one\r\ntwo\n");
    let (english, kept) = QuotedSaid::of(&two);
    assert_eq!(
        (english.as_str(), kept.said()),
        ("one\r\ntwo\n", &two.said())
    );
    // With no argument, no other system said a word of it.
    let fixed = Message::plain("acme.b", "send api_key=yours with it");
    let (english, kept) = QuotedSaid::of(&fixed);
    assert_eq!(english, "send api_key=yours with it");
    let say = |_: &Said<'_>| Some("stuur api_key=jouwe mee".to_owned());
    assert_eq!(kept.told(&say).as_deref(), Some("stuur api_key=jouwe mee"));
}

#[test]
fn what_is_told_in_other_words_is_withheld_as_the_english_is() {
    let value = credential();
    let message =
        Message::new("acme.a", format!("{value} is no key")).public("value", value.clone());
    let (_, kept) = QuotedSaid::of(&message);
    let say = |_: &Said<'_>| Some(format!("geen sleutel: api_key={value}"));
    assert_eq!(
        kept.told(&say).as_deref(),
        Some("geen sleutel: api_key=[REDACTED]")
    );
    let plain = |_: &Said<'_>| Some("geen\r\nsleutel".to_owned());
    assert_eq!(kept.told(&plain).as_deref(), Some("geen\r\nsleutel"));
    assert_eq!(kept.told(&|_| None), None);
}
