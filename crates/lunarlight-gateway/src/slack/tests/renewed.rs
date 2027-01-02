//! When a connection is taken over from by the next.

use super::*;

#[test]
fn the_next_connection_is_asked_for_before_slack_ends_the_one_held() {
    let mut session = connected();
    session.received(at(1_000), FIRST, &lasting(3_600)).unwrap();
    // An hour from the greeting, less five minutes.
    let renew = 1_000 + 3_300_000;
    assert_eq!(session.deadline(), Some(at(renew)));
    assert_eq!(session.tick(at(renew - 1)), []);
    assert!(matches!(
        session.tick(at(renew)).as_slice(),
        [Effect::Open(_)]
    ));
    assert_eq!(session.deadline(), None, "asking, it waits on the answer");
    assert_eq!(session.tick(at(renew + 1)), [], "it asks once");
    let effects = session.answered(at(renew + 100), &Ok(opened()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::Connect { link, .. }] if *link == SECOND
    ));
    assert_eq!(session.deadline(), Some(at(renew + 10_100)));
    // Both connections deliver while the second opens, and the first
    // acknowledges.
    let envelope = r#"{"envelope_id": "e1", "type": "events_api"}"#;
    for link in [FIRST, SECOND] {
        let effects = session.received(at(renew + 200), link, envelope).unwrap();
        assert!(matches!(effects.as_slice(), [Effect::Envelope(_)]));
    }
    assert_eq!(
        session.received(at(renew + 200), Link::new(9), envelope),
        Ok(vec![]),
        "a frame over a connection the session never held, while the next opens"
    );
    assert!(matches!(
        session.acknowledge("e1", None).unwrap().as_slice(),
        [Effect::Send { link, .. }] if *link == FIRST
    ));
    assert_eq!(
        session.received(at(renew + 300), SECOND, &lasting(3_600)),
        Ok(vec![
            close(FIRST),
            Effect::Hello {
                connections: Some(1)
            }
        ])
    );
    assert!(matches!(
        session.acknowledge("e1", None).unwrap().as_slice(),
        [Effect::Send { link, .. }] if *link == SECOND
    ));
    assert_eq!(
        session.received(at(renew + 400), FIRST, envelope),
        Ok(vec![]),
        "the old connection's last frames are not read"
    );
    assert_eq!(session.closed(at(renew + 400), FIRST, None), []);
    assert_eq!(session.deadline(), Some(at(renew + 300 + 3_300_000)));
}

#[test]
fn a_greeting_while_the_next_is_asked_for_asks_for_no_more() {
    let mut session = connected();
    session.received(at(0), FIRST, &lasting(3_600)).unwrap();
    let renew = 3_300_000;
    session.tick(at(renew));
    // Slack greets the one held again, saying how long it lasts, while the
    // session waits on the answer.
    session
        .received(at(renew + 10), FIRST, &lasting(3_600))
        .unwrap();
    assert_eq!(session.deadline(), None, "asking, it waits on the answer");
    assert_eq!(session.tick(at(renew + 10 + 3_300_000)), []);
}

#[test]
fn a_connection_is_held_for_an_hour_at_most_whatever_slack_says_of_it() {
    let unsaid = [
        r#"{"type": "hello"}"#,
        r#"{"type": "hello", "debug_info": 1}"#,
        r#"{"type": "hello", "debug_info": {"approximate_connection_time": "1"}}"#,
    ];
    // When the next is asked for, in seconds from the greeting.
    for (greeting, renewed) in [
        // Too short to renew: left for Slack to end, and renewed where it
        // has not.
        (lasting(0), 3_300),
        (lasting(599), 3_300),
        (lasting(600), 300),
        (lasting(1_000), 700),
        (lasting(3_599), 3_299),
        (lasting(3_601), 3_300),
        (lasting(18_060), 3_300),
        (lasting(u64::MAX), 3_300),
    ]
    .into_iter()
    .chain(unsaid.map(|greeting| (greeting.to_owned(), 3_300)))
    {
        let mut session = connected();
        session.received(at(10), FIRST, &greeting).unwrap();
        let renewed = renewed * 1_000 + 10;
        assert_eq!(session.deadline(), Some(at(renewed)), "{greeting}");
    }
}

/// When a session under `settings` renews a connection greeted at once by
/// `greeting`, in milliseconds.
fn renewed_under(settings: Settings, greeting: &str) -> i64 {
    let mut session = session_with(settings);
    session.start();
    session.answered(at(0), &Ok(opened()));
    session.received(at(0), FIRST, greeting).unwrap();
    session.deadline().unwrap().as_millisecond()
}

#[test]
fn the_longest_a_connection_is_held_is_the_callers_from_ten_minutes_on() {
    let within = |lasts: Duration| {
        let settings = Settings::new().lasts_at_most(lasts);
        [r#"{"type": "hello"}"#, &lasting(3_600)]
            .map(|greeting| renewed_under(settings.clone(), greeting))
    };
    // Five minutes before the end, or halfway where that is sooner.
    assert_eq!(within(Duration::from_mins(30)), [1_500_000, 1_500_000]);
    assert_eq!(within(Duration::from_hours(5)), [17_700_000, 3_300_000]);
    for short in [Duration::ZERO, Duration::from_mins(9), SHORTEST_LIFETIME] {
        assert_eq!(within(short), [300_000, 300_000], "{short:?}");
    }
    let to_the_end = Settings::new().renew_before(Duration::ZERO);
    assert_eq!(renewed_under(to_the_end, &lasting(3_600)), 3_600_000);
}

#[test]
fn a_connection_that_died_without_a_word_is_replaced_and_serves_until_then() {
    let mut session = connected();
    session
        .received(at(0), FIRST, r#"{"type": "hello"}"#)
        .unwrap();
    let renew = 3_300_000;
    assert!(matches!(
        session.tick(at(renew)).as_slice(),
        [Effect::Open(_)]
    ));
    session.answered(at(renew + 10), &Ok(opened()));
    assert!(matches!(
        session.acknowledge("e1", None).unwrap().as_slice(),
        [Effect::Send { link, .. }] if *link == FIRST
    ));
    let greeted = session.received(at(renew + 20), SECOND, r#"{"type": "hello"}"#);
    let hello = Effect::Hello { connections: None };
    assert_eq!(greeted.unwrap(), [close(FIRST), hello]);
    assert_eq!(session.deadline(), Some(at(renew + 20 + renew)));
}
