use std::time::Duration;

use super::*;

/// What a whole stream fed in `chunks` dispatches, and how it ends.
fn fed(limits: Limits, chunks: &[&[u8]]) -> (Vec<Event>, Result<(), Error>, Reconnect) {
    let mut parser = Parser::new(limits);
    let mut events = Vec::new();
    let mut outcome = Ok(());
    for chunk in chunks {
        outcome = parser.feed(chunk, &mut events);
        if outcome.is_err() {
            break;
        }
    }
    (events, outcome, parser.finish())
}

/// The events of a stream fed whole, with the default limits.
fn read(stream: &[u8]) -> Vec<(String, String, Option<String>)> {
    let (events, outcome, _) = fed(Limits::default(), &[stream]);
    assert_eq!(outcome, Ok(()));
    events.iter().map(shown).collect()
}

fn shown(event: &Event) -> (String, String, Option<String>) {
    (
        event.name().to_owned(),
        event.data().to_owned(),
        event.id().map(str::to_owned),
    )
}

fn message(data: &str) -> (String, String, Option<String>) {
    ("message".to_owned(), data.to_owned(), None)
}

#[test]
fn an_event_is_its_name_data_and_id() {
    assert_eq!(
        read(b"id: 1\nevent: status\ndata: {}\n\n"),
        [("status".to_owned(), "{}".to_owned(), Some("1".to_owned()))]
    );
}

#[test]
fn an_event_without_a_name_is_a_message_and_without_an_id_has_none() {
    assert_eq!(read(b"data: x\n\n"), [message("x")]);
    assert_eq!(read(b"event:\ndata: x\n\n"), [message("x")]);
}

#[test]
fn lines_of_data_join_with_a_line_feed() {
    assert_eq!(read(b"data: a\ndata: b\n\n"), [message("a\nb")]);
}

#[test]
fn each_line_ending_ends_a_line() {
    for ending in [&b"\r\n"[..], b"\r", b"\n"] {
        let stream = [&b"id: 2"[..], b"data:  spaced", b"", b": next"].join(ending);
        assert_eq!(
            read(&stream),
            [(
                "message".to_owned(),
                " spaced".to_owned(),
                Some("2".to_owned())
            )]
        );
    }
}

#[test]
fn a_carriage_return_and_line_feed_split_across_chunks_end_one_line() {
    let (events, _, _) = fed(
        Limits::default(),
        &[b"data: a\r", b"\n", b"data: b\r", b"\n\r", b"\n"],
    );
    assert_eq!(
        events.iter().map(shown).collect::<Vec<_>>(),
        [message("a\nb")]
    );
}

#[test]
fn a_carriage_return_at_the_end_of_a_chunk_ends_its_line_at_once() {
    let mut parser = Parser::new(Limits::default());
    let mut events = Vec::new();
    assert_eq!(parser.feed(b"data: a\n\r", &mut events), Ok(()));
    assert_eq!(events.iter().map(shown).collect::<Vec<_>>(), [message("a")]);
    assert_eq!(parser.feed(b"", &mut events), Ok(()));
    assert_eq!(parser.feed(b"\ndata: b\n\n", &mut events), Ok(()));
    assert_eq!(
        events.iter().map(shown).collect::<Vec<_>>(),
        [message("a"), message("b")]
    );
}

#[test]
fn a_carriage_return_alone_ends_a_line_and_two_end_an_event() {
    assert_eq!(read(b"data: one\r\rdata: two\r"), [message("one")]);
}

#[test]
fn a_comment_and_an_unknown_field_carry_nothing() {
    assert_eq!(
        read(b": heartbeat\n\nretry: x\nfield\ndata : no\nDATA: no\ndata: y\n\n"),
        [message("y")]
    );
}

#[test]
fn a_blank_line_with_nothing_gathered_is_no_event_and_forgets_the_name() {
    assert_eq!(
        read(b"\n\nevent: status\n\ndata: one\n\n"),
        [message("one")]
    );
}

#[test]
fn a_field_with_no_colon_or_no_value_has_an_empty_value() {
    assert_eq!(read(b"data\ndata: one\n\n"), [message("\none")]);
    assert_eq!(read(b"data:\n\n"), [message("")]);
    assert_eq!(read(b"data\n\n"), [message("")]);
}

#[test]
fn only_the_one_space_after_the_colon_is_taken_off() {
    assert_eq!(read(b"data:one\n\n"), [message("one")]);
    assert_eq!(read(b"data:  padded \n\n"), [message(" padded ")]);
    assert_eq!(read(b"data:\tone\n\n"), [message("\tone")]);
    assert_eq!(read(b"data: a: b\n\n"), [message("a: b")]);
}

