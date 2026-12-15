use lunarlight_http::TooLong;

use super::*;

#[test]
fn a_failure_holds_its_kind_and_its_message() {
    let failure = Failure::new("Function.Refused", "no such user");
    assert_eq!(failure.kind(), "Function.Refused");
    assert_eq!(failure.message(), "no such user");
    assert_eq!(failure.to_string(), "Function.Refused: no such user");
}

#[test]
fn a_failure_is_written_as_the_object_lambda_takes() {
    let failure = Failure::new("Function.Refused", "a \"quoted\" line\nand another");
    assert_eq!(
        failure.written(),
        r#"{"errorMessage":"a \"quoted\" line\nand another","errorType":"Function.Refused"}"#
    );
}

#[test]
fn the_runtime_s_own_failures_say_what_went_wrong() {
    let unreadable = Failure::unreadable(RuntimeError::TooLarge(TooLong::new(10)));
    assert_eq!(unreadable.kind(), "Runtime.UnreadableInvocation");
    assert_eq!(
        unreadable.message(),
        "the invocation's event is longer than is read, which is 10 bytes"
    );
    let refused = Failure::refused(413);
    assert_eq!(refused.kind(), "Runtime.RefusedAnswer");
    assert_eq!(
        refused.message(),
        "the runtime API refused the function's answer with 413"
    );
    for (kind, written) in [
        (Failure::UNHANDLED_EVENT, "Runtime.UnhandledEvent"),
        (Failure::UNREADABLE_EVENT, "Runtime.UnreadableEvent"),
        (
            Failure::UNREADABLE_INVOCATION,
            "Runtime.UnreadableInvocation",
        ),
        (Failure::UNWRITABLE_RESPONSE, "Runtime.UnwritableResponse"),
        (Failure::REFUSED_ANSWER, "Runtime.RefusedAnswer"),
    ] {
        assert_eq!(kind, written);
    }
}
