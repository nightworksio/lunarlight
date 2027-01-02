use std::sync::Arc;

use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_queue::{Aside, AsideKind, MessageId, SenderErrorKind};
use lunarlight_testkit::{ScriptedHttp, answered};

use super::*;
use crate::testing::{
    Chore, REGION, SQS, answer, asked, chores, clock, credentials, event, mail, quoted_event, sqs,
};

const URL: &str = "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail";

/// The message `id`, the chore `chore`, as it is sent to the queue `mail`.
fn outgoing(id: &str, chore: &str) -> Outgoing {
    let id = MessageId::new(id).unwrap();
    chores().outgoing(id, &Chore(chore.to_owned())).unwrap()
}

fn sent_all() -> Response {
    answer(r#"{"Successful":[{"Id":"0","MessageId":"s-1","MD5OfMessageBody":"0"}],"Failed":[]}"#)
}

fn located(url: &str) -> Response {
    answer(&format!(r#"{{"QueueUrl":"{url}"}}"#))
}

#[test]
fn a_message_is_sent_to_the_queue_whose_url_sqs_names_once() {
    let http = ScriptedHttp::default()
        .answering(Method::Post, SQS, located(URL))
        .answering(Method::Post, SQS, sent_all())
        .answering(Method::Post, SQS, sent_all());
    let sqs = sqs(&http);
    let first = vec![outgoing("m-1", "sweep")];
    assert_eq!(answered(sqs.send(&mail(), first)).unwrap(), Ok(()));
    let later = vec![outgoing("m-2", "dust").after(Duration::from_millis(1500))];
    assert_eq!(answered(sqs.send(&mail(), later)).unwrap(), Ok(()));
    let (sweep, dust) = (quoted_event("m-1", "sweep"), quoted_event("m-2", "dust"));
    assert_eq!(
        asked(&http),
        [
            (
                "AmazonSQS.GetQueueUrl".to_owned(),
                r#"{"QueueName":"app-mail"}"#.to_owned()
            ),
            (
                "AmazonSQS.SendMessageBatch".to_owned(),
                format!(
                    r#"{{"QueueUrl":"{URL}","Entries":[{{"Id":"0","MessageBody":"{sweep}","DelaySeconds":0}}]}}"#
                )
            ),
            (
                "AmazonSQS.SendMessageBatch".to_owned(),
                format!(
                    r#"{{"QueueUrl":"{URL}","Entries":[{{"Id":"0","MessageBody":"{dust}","DelaySeconds":2}}]}}"#
                )
            ),
        ]
    );
    for request in http.sent() {
        let kind = request.headers.get("Content-Type").unwrap();
        assert_eq!(kind.expose().as_str(), "application/x-amz-json-1.0");
        let signed = request.headers.get("Authorization").unwrap();
        assert!(signed.expose().contains("/eu-west-1/sqs/aws4_request"));
    }
    http.finish().unwrap();
}

#[test]
fn messages_go_in_batches_of_ten() {
    let http = ScriptedHttp::default()
        .answering(Method::Post, SQS, located(URL))
        .answering(Method::Post, SQS, sent_all())
        .answering(Method::Post, SQS, sent_all());
    let messages = (0..11)
        .map(|at| outgoing(&format!("m-{at}"), "sweep"))
        .collect();
    assert_eq!(
        answered(sqs(&http).send(&mail(), messages)).unwrap(),
        Ok(())
    );
    let asked = asked(&http);
    let entries = |body: &str| body.matches(r#""MessageBody""#).count();
    assert_eq!(asked.get(1).map(|(_, body)| entries(body)), Some(10));
    assert_eq!(asked.get(2).map(|(_, body)| entries(body)), Some(1));
    assert!(
        asked
            .get(2)
            .unwrap()
            .1
            .contains(r#""Id":"0","MessageBody":"{\"specversion\":\"1.0\",\"id\":\"m-10\""#)
    );
    http.finish().unwrap();
}

#[test]
fn nothing_is_sent_where_there_is_no_message() {
    let http = ScriptedHttp::default();
    assert_eq!(
        answered(sqs(&http).send(&mail(), Vec::new())).unwrap(),
        Ok(())
    );
    http.finish().unwrap();
}

#[test]
fn a_fifo_queue_takes_each_message_under_its_id_and_holds_none_back() {
    let fifo = "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail.fifo";
    let http = ScriptedHttp::default()
        .answering(Method::Post, SQS, located(fifo))
        .answering(Method::Post, SQS, sent_all());
    let sqs = sqs(&http).fifo(mail());
    assert_eq!(sqs.name(&mail()), "app-mail.fifo");
    let held = vec![outgoing("m-1", "sweep").after(Duration::from_secs(1))];
    let refused = answered(sqs.send(&mail(), held)).unwrap().unwrap_err();
    assert_eq!(refused.reason(), SenderErrorKind::Refused);
    assert_eq!(http.sent(), Vec::<lunarlight_http::Request>::new());
    let now = vec![outgoing("m-1", "sweep")];
    assert_eq!(answered(sqs.send(&mail(), now)).unwrap(), Ok(()));
    let sweep = quoted_event("m-1", "sweep");
    assert_eq!(
        asked(&http).get(1).map(|(_, body)| body.clone()),
        Some(format!(
            r#"{{"QueueUrl":"{fifo}","Entries":[{{"Id":"0","MessageBody":"{sweep}","MessageDeduplicationId":"m-1","MessageGroupId":"m-1"}}]}}"#
        ))
    );
    http.finish().unwrap();
}

#[test]
fn a_message_held_back_longer_than_sqs_holds_one_is_refused_unsent() {
    let http = ScriptedHttp::default();
    let late = outgoing("m-1", "sweep").after(MOST_DELAY.saturating_add(Duration::from_millis(1)));
    let refused = answered(sqs(&http).send(&mail(), vec![late]))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.kind(), "refused");
    assert_eq!(
        refused.said(),
        "SQS holds a message back fifteen minutes at most"
    );
    http.finish().unwrap();
    let http = ScriptedHttp::default()
        .answering(Method::Post, SQS, located(URL))
        .answering(Method::Post, SQS, sent_all());
    let longest = outgoing("m-1", "sweep").after(MOST_DELAY);
    assert_eq!(
        answered(sqs(&http).send(&mail(), vec![longest])).unwrap(),
        Ok(())
    );
    assert!(
        asked(&http)
            .get(1)
            .unwrap()
            .1
            .contains(r#""DelaySeconds":900"#)
    );
}

#[test]
fn an_answer_that_lists_no_failure_has_sent_each_message() {
    let successful = r#"{"Successful":[{"Id":"0","MessageId":"s-1","MD5OfMessageBody":"0"}]"#;
    for written in [
        format!("{successful}}}"),
        format!(r#"{successful},"Failed":{{}}}}"#),
    ] {
        let http = ScriptedHttp::default()
            .answering(Method::Post, SQS, located(URL))
            .answering(Method::Post, SQS, answer(&written));
        let sent = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]));
        assert_eq!(sent.unwrap(), Ok(()), "{written}");
        http.finish().unwrap();
    }
}

#[test]
fn a_message_sqs_did_not_take_fails_the_sending_as_its_fault_says() {
    for (fault, kind) in [
        ("true", SenderErrorKind::Refused),
        ("false", SenderErrorKind::Unavailable),
    ] {
        let failed = format!(
            r#"{{"Successful":[],"Failed":[{{"Id":"0","SenderFault":{fault},"Code":"InvalidMessageContents","Message":"a token"}}]}}"#
        );
        let http = ScriptedHttp::default()
            .answering(Method::Post, SQS, located(URL))
            .answering(Method::Post, SQS, answer(&failed));
        let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
            .unwrap()
            .unwrap_err();
        http.finish().unwrap();
        assert_eq!(error.reason(), kind);
        assert_eq!(
            error.said(),
            "SQS did not take a message: InvalidMessageContents"
        );
    }
    let http = ScriptedHttp::default()
        .answering(Method::Post, SQS, located(URL))
        .answering(Method::Post, SQS, answer(r#"{"Failed":[{"Id":"0"}]}"#));
    let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.reason(), SenderErrorKind::Unavailable);
    assert_eq!(error.said(), "SQS did not take a message: it gave no code");
}

#[test]
fn an_answer_that_names_no_url_or_is_no_json_is_unavailable() {
    for (body, said) in [
        ("{}", "SQS answered no URL of the queue"),
        (r#"{"QueueUrl":1}"#, "SQS answered no URL of the queue"),
        ("<html>", "SQS's answer is not JSON"),
    ] {
        let http = ScriptedHttp::default().answering(Method::Post, SQS, answer(body));
        let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
            .unwrap()
            .unwrap_err();
        http.finish().unwrap();
        assert_eq!(
            (error.reason(), error.said()),
            (SenderErrorKind::Unavailable, said)
        );
    }
    let http = ScriptedHttp::default()
        .answering(Method::Post, SQS, located(URL))
        .answering(Method::Post, SQS, answer("<html>"));
    let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.said(), "SQS's answer is not JSON");
    let http = ScriptedHttp::default().answering(
        Method::Post,
        SQS,
        Response::new(200, Headers::new(), vec![0xff]),
    );
    let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.said(), "SQS's answer is not text");
}

#[test]
fn an_error_of_sqs_is_told_by_its_name_alone() {
    for (status, body, kind, said) in [
        (
            400,
            r#"{"__type":"com.amazonaws.sqs#QueueDoesNotExist","message":"a token"}"#,
            SenderErrorKind::Refused,
            "SQS answered 400 QueueDoesNotExist",
        ),
        (
            400,
            r#"{"__type":"AWS.SimpleQueueService.NonExistentQueue"}"#,
            SenderErrorKind::Refused,
            "SQS answered 400",
        ),
        (
            400,
            r#"{"__type":"TooManyRequestsException"}"#,
            SenderErrorKind::Unavailable,
            "SQS answered 400 TooManyRequestsException",
        ),
        (
            400,
            r#"{"__type":"com.amazonaws.sqs#RequestThrottled"}"#,
            SenderErrorKind::Unavailable,
            "SQS answered 400 RequestThrottled",
        ),
        (
            400,
            r#"{"__type":"ThrottlingException"}"#,
            SenderErrorKind::Unavailable,
            "SQS answered 400 ThrottlingException",
        ),
        (
            400,
            r#"{"__type":"KmsThrottled"}"#,
            SenderErrorKind::Unavailable,
            "SQS answered 400 KmsThrottled",
        ),
        (500, "", SenderErrorKind::Unavailable, "SQS answered 500"),
        (
            403,
            r#"{"__type":"a token"}"#,
            SenderErrorKind::Refused,
            "SQS answered 403",
        ),
        (
            403,
            r#"{"__type":"x#"}"#,
            SenderErrorKind::Refused,
            "SQS answered 403",
        ),
        (
            403,
            r#"{"__type":1}"#,
            SenderErrorKind::Refused,
            "SQS answered 403",
        ),
        (403, "<html>", SenderErrorKind::Refused, "SQS answered 403"),
    ] {
        let refused = Response::new(status, Headers::new(), body);
        let http = ScriptedHttp::default().answering(Method::Post, SQS, refused);
        let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
            .unwrap()
            .unwrap_err();
        http.finish().unwrap();
        assert_eq!((error.reason(), error.said()), (kind, said), "{body}");
    }
    let long = format!(r#"{{"__type":"{}"}}"#, "A".repeat(65));
    let http = ScriptedHttp::default().answering(
        Method::Post,
        SQS,
        Response::new(400, Headers::new(), long),
    );
    let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.said(), "SQS answered 400");
    let named = format!(r#"{{"__type":"{}"}}"#, "A".repeat(64));
    let http = ScriptedHttp::default().answering(
        Method::Post,
        SQS,
        Response::new(400, Headers::new(), named),
    );
    let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.said(), format!("SQS answered 400 {}", "A".repeat(64)));
}

#[test]
fn sqs_that_cannot_be_reached_is_unavailable_and_a_request_refused_unsent_refused() {
    let http = ScriptedHttp::default().unreached(Method::Post, SQS);
    let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.reason(), SenderErrorKind::Unavailable);
    let http = ScriptedHttp::default().failing(Method::Post, SQS, UnansweredKind::Refused);
    let error = answered(sqs(&http).send(&mail(), vec![outgoing("m-1", "sweep")]))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.reason(), SenderErrorKind::Refused);
}

#[test]
fn a_prefix_and_a_suffix_hold_only_what_sqs_takes_in_a_name() {
    let http = ScriptedHttp::default();
    let made = || Sqs::new(REGION, None, credentials(), &http, clock()).unwrap();
    assert_eq!(
        made().prefixed("my_app-").unwrap().name(&mail()),
        "my_app-mail"
    );
    assert_eq!(made().name(&mail()), "mail");
    let refused = made().prefixed("my/app").unwrap_err();
    assert_eq!((refused.at(), refused.kind()), (2, "unnamable"));
    assert_eq!(
        refused.to_string(),
        "an SQS queue's name may not hold the byte at 2"
    );
    assert_eq!(made().dead_letters("").unwrap_err().at(), 0);
    assert_eq!(made().dead_letters("-dlq.").unwrap_err().at(), 4);
    let source = Source::read("arn:aws:sqs:eu-west-1:123456789012:mail").unwrap();
    let dead = made().dead_letters("_dlq").unwrap().dead_url_of(&source);
    assert_eq!(
        dead,
        "https://sqs.eu-west-1.amazonaws.com/123456789012/mail_dlq"
    );
    http.finish().unwrap();
}

#[test]
fn a_queue_of_sqs_is_a_moth_queue_after_the_prefix() {
    let http = ScriptedHttp::default();
    let sqs = sqs(&http);
    for (arn, queue) in [
        ("arn:aws:sqs:eu-west-1:123456789012:app-mail", Some(mail())),
        (
            "arn:aws:sqs:eu-west-1:123456789012:app-mail.fifo",
            Some(mail()),
        ),
        ("arn:aws:sqs:eu-west-1:123456789012:other-mail", None),
        ("arn:aws:sqs:eu-west-1:123456789012:app-", None),
        ("arn:aws:sqs:eu-west-1:123456789012:app-Mail", None),
    ] {
        let source = Source::read(arn).unwrap();
        assert_eq!(sqs.queue_of(&source), queue, "{arn}");
    }
    let fifo = Source::read("arn:aws:sqs:eu-west-1:123456789012:app-mail.fifo").unwrap();
    assert_eq!(
        sqs.url_of(&fifo),
        "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail.fifo"
    );
    assert_eq!(
        sqs.dead_url_of(&fifo),
        "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail-dead-letters.fifo"
    );
    http.finish().unwrap();
}

#[test]
fn a_message_is_hidden_for_its_wait_in_whole_seconds_up_to_twelve_hours_less_a_run() {
    let http = ScriptedHttp::default()
        .answering(Method::Post, SQS, answer("{}"))
        .answering(Method::Post, SQS, answer("{}"))
        .answering(Method::Post, SQS, answer("{}"))
        .answering(Method::Post, SQS, answer("{}"))
        .answering(Method::Post, SQS, answer("{}"));
    let sqs = sqs(&http);
    for wait in [
        Duration::from_millis(30_001),
        Duration::from_secs(30),
        Duration::from_mins(705),
        MOST_HIDDEN,
        MOST_HIDDEN.saturating_add(Duration::from_secs(1)),
    ] {
        assert_eq!(answered(sqs.hide(URL, "handle-1", wait)).unwrap(), Ok(()));
    }
    let timeouts: Vec<String> = asked(&http).into_iter().map(|(_, body)| body).collect();
    let asked = |seconds: u64| {
        format!(
            r#"{{"QueueUrl":"{URL}","ReceiptHandle":"handle-1","VisibilityTimeout":{seconds}}}"#
        )
    };
    assert_eq!(
        timeouts,
        [
            asked(31),
            asked(30),
            asked(42_300),
            asked(42_300),
            asked(42_300)
        ]
    );
    assert!(http.sent().iter().all(|request| {
        let target = request.headers.get("X-Amz-Target").unwrap();
        target.expose().as_str() == "AmazonSQS.ChangeMessageVisibility"
    }));
    http.finish().unwrap();
}

#[test]
fn a_message_is_deleted_by_its_receipt() {
    let http = ScriptedHttp::default().answering(Method::Post, SQS, answer("{}"));
    assert_eq!(
        answered(sqs(&http).delete(URL, "handle-1")).unwrap(),
        Ok(())
    );
    assert_eq!(
        asked(&http),
        [(
            "AmazonSQS.DeleteMessage".to_owned(),
            format!(r#"{{"QueueUrl":"{URL}","ReceiptHandle":"handle-1"}}"#)
        )]
    );
    http.finish().unwrap();
    let http = ScriptedHttp::default().answering(
        Method::Post,
        SQS,
        Response::new(
            400,
            Headers::new(),
            r#"{"__type":"ReceiptHandleIsInvalid"}"#,
        ),
    );
    let error = answered(sqs(&http).delete(URL, "handle-1"))
        .unwrap()
        .unwrap_err();
    http.finish().unwrap();
    assert_eq!(error.said(), "SQS answered 400 ReceiptHandleIsInvalid");
}

#[test]
fn a_dead_letter_goes_to_its_queues_dead_letter_queue_under_its_id() {
    let http = Arc::new(
        ScriptedHttp::default()
            .answering(Method::Post, SQS, sent_all())
            .answering(Method::Post, SQS, sent_all()),
    );
    let sqs = sqs(Arc::clone(&http));
    let aside = Aside::new(AsideKind::Spent, "its last try failed");
    let letter = DeadLetter::new(
        mail(),
        MessageId::new("m-1").unwrap(),
        Some(event("m-1", "sweep")),
        5,
        aside,
    );
    for arn in [
        "arn:aws:sqs:eu-west-1:123456789012:app-mail",
        "arn:aws:sqs:eu-west-1:123456789012:app-mail.fifo",
    ] {
        let source = Source::read(arn).unwrap();
        assert_eq!(answered(sqs.set_aside(&source, &letter)).unwrap(), Ok(()));
    }
    let why = [
        r#"\"deadaside\":\"spent\",\"deadattempts\":5,\"deadqueue\":\"mail\","#,
        r#"\"deadreason\":\"its last try failed\",\"data\""#,
    ]
    .concat();
    let envelope = quoted_event("m-1", "sweep").replace(r#"\"data\""#, &why);
    let bodies: Vec<String> = asked(&http).into_iter().map(|(_, body)| body).collect();
    assert_eq!(
        bodies,
        [
            format!(
                r#"{{"QueueUrl":"https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail-dead-letters","Entries":[{{"Id":"0","MessageBody":"{envelope}","DelaySeconds":0}}]}}"#
            ),
            format!(
                r#"{{"QueueUrl":"https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail-dead-letters.fifo","Entries":[{{"Id":"0","MessageBody":"{envelope}","MessageDeduplicationId":"m-1","MessageGroupId":"m-1"}}]}}"#
            ),
        ]
    );
    http.finish().unwrap();
}

#[test]
fn sqs_shows_where_it_is_and_never_what_it_signs_with() {
    let http = ScriptedHttp::default();
    let shown = format!("{:?}", sqs(&http).fifo(mail()));
    assert!(
        shown.contains("https://sqs.eu-west-1.amazonaws.com"),
        "{shown}"
    );
    assert!(shown.contains("app-"), "{shown}");
    assert!(shown.contains("-dead-letters"), "{shown}");
    assert!(!shown.contains("AKIDEXAMPLE"), "{shown}");
    assert!(!shown.contains("EXAMPLEKEY"), "{shown}");
    http.finish().unwrap();
}