#[test]
fn several_events_arrive_from_one_chunk_in_order() {
    assert_eq!(
        read(b"data: one\n\ndata: two\n\n"),
        [message("one"), message("two")]
    );
}

#[test]
fn the_last_id_outlives_the_event_that_set_it() {
    let (events, _, reconnect) = fed(
        Limits::default(),
        &[b"id: 42\ndata: one\n\ndata: two\n\nid\ndata: three\n\n"],
    );
    let ids: Vec<_> = events.iter().map(Event::id).collect();
    assert_eq!(ids, [Some("42"), Some("42"), None]);
    assert_eq!(reconnect.last_event_id(), None);
}

#[test]
fn an_id_holding_nul_is_ignored() {
    let (events, _, reconnect) = fed(
        Limits::default(),
        &[b"id: 42\ndata: one\n\nid: bad\0id\ndata: two\n\n"],
    );
    assert_eq!(events.get(1).and_then(Event::id), Some("42"));
    assert_eq!(reconnect.last_event_id(), Some("42"));
}

#[test]
fn the_last_id_is_set_by_a_blank_line_even_with_no_data() {
    let (events, _, reconnect) = fed(Limits::default(), &[b"id: 5\n\nid: 6\n"]);
    assert_eq!(events, []);
    assert_eq!(reconnect.last_event_id(), Some("5"));
}

#[test]
fn a_connection_resumed_carries_the_id_it_resumed_from() {
    let resumed = Reconnect::resuming("7").unwrap();
    let mut parser = Parser::resuming(Limits::default(), &resumed);
    assert_eq!(parser.reconnect().last_event_id(), Some("7"));
    let mut events = Vec::new();
    parser.feed(b"data: one\n\n", &mut events).unwrap();
    assert_eq!(events.first().and_then(Event::id), Some("7"));
}

#[test]
fn retry_is_digits_or_nothing() {
    for (stream, retry) in [
        (&b"retry: 3000\n"[..], Some(3000)),
        (b"retry:0\n", Some(0)),
        (b"retry: 0012\n", Some(12)),
        (b"retry: 9007199254740991\n", Some(MOST_RETRY)),
        (b"retry: 9007199254740992\n", None),
        (b"retry: 99999999999999999999999\n", None),
        (b"retry: 30s\n", None),
        (b"retry: -1\n", None),
        (b"retry: 1.5\n", None),
        (b"retry:  1\n", None),
        (b"retry: \xd9\xa1\n", None),
        (b"retry:\n", None),
        (b"retry\n", None),
    ] {
        let (_, _, reconnect) = fed(Limits::default(), &[stream]);
        assert_eq!(
            reconnect.retry(),
            retry.map(Duration::from_millis),
            "{}",
            String::from_utf8_lossy(stream)
        );
    }
    let (_, _, reconnect) = fed(Limits::default(), &[b"retry: 10\nretry: x\n"]);
    assert_eq!(reconnect.retry(), Some(Duration::from_millis(10)));
}

#[test]
fn a_byte_order_mark_opens_the_stream_once_however_it_is_cut() {
    let stream = b"\xEF\xBB\xBFdata: a\n\n\xEF\xBB\xBFdata: b\n\n";
    for cut in 0..=stream.len() {
        let (head, tail) = stream.split_at(cut);
        let (events, _, _) = fed(Limits::default(), &[head, tail]);
        let first = events.first().map(shown);
        assert_eq!(first, Some(message("a")), "cut at {cut}");
        assert_eq!(events.len(), 1, "cut at {cut}");
    }
    assert_eq!(read(b"\xEF\xBB\xBF\xEF\xBB\xBFdata: a\n\n"), []);
    assert_eq!(read(b"\xEF\xBBdata: a\n\ndata: b\n\n"), [message("b")]);
    assert_eq!(read(b"\xEFdata: a\n\n"), []);
}

#[test]
fn a_stream_too_short_to_tell_a_byte_order_mark_holds_its_bytes() {
    let (events, outcome, _) = fed(
        Limits::default().line(0).event(0).held(0),
        &[b"\xEF", b"\xBB"],
    );
    assert_eq!(events, []);
    assert_eq!(outcome, Ok(()));
    let (_, outcome, _) = fed(
        Limits::default().line(0).event(0).held(0),
        &[b"\xEF", b"\xBB", b"\xBF"],
    );
    assert_eq!(outcome, Ok(()));
    let (_, outcome, _) = fed(
        Limits::default().line(1).event(9).held(9),
        &[b"\xEF", b"\xBBx"],
    );
    assert_eq!(outcome, Err(Error::LineTooLong { limit: 1 }));
}

