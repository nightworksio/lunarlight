//! What DynamoDB answers.

use lunarlight_http::Response;
use lunarlight_store::StoreError;
use serde_json::Value;

/// What DynamoDB calls an item that is not as a write expected it.
const UNEXPECTED: &str = "ConditionalCheckFailedException";

/// The errors that say to ask again, which have the status of one that says the
/// request is wrong: it was too busy, or another region of a global table was
/// writing the same item.
const ASK_AGAIN: [&str; 4] = [
    "ProvisionedThroughputExceededException",
    "ReplicatedWriteConflictException",
    "RequestLimitExceeded",
    "ThrottlingException",
];

/// The body of `response`, or nothing where a condition did not hold.
///
/// An error is told by its name alone. Its message may quote the request, and with it
/// the session token the request was signed with.
pub(crate) fn answered(response: &Response) -> Result<Option<Value>, StoreError> {
    let body = response.body.as_deref().unwrap_or_default();
    let body = serde_json::from_slice::<Value>(body).ok();
    if response.succeeded() {
        let unread = || StoreError::unavailable("DynamoDB's answer cannot be read");
        return body.map(Some).ok_or_else(unread);
    }
    let status = response.status;
    let name = body.as_ref().and_then(|body| body.get("__type")?.as_str());
    // `com.amazonaws.dynamodb.v20120810#ResourceNotFoundException`
    let name = name.and_then(|name| name.rsplit('#').next());
    let name = name.filter(|name| name.bytes().all(|byte| byte.is_ascii_alphabetic()));
    if name == Some(UNEXPECTED) {
        return Ok(None);
    }
    let said = format!("DynamoDB answered {status} {}", name.unwrap_or_default());
    let passes = name.is_some_and(|name| ASK_AGAIN.contains(&name));
    Err(if passes || status >= 500 {
        StoreError::unavailable(said.trim_end())
    } else {
        StoreError::refused(said.trim_end())
    })
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Headers;
    use lunarlight_store::FailedKind;
    use serde_json::json;

    use super::*;

    fn told(status: u16, body: &str) -> Result<Option<Value>, (FailedKind, String)> {
        let answered = answered(&Response::new(status, Headers::new(), body));
        answered.map_err(|error| (error.failed(), error.reason().to_owned()))
    }

    #[test]
    fn an_answer_is_its_body_unless_a_condition_did_not_hold() {
        assert_eq!(told(200, r#"{"Item": 1}"#), Ok(Some(json!({"Item": 1}))));
        let unexpected =
            r#"{"__type": "com.amazonaws.dynamodb.v20120810#ConditionalCheckFailedException"}"#;
        assert_eq!(told(400, unexpected), Ok(None));
        let unread = "DynamoDB's answer cannot be read".to_owned();
        assert_eq!(told(200, "<html>"), Err((FailedKind::Unavailable, unread)));
    }

    #[test]
    fn an_error_is_told_by_its_name_alone() {
        for (status, name, failed) in [
            (400, "ResourceNotFoundException", FailedKind::Refused),
            (400, "ThrottlingException", FailedKind::Unavailable),
            (400, "RequestLimitExceeded", FailedKind::Unavailable),
            (
                400,
                "ProvisionedThroughputExceededException",
                FailedKind::Unavailable,
            ),
            (
                400,
                "ReplicatedWriteConflictException",
                FailedKind::Unavailable,
            ),
            (500, "InternalServerError", FailedKind::Unavailable),
        ] {
            let body = json!({"__type": format!("aws#{name}"), "message": "a token"});
            let said = format!("DynamoDB answered {status} {name}");
            assert_eq!(told(status, &body.to_string()), Err((failed, said)));
        }
        for body in ["", r#"{"__type": "a token"}"#, r#"{"__type": 1}"#] {
            let refused = (FailedKind::Refused, "DynamoDB answered 403".to_owned());
            assert_eq!(told(403, body), Err(refused));
        }
        let away = (FailedKind::Unavailable, "DynamoDB answered 503".to_owned());
        assert_eq!(told(503, "<html>"), Err(away));
    }
}
