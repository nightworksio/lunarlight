use super::*;

#[test]
fn each_is_answered_with_its_status_and_no_body() {
    for (unserved, status) in [
        (Unserved::Unstarted, 503),
        (Unserved::Head(HandoverError::Target), 400),
        (Unserved::Unbound("ROOMS".to_owned()), 500),
        (Unserved::Unforwarded, 500),
        (Unserved::Unupgraded, 426),
        (Unserved::Unheld, 500),
    ] {
        let sent = unserved.sent();
        assert_eq!(sent.status, status, "{unserved}");
        if let Some(common) = unserved.common() {
            assert_eq!(common.status().as_u16(), status, "{unserved}");
        }
        assert_eq!(sent.body, None, "{unserved}");
    }
}

#[test]
fn only_a_websocket_without_its_upgrade_names_a_header() {
    assert_eq!(
        Unserved::Unupgraded.sent().fields,
        [("upgrade".to_owned(), b"websocket".to_vec())]
    );
    assert_eq!(
        Unserved::Unstarted.sent().fields,
        Vec::<(String, Vec<u8>)>::new()
    );
}

#[test]
fn each_says_why_and_names_no_value_of_the_request() {
    for (unserved, said) in [
        (Unserved::Unstarted, "the application is not started"),
        (
            Unserved::Head(HandoverError::Method),
            "the request's method is no token",
        ),
        (
            Unserved::Unbound("ROOMS".to_owned()),
            "the Worker has no binding `ROOMS`",
        ),
        (
            Unserved::Unforwarded,
            "the Durable Object the request was sent on to did not answer it",
        ),
        (
            Unserved::Unheld,
            "the connection the application answered with was not held",
        ),
        (
            Unserved::Unupgraded,
            "a WebSocket was opened for a request that asks for no upgrade",
        ),
    ] {
        assert_eq!(unserved.to_string(), said);
    }
}

#[test]
fn what_every_host_answers_alike_is_answered_as_the_core_says() {
    assert_eq!(
        Unserved::Unstarted.common(),
        Some(lunarlight_moth::Unserved::Unstarted)
    );
    assert_eq!(
        Unserved::Head(HandoverError::Field).common(),
        Some(lunarlight_moth::Unserved::Unread)
    );
    assert_eq!(Unserved::Unupgraded.common(), None);
    assert_eq!(Unserved::Unforwarded.common(), None);
}