#[test]
fn a_sequence_that_is_not_utf8_arrives_as_the_replacement_character() {
    assert_eq!(read(b"data: a\xffb\n\n"), [message("a\u{FFFD}b")]);
    assert_eq!(
        read(b"data: a\xe2\x82\rdata: b\n\n"),
        [message("a\u{FFFD}\nb")]
    );
    assert_eq!(
        read(b"event: \xff\nid: \xfe\ndata: x\n\n"),
        [(
            "\u{FFFD}".to_owned(),
            "x".to_owned(),
            Some("\u{FFFD}".to_owned())
        )]
    );
}

#[test]
fn a_character_split_across_chunks_arrives_whole() {
    let stream = "data: café\n\n".as_bytes();
    let (events, _, _) = fed(Limits::default(), &[&stream[..10], &stream[10..]]);
    assert_eq!(
        events.iter().map(shown).collect::<Vec<_>>(),
        [message("café")]
    );
}

#[test]
fn an_event_left_open_when_the_stream_ends_is_dropped() {
    let (events, _, reconnect) = fed(Limits::default(), &[b"id: 3\ndata: one\n"]);
    assert_eq!(events, []);
    assert_eq!(reconnect.last_event_id(), None);
}

#[test]
fn a_line_longer_than_a_line_may_be_is_refused_before_its_end_arrives() {
    let mut parser = Parser::new(Limits::default().line(10).event(100).held(100));
    let mut events = Vec::new();
    assert_eq!(parser.feed(b"data: 1234", &mut events), Ok(()));
    assert_eq!(
        parser.feed(b"5", &mut events),
        Err(Error::LineTooLong { limit: 10 })
    );
    assert_eq!(
        parser.feed(b"\n\n", &mut events),
        Err(Error::LineTooLong { limit: 10 })
    );
    assert_eq!(events, []);
}

#[test]
fn a_line_end_does_not_count_toward_the_longest_line() {
    let (events, outcome, _) = fed(
        Limits::default().line(9).event(100).held(100),
        &[b"data: 123\r", b"\n\r\n"],
    );
    assert_eq!(outcome, Ok(()));
    assert_eq!(events.len(), 1);
}

#[test]
fn an_event_larger_than_an_event_may_be_is_refused_before_it_completes() {
    let (events, outcome, _) = fed(
        Limits::default().line(100).event(10).held(100),
        &[b"data: done\n\ndata: 12345\ndata: 1234\n", b"data: 6\n"],
    );
    assert_eq!(outcome, Err(Error::EventTooLarge { limit: 10 }));
    assert_eq!(
        events.iter().map(shown).collect::<Vec<_>>(),
        [message("done")]
    );
}

#[test]
fn an_event_as_large_as_an_event_may_be_arrives() {
    let (events, outcome, _) = fed(
        Limits::default().line(100).event(10).held(100),
        &[b"data: 12345\ndata: 1234\n\n"],
    );
    assert_eq!(outcome, Ok(()));
    assert_eq!(
        events.iter().map(shown).collect::<Vec<_>>(),
        [message("12345\n1234")]
    );
}

#[test]
fn what_is_held_at_once_is_bounded_and_names_the_limit_passed_first() {
    // Five bytes of name and ten of data leave five for a line.
    let gathered = &b"event: abcde\ndata: 123456789\n"[..];
    let (_, outcome, _) = fed(
        Limits::default().line(100).event(100).held(20),
        &[gathered, b"data: x\n"],
    );
    assert_eq!(outcome, Err(Error::HeldTooMuch { limit: 20 }));
    let (_, outcome, _) = fed(
        Limits::default().line(100).event(100).held(20),
        &[gathered, b"id:12\n\n"],
    );
    assert_eq!(outcome, Ok(()));
    // Where both limits are passed, the one with less room was passed first,
    // and the line's own where they have the same. Fifteen bytes of data are
    // gathered by lines of ten.
    let gathered = &b"data: 1234\ndata: 1234\ndata: 1234\n"[..];
    let comment = &b": 12345678901234567890\n"[..];
    let (_, outcome, _) = fed(
        Limits::default().line(10).event(100).held(20),
        &[gathered, comment],
    );
    assert_eq!(outcome, Err(Error::HeldTooMuch { limit: 20 }));
    let (_, outcome, _) = fed(
        Limits::default().line(10).event(100).held(25),
        &[gathered, comment],
    );
    assert_eq!(outcome, Err(Error::LineTooLong { limit: 10 }));
    let (_, outcome, _) = fed(
        Limits::default().line(10).event(100).held(30),
        &[gathered, comment],
    );
    assert_eq!(outcome, Err(Error::LineTooLong { limit: 10 }));
}

