use super::*;
use crate::headers::Headers;

fn answer(status: u16) -> Response {
    Response::new(status, Headers::default(), "")
}

#[test]
fn a_session_error_names_its_kind_and_status() {
    let refused = SessionError::new(SessionKind::Refused, &answer(403));
    assert_eq!((refused.kind(), refused.status()), ("refused", 403));
    assert_eq!(
        refused.to_string(),
        "the service refused to sign in: it answered 403"
    );
    let unopened = SessionError::new(SessionKind::Unopened, &answer(200));
    assert_eq!(unopened.kind(), "unopened");
    assert_eq!(
        unopened.to_string(),
        "the service opened no session: it answered 200"
    );
    assert_eq!((SIGNED_OUT, HANDED), (401, 409));
}
