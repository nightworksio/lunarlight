use super::*;

#[test]
fn each_urgency_is_written_as_rfc_8030_names_it() {
    let names: Vec<&str> = Urgency::ALL.iter().map(|urgency| urgency.name()).collect();
    assert_eq!(names, ["very-low", "low", "normal", "high"]);
    for urgency in Urgency::ALL {
        assert_eq!(Urgency::named(urgency.name()), Some(urgency));
    }
    assert_eq!(Urgency::named("High"), None);
    assert_eq!(Urgency::default(), Urgency::Normal);
}

#[test]
fn a_topic_is_up_to_32_characters_of_base64url() {
    let longest = "Az09-_".repeat(6)[..MOST_TOPIC_CHARS].to_owned();
    for text in ["upd", "a", longest.as_str()] {
        assert_eq!(Topic::new(text).unwrap().as_str(), text);
    }
    for text in [
        "",
        "a=",
        "with space",
        "dotted.topic",
        "slash/",
        "\u{e9}t\u{e9}",
        &format!("{longest}a"),
    ] {
        assert_eq!(
            Topic::new(text).unwrap_err().reason(),
            Kind::Topic,
            "{text}"
        );
    }
}

#[test]
fn a_message_is_of_normal_urgency_under_no_topic_and_not_padded() {
    let message = Message::new(b"hello", Duration::from_secs(60));
    assert_eq!(message.payload(), Some(b"hello".as_slice()));
    assert_eq!(message.ttl(), Duration::from_secs(60));
    assert_eq!(message.urgency(), Urgency::Normal);
    assert_eq!(message.topic(), None);
    assert_eq!(message.padding(), 0);
    let asked = message
        .with_urgency(Urgency::High)
        .with_topic(Topic::new("upd").unwrap())
        .padded(7);
    assert_eq!(asked.urgency(), Urgency::High);
    assert_eq!(asked.topic().map(Topic::as_str), Some("upd"));
    assert_eq!(asked.padding(), 7);
}

#[test]
fn a_wake_has_no_payload() {
    let wake = Message::wake(Duration::from_secs(30));
    assert_eq!(wake.payload(), None);
    assert_eq!(wake.ttl(), Duration::from_secs(30));
}

#[test]
fn it_shows_its_payload_by_its_length() {
    let shown = format!("{:?}", Message::new(b"a secret", Duration::from_secs(1)));
    assert!(shown.contains("payload: Some(8)"), "{shown}");
    assert!(!shown.contains("secret"), "{shown}");
}

#[test]
fn it_is_kept_for_whole_seconds_up_to_2_to_the_31() {
    let seconds = |ttl: Duration| Message::wake(ttl).seconds().map_err(|error| error.reason());
    assert_eq!(seconds(Duration::ZERO), Ok(0));
    assert_eq!(seconds(Duration::from_millis(1999)), Ok(1));
    assert_eq!(seconds(Duration::from_secs(MOST_TTL)), Ok(MOST_TTL));
    assert_eq!(seconds(Duration::from_secs(MOST_TTL + 1)), Err(Kind::Ttl));
    assert_eq!(seconds(Duration::MAX), Err(Kind::Ttl));
}
