//! Gmail with a thread, which takes the message as a multipart upload
//! behind the thread's id, and hands the thread back with what it sent.

use lunarlight_http::{Headers, Response};

use super::*;

/// The parts of a multipart upload, each its head and its body, where
/// `text` is one.
fn uploaded(text: &str) -> Vec<(String, String)> {
    text.strip_suffix("--=_form:--\r\n")
        .unwrap()
        .split("--=_form:\r\n")
        .skip(1)
        .map(|part| {
            let (head, body) = part.split_once("\r\n\r\n").unwrap();
            let body = body.strip_suffix("\r\n").unwrap();
            (head.to_owned(), body.to_owned())
        })
        .collect()
}

#[test]
fn gmail_is_sent_a_thread_and_the_message_as_a_multipart_upload() {
    let message = letter(&["ops@example.org"], &[], &[]);
    let extras = Extras::new().thread("18c2f1e0a1b2c3d4");
    let request = Api::gmail_me(key())
        .unwrap()
        .request(&message, &extras)
        .unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://gmail.googleapis.com/upload/gmail/v1/users/me/messages/send?uploadType=multipart"
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("multipart/related; boundary=\"=_form:\"")
    );
    let mime = message.written(MOST_GMAIL_BYTES).unwrap();
    assert_eq!(
        uploaded(&text(&request)),
        [
            (
                "Content-Type: application/json; charset=UTF-8".to_owned(),
                r#"{"threadId":"18c2f1e0a1b2c3d4"}"#.to_owned()
            ),
            (
                "Content-Type: message/rfc822".to_owned(),
                mime.text().to_owned()
            ),
        ]
    );
    assert!(!request.repeatable);
}

#[test]
fn a_thread_gmail_could_not_have_given_is_refused() {
    let message = letter(&["ops@example.org"], &[], &[]);
    let api = Api::gmail_me(key()).unwrap();
    let longest = "t".repeat(MOST_ID);
    assert!(
        api.request(&message, &Extras::new().thread(&longest))
            .is_ok()
    );
    for thread in [
        String::new(),
        "t".repeat(MOST_ID + 1),
        "a b".to_owned(),
        "é".to_owned(),
        "a\"b\r\n".to_owned(),
        "a=_form:b".to_owned(),
    ] {
        let error = api
            .request(&message, &Extras::new().thread(&thread))
            .unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::BadThread, Provider::Gmail),
            "{thread:?}"
        );
    }
}

#[test]
fn a_message_holding_the_boundary_goes_to_gmail_without_a_thread_alone() {
    let message = letter(&["ops@example.org"], &[], &[])
        .field("X-Note", "see =_form: here")
        .unwrap();
    let api = Api::gmail_me(key()).unwrap();
    assert!(api.request(&message, &Extras::new()).is_ok());
    let error = api
        .request(&message, &Extras::new().thread("t"))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.provider()),
        (Kind::HoldsBoundary, Provider::Gmail)
    );
}

#[test]
fn no_provider_but_gmail_takes_a_thread() {
    let message = letter(&["ops@example.org"], &[], &[]);
    for api in [
        Api::postmark(key()).unwrap(),
        Api::resend(key()).unwrap(),
        Api::mailgun("mg.example.org", &key()).unwrap(),
        Api::graph_me(key()).unwrap(),
        Api::ses("https://email.us-east-1.amazonaws.com").unwrap(),
    ] {
        let error = api
            .request(&message, &Extras::new().thread("t"))
            .unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::Unsupported, api.provider())
        );
    }
}

#[test]
fn gmail_hands_back_the_thread_it_filed_the_message_in_and_no_other_does() {
    let success = |body: &str| {
        let headers = Headers::received([("Content-Type", "application/json")]);
        Response::new(200, headers, body.as_bytes().to_vec())
    };
    let documented = success(r#"{"id":"18c2f1e0a1b2c3d5","threadId":"18c2f1e0a1b2c3d4"}"#);
    let sent = Api::gmail_me(key()).unwrap().read(&documented).unwrap();
    assert_eq!(
        (sent.id(), sent.thread()),
        (Some("18c2f1e0a1b2c3d5"), Some("18c2f1e0a1b2c3d4"))
    );
    for body in [
        r#"{"id":"x"}"#.to_owned(),
        r#"{"id":"x","threadId":""}"#.to_owned(),
        r#"{"id":"x","threadId":"a b"}"#.to_owned(),
        r#"{"id":"x","threadId":7}"#.to_owned(),
        format!(r#"{{"id":"x","threadId":"{}"}}"#, "t".repeat(MOST_ID + 1)),
    ] {
        let sent = Api::gmail_me(key()).unwrap().read(&success(&body)).unwrap();
        assert_eq!((sent.id(), sent.thread()), (Some("x"), None), "{body}");
    }
    let resend = Api::resend(key())
        .unwrap()
        .read(&success(r#"{"id":"x","threadId":"t"}"#))
        .unwrap();
    assert_eq!(resend.thread(), None);
}