#[test]
fn the_id_resumed_from_is_not_counted_as_held() {
    let resumed = Reconnect::resuming("a long id the caller kept").unwrap();
    let mut parser = Parser::resuming(Limits::default().line(10).event(10).held(10), &resumed);
    let mut events = Vec::new();
    assert_eq!(parser.feed(b"data: x\n\n", &mut events), Ok(()));
    assert_eq!(events.len(), 1);
}

#[test]
fn every_split_of_a_stream_gives_the_same_answer() {
    let streams: [&[u8]; 4] = [
        b"\xEF\xBB\xBFid: 1\r\nevent: e\rdata: a\r\n\r\n: c\n\ndata\n\n",
        b"retry: 5\ndata: x\r\rid: 9\n\n\xffdata: \xe2\x82\n\n",
        b"data: 123456\ndata: 7\n\n",
        b"event: abc\ndata: 12\ndata: 345\n\n",
    ];
    for limits in [
        Limits::default(),
        Limits::default().line(8).event(8).held(12),
        Limits::default().line(5).event(20).held(9),
    ] {
        for stream in streams {
            let whole = fed(limits, &[stream]);
            let bytes: Vec<&[u8]> = stream.chunks(1).collect();
            assert_eq!(fed(limits, &bytes), whole);
            for cut in 0..=stream.len() {
                let (head, tail) = stream.split_at(cut);
                assert_eq!(fed(limits, &[head, tail]), whole, "cut at {cut}");
            }
        }
    }
}

#[test]
fn a_long_line_in_small_chunks_is_read_in_time_proportional_to_it() {
    let mut parser = Parser::new(Limits::default());
    let mut events = Vec::new();
    let piece = [b'x'; 128];
    parser.feed(b"data: ", &mut events).unwrap();
    for _ in 0..8192 {
        parser.feed(&piece, &mut events).unwrap();
    }
    parser.feed(b"\n\n", &mut events).unwrap();
    assert_eq!(
        events.first().map(|event| event.data().len()),
        Some(8192 * 128)
    );
    let many = b"data: 1\n\n".repeat(20_000);
    events.clear();
    parser.feed(&many, &mut events).unwrap();
    assert_eq!(events.len(), 20_000);
}

#[test]
fn an_event_may_be_megabytes() {
    let limits = Limits::default();
    assert_eq!(Limits::new(), limits);
    assert_eq!(limits.most_line(), 16 * 1024 * 1024);
    assert_eq!(limits.most_event(), 16 * 1024 * 1024);
    assert_eq!(limits.most_held(), 32 * 1024 * 1024);
    let set = limits.line(1).event(2).held(3);
    assert_eq!(
        (set.most_line(), set.most_event(), set.most_held()),
        (1, 2, 3)
    );
    let event = limits.event(2);
    assert_eq!(
        (event.most_line(), event.most_event(), event.most_held()),
        (16 * 1024 * 1024, 2, 32 * 1024 * 1024)
    );
    let large = [b"data: ".as_slice(), &vec![b'x'; 4 * 1024 * 1024], b"\n\n"].concat();
    let (events, outcome, _) = fed(limits, &[&large]);
    assert_eq!(outcome, Ok(()));
    assert_eq!(
        events.first().map(|event| event.data().len()),
        Some(4 * 1024 * 1024)
    );
}

#[test]
fn nothing_the_stream_said_is_printed() {
    let (events, _, _) = fed(Limits::default(), &[b"id: 1\ndata: hunter2\n\n"]);
    let event = format!("{:?}", events.first());
    assert!(!event.contains("hunter2"), "{event}");
    assert!(event.contains("data_bytes: 7"), "{event}");
    let mut parser = Parser::new(Limits::default());
    parser
        .feed(b"data: hunter2\ndata: hun", &mut Vec::new())
        .unwrap();
    let parser = format!("{parser:?}");
    assert!(
        !parser.contains("hunter2") && !parser.contains("hun\""),
        "{parser}"
    );
    assert!(parser.contains("pending_bytes: 9"), "{parser}");
}
