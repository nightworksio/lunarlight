use super::*;

const NOTES: &str = "arn:aws:sqs:eu-west-1:123456789012:app-notes";

/// SQS's record of the message `id` from the queue `arn`, on the try
/// `count` says, where it says one.
fn message(id: &str, count: Option<&str>, arn: &str) -> String {
    let attributes = count.map_or_else(String::new, |count| {
        format!(r#""attributes":{{"ApproximateReceiveCount":"{count}","SentTimestamp":"1"}},"#)
    });
    format!(
        r#"{{"messageId":"{id}","receiptHandle":"handle-{id}","body":"{{\"id\":\"{id}\"}}",{attributes}"md5OfBody":"0","eventSource":"aws:sqs","eventSourceARN":"{arn}","awsRegion":"eu-west-1"}}"#
    )
}

fn batch(messages: &[String]) -> Vec<u8> {
    format!(r#"{{"Records":[{}]}}"#, messages.join(",")).into_bytes()
}

fn source(name: &str) -> Source {
    Source {
        account: "123456789012".to_owned(),
        name: name.to_owned(),
    }
}

#[test]
fn a_batch_of_sqs_messages_is_read_with_each_ones_try_and_queue() {
    let event = batch(&[
        message("m-1", Some("3"), NOTES),
        message(
            "m-2",
            None,
            "arn:aws-cn:sqs:cn-north-1:210987654321:jobs.fifo",
        ),
    ]);
    let Event::Sqs(records) = read(&event) else {
        panic!("a batch is read as one");
    };
    assert_eq!(
        records,
        [
            Record {
                message_id: "m-1".to_owned(),
                receipt: "handle-m-1".to_owned(),
                body: r#"{"id":"m-1"}"#.to_owned(),
                attempt: 3,
                source: source("app-notes"),
                group: None,
            },
            Record {
                message_id: "m-2".to_owned(),
                receipt: "handle-m-2".to_owned(),
                body: r#"{"id":"m-2"}"#.to_owned(),
                attempt: 1,
                source: Source {
                    account: "210987654321".to_owned(),
                    name: "jobs.fifo".to_owned(),
                },
                group: None,
            },
        ]
    );
    let shown = format!("{:?}", records.first().unwrap());
    assert!(shown.contains("12 bytes"), "{shown}");
    assert!(!shown.contains("handle-m-1"), "{shown}");
}

#[test]
fn a_batch_with_a_message_not_as_sqs_writes_one_is_unreadable() {
    let unreadable = Event::Unreadable("a message of the batch is not as SQS writes one");
    let whole = message("m-1", Some("1"), NOTES);
    for (from, to) in [
        (r#""receiptHandle":"handle-m-1","#, ""),
        (r#""messageId":"m-1","#, r#""messageId":1,"#),
        (r#""body":"{\"id\":\"m-1\"}","#, ""),
        (
            r#""ApproximateReceiveCount":"1""#,
            r#""ApproximateReceiveCount":"one""#,
        ),
        (
            r#""ApproximateReceiveCount":"1""#,
            r#""ApproximateReceiveCount":1"#,
        ),
        (NOTES, "arn:aws:sqs:eu-west-1:123456789012"),
    ] {
        let broken = whole.replacen(from, to, 1);
        assert_ne!(broken, whole, "{from}");
        assert_eq!(read(&batch(&[broken])), unreadable, "{from}");
    }
}

#[test]
fn records_of_another_service_or_none_are_no_batch() {
    let s3 = r#"{"Records":[{"eventSource":"aws:s3","s3":{}}]}"#;
    let mixed = format!(
        r#"{{"Records":[{},{{"eventSource":"aws:sns"}}]}}"#,
        message("m-1", None, NOTES)
    );
    for event in [
        s3,
        r#"{"Records":[]}"#,
        r#"{"Records":{}}"#,
        mixed.as_str(),
        "[]",
    ] {
        assert_eq!(read(event.as_bytes()), Event::Other, "{event}");
    }
}

#[test]
fn a_queue_is_read_from_its_arn_where_neither_part_leads_elsewhere() {
    assert_eq!(Source::read(NOTES), Some(source("app-notes")));
    let fifo = Source::read("arn:aws:sqs:eu-west-1:123456789012:app_notes-1.fifo").unwrap();
    assert!(fifo.fifo());
    assert_eq!(fifo.stem(), "app_notes-1");
    let plain = source("app-notes");
    assert!(!plain.fifo());
    assert_eq!(plain.stem(), "app-notes");
    for arn in [
        "",
        "arn:aws:sqs:eu-west-1:123456789012",
        "arn:aws:sqs:eu-west-1:123456789012:notes:more",
        "arn:aws:sns:eu-west-1:123456789012:notes",
        "urn:aws:sqs:eu-west-1:123456789012:notes",
        "arn:aws:sqs:eu-west-1::notes",
        "arn:aws:sqs:eu-west-1:12345678901a:notes",
        "arn:aws:sqs:eu-west-1:123456789012:",
        "arn:aws:sqs:eu-west-1:123456789012:no/tes",
        "arn:aws:sqs:eu-west-1:123456789012:no?tes",
    ] {
        assert_eq!(Source::read(arn), None, "{arn}");
    }
}

#[test]
fn a_rules_scheduled_event_is_read_with_its_rule_and_its_time() {
    let event = r#"{"version":"0","id":"e-1","detail-type":"Scheduled Event","source":"aws.events","account":"123456789012","time":"2026-12-14T03:00:00Z","region":"eu-west-1","resources":["arn:aws:events:eu-west-1:123456789012:rule/app-tidy"],"detail":{}}"#;
    // 2026-12-14T03:00:00Z, in whole hours after 1970 began.
    let three = std::time::Duration::from_hours(499_227);
    let three = std::time::UNIX_EPOCH.checked_add(three).unwrap();
    assert_eq!(
        read(event.as_bytes()),
        Event::Scheduled(Scheduled {
            rule: "app-tidy".to_owned(),
            due: three,
        })
    );
    let on_a_bus = r#"{"detail-type":"Scheduled Event","source":"aws.events","time":"2026-12-14T03:00:00Z","resources":["arn:aws:events:eu-west-1:123456789012:rule/bus/app-tidy"]}"#;
    assert_eq!(
        read(on_a_bus.as_bytes()),
        Event::Scheduled(Scheduled {
            rule: "app-tidy".to_owned(),
            due: three,
        })
    );
}

#[test]
fn a_scheduled_event_without_a_rule_or_a_time_is_unreadable_and_another_is_none() {
    let unreadable =
        Event::Unreadable("the scheduled event names no rule or schedule, or no time it fired at");
    let rule = r#""resources":["arn:aws:events:eu-west-1:123456789012:rule/app-tidy"]"#;
    let time = r#""time":"2026-12-14T03:00:00Z""#;
    for (resources, time) in [
        ("", time),
        (r#""resources":[]"#, time),
        (r#""resources":[1]"#, time),
        (r#""resources":["app-tidy"]"#, time),
        (
            r#""resources":["arn:aws:events:eu-west-1:123456789012:rule/"]"#,
            time,
        ),
        (
            r#""resources":["arn:aws:events:eu-west-1:123456789012:bus/app-tidy"]"#,
            time,
        ),
        (rule, ""),
        (rule, r#""time":"then""#),
        (rule, r#""time":1"#),
    ] {
        let members = [resources, time].join(",");
        let members = members.trim_matches(',');
        let event = format!(
            r#"{{"detail-type":"Scheduled Event","source":"aws.events","id":"e-1",{members}}}"#
        );
        assert_eq!(read(event.as_bytes()), unreadable, "{event}");
    }
    for event in [
        r#"{"detail-type":"Object Created","source":"aws.events"}"#,
        r#"{"detail-type":"Elsewhere","source":"aws.scheduler"}"#,
        r#"{"detail-type":"Scheduled Event","source":"aws.pipes"}"#,
        r#"{"detail-type":"Scheduled Event"}"#,
        r#"{"anything":"else"}"#,
    ] {
        assert_eq!(read(event.as_bytes()), Event::Other, "{event}");
    }
}

#[test]
fn a_schedule_s_event_is_read_with_its_name_whichever_group_it_is_in() {
    let sent = |source: &str, arn: &str| {
        let event = format!(
            r#"{{"version":"0","id":"e-1","detail-type":"Scheduled Event","source":"{source}","account":"123456789012","time":"2026-12-14T03:00:00Z","region":"eu-west-1","resources":["{arn}"],"detail":"{{}}"}}"#
        );
        read(event.as_bytes())
    };
    let three = std::time::Duration::from_hours(499_227);
    let due = std::time::UNIX_EPOCH.checked_add(three).unwrap();
    for group in ["default", "nightly"] {
        let arn = format!("arn:aws:scheduler:eu-west-1:123456789012:schedule/{group}/app-tidy");
        let rule = "app-tidy".to_owned();
        assert_eq!(
            sent("aws.scheduler", &arn),
            Event::Scheduled(Scheduled { rule, due })
        );
    }
    // Neither sender names what the other sends for.
    let rule = "arn:aws:events:eu-west-1:123456789012:rule/app-tidy";
    let schedule = "arn:aws:scheduler:eu-west-1:123456789012:schedule/default/app-tidy";
    let empty = "arn:aws:scheduler:eu-west-1:123456789012:schedule/default/";
    for (source, arn) in [
        ("aws.scheduler", rule),
        ("aws.events", schedule),
        ("aws.scheduler", empty),
    ] {
        assert!(matches!(sent(source, arn), Event::Unreadable(_)), "{arn}");
    }
}

#[test]
fn an_event_that_is_no_json_or_names_a_member_twice_is_unreadable() {
    assert_eq!(read(b"\xff"), Event::Unreadable("the event is not UTF-8"));
    assert_eq!(read(b"{"), Event::Unreadable("the event is not JSON"));
    assert_eq!(
        read(br#"{"source":"aws.events","source":"elsewhere"}"#),
        Event::Unreadable("the event names a member twice")
    );
}

#[test]
fn a_message_of_a_fifo_queue_is_read_with_its_group() {
    let grouped = |group: &str| {
        let attributes = format!(r#""attributes":{{"MessageGroupId":{group}}},"#);
        format!(
            r#"{{"messageId":"m-1","receiptHandle":"handle-m-1","body":"{{}}",{attributes}"eventSource":"aws:sqs","eventSourceARN":"{NOTES}.fifo"}}"#
        )
    };
    let Event::Sqs(records) = read(&batch(&[grouped(r#""m-1""#)])) else {
        panic!("a batch is read as one");
    };
    assert_eq!(records[0].group.as_deref(), Some("m-1"));
    assert!(!matches!(read(&batch(&[grouped("7")])), Event::Sqs(_)));
}
