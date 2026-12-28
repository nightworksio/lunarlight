use std::error::Error as _;

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_store::FailedKind;

use super::*;

fn unanswered(kind: UnansweredKind) -> Error {
    let url = SecretText::plain("https://api.github.com/repos/a/b");
    Error::unanswered(HttpError::new(kind, &url, "no answer"))
}

#[test]
fn what_may_be_answered_later_is_unavailable_and_the_rest_refused() {
    for (error, failed_kind) in [
        (
            unanswered(UnansweredKind::TimedOut),
            FailedKind::Unavailable,
        ),
        (
            unanswered(UnansweredKind::Unconnected),
            FailedKind::Unavailable,
        ),
        (unanswered(UnansweredKind::Refused), FailedKind::Refused),
        (unanswered(UnansweredKind::Unsendable), FailedKind::Refused),
    ] {
        let reason = error.to_string();
        let source = error.clone();
        let failed = store_error(error);
        assert_eq!(failed.failed(), failed_kind, "{reason}");
        assert_eq!(failed.reason(), reason);
        let came = failed
            .source()
            .and_then(|came| came.downcast_ref::<Error>());
        assert_eq!(came, Some(&source));
    }
}
