use lunarlight_testkit::FakeRandom;

use super::*;

#[test]
fn a_name_every_host_takes_is_a_name() {
    for name in [
        "mail",
        "a",
        "fetch-2",
        "0-pages",
        &"q".repeat(MOST_NAME_BYTES),
    ] {
        let queue = QueueName::new(name).unwrap();
        assert_eq!(queue.as_str(), name);
        assert_eq!(queue.to_string(), name);
    }
}

#[test]
fn a_name_some_host_refuses_is_refused_with_why_and_where() {
    let refused = |name: &str| {
        let misnamed = QueueName::new(name).unwrap_err();
        (misnamed.kind(), misnamed.at())
    };
    assert_eq!(refused(""), ("empty", 0));
    assert_eq!(refused(&"q".repeat(MOST_NAME_BYTES + 1)), ("too_long", 63));
    assert_eq!(refused("-mail"), ("character", 0));
    assert_eq!(refused("Mail"), ("character", 0));
    assert_eq!(refused("mail_out"), ("character", 4));
    assert_eq!(refused("mail.fifo"), ("character", 4));
    assert_eq!(refused("mail box"), ("character", 4));
    assert_eq!(refused("maïl"), ("character", 2));
}

#[test]
fn a_refusal_says_what_it_refused_and_quotes_none_of_it() {
    let empty = QueueName::new("").unwrap_err();
    assert_eq!(empty.reason(), MisnamedKind::Empty);
    assert_eq!(empty.to_string(), "a queue's name is empty");
    let long = MessageId::new(&"k".repeat(MOST_ID_BYTES + 1)).unwrap_err();
    assert_eq!(long.reason(), MisnamedKind::TooLong);
    assert_eq!(long.to_string(), "a message's id is longer than 128 bytes");
    let spaced = MessageId::new("tok 4f9a").unwrap_err();
    assert_eq!(spaced.reason(), MisnamedKind::Character);
    assert_eq!(
        spaced.to_string(),
        "a message's id may not hold the byte at 3"
    );
    assert_eq!(
        lunarlight_said::Says::said(&empty).json(),
        r#"{"id":"queue.misnamed.empty","arguments":{"name":{"id":"queue.named.queue","arguments":{}}}}"#
    );
    assert_eq!(
        lunarlight_said::Says::said(&long).json(),
        r#"{"id":"queue.misnamed.too_long","arguments":{"name":{"id":"queue.named.id","arguments":{}},"most":128}}"#
    );
    assert_eq!(
        lunarlight_said::Says::said(&spaced).json(),
        r#"{"id":"queue.misnamed.character","arguments":{"name":{"id":"queue.named.id","arguments":{}},"at":3}}"#
    );
    assert!(!format!("{spaced:?}").contains("4f9a"));
}

#[test]
fn an_id_is_printable_ascii_up_to_what_sqs_keeps() {
    let punctuated = "delivery:72d4/a!~{x}";
    assert_eq!(MessageId::new(punctuated).unwrap().as_str(), punctuated);
    let longest = "k".repeat(MOST_ID_BYTES);
    assert_eq!(MessageId::new(&longest).unwrap().to_string(), longest);
    assert_eq!(MessageId::new("").unwrap_err().kind(), "empty");
    assert_eq!(MessageId::new("a\tb").unwrap_err().at(), 1);
    assert_eq!(MessageId::new("é").unwrap_err().at(), 0);
    assert_eq!(MessageId::new("a\u{7f}").unwrap_err().at(), 1);
}

#[test]
fn a_drawn_id_is_a_version_4_uuid_of_the_draw() {
    let random = FakeRandom::of([0xAB; 16]);
    let id = MessageId::drawn(&random).unwrap();
    assert_eq!(id.as_str(), "abababab-abab-4bab-abab-abababababab");
}

#[test]
fn no_id_is_made_up_where_nothing_can_be_drawn() {
    let random = FakeRandom::of([0; 15]);
    assert!(MessageId::drawn(&random).is_err());
}

#[test]
fn each_kind_has_its_name() {
    assert_eq!(MisnamedKind::Empty.name(), "empty");
    assert_eq!(MisnamedKind::TooLong.name(), "too_long");
    assert_eq!(MisnamedKind::Character.name(), "character");
}
