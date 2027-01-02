use super::*;

#[test]
fn each_is_answered_with_its_status_and_no_body() {
    for (unserved, status) in [
        (Unserved::Unstarted, 503),
        (Unserved::Head(HandoverError::Target), 400),
        (Unserved::Unheld, 500),
    ] {
        let sent = unserved.sent();
        assert_eq!(sent.status, status, "{unserved}");
        assert_eq!(sent.fields, Vec::<(String, Vec<u8>)>::new(), "{unserved}");
        assert_eq!(sent.body, None, "{unserved}");
    }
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
            Unserved::Unheld,
            "the connection the application answered with was not held",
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
    assert_eq!(Unserved::Unheld.common(), None);
}
