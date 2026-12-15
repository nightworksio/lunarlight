use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;

use super::*;

#[test]
fn each_runtime_error_names_its_kind_and_reads_as_a_sentence() {
    for (error, kind, said) in [
        (
            RuntimeError::Unset,
            "unset",
            "AWS_LAMBDA_RUNTIME_API is not set, so this is not running as a Lambda function's runtime",
        ),
        (
            RuntimeError::NotAnAddress,
            "not_an_address",
            "AWS_LAMBDA_RUNTIME_API names no host and port",
        ),
        (
            RuntimeError::Deadline,
            "bad_deadline",
            "the invocation's deadline is not a moment in milliseconds",
        ),
        (
            RuntimeError::TooLarge(TooLong::new(10)),
            "too_large",
            "the invocation's event is longer than is read, which is 10 bytes",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
    }
    assert_eq!(RuntimeError::TooLarge(TooLong::new(10)).most(), Some(10));
    assert_eq!(
        RuntimeError::from(TooLong::new(1)).to_string(),
        "the invocation's event is longer than is read, which is 1 byte"
    );
    // An event read within no limit names none.
    let unbound = RuntimeError::from(TooLong::new(usize::MAX));
    assert_eq!(unbound.most(), None);
    assert_eq!(
        unbound.to_string(),
        "the invocation's event is longer than is read"
    );
    assert_eq!(RuntimeError::Deadline.most(), None);
}

#[test]
fn each_reason_to_stop_names_its_kind_and_what_the_runtime_api_did() {
    let url = SecretText::plain("http://127.0.0.1:9001/2018-06-01/runtime/invocation/next");
    let error = HttpError::new(UnansweredKind::Unconnected, &url, "nothing listens");
    let unreachable = Stopped::Unreachable(error.clone());
    assert_eq!(unreachable.kind(), "unreachable");
    assert_eq!(
        unreachable.to_string(),
        format!("the runtime API could not be reached: {error}")
    );
    assert_eq!(Stopped::Refused(500).kind(), "refused");
    assert_eq!(
        Stopped::Refused(500).to_string(),
        "the runtime API answered 500"
    );
    assert_eq!(Stopped::Unidentified.kind(), "unidentified");
    assert_eq!(
        Stopped::Unidentified.to_string(),
        "the runtime API handed over an invocation without an id"
    );
}
