//! What DynamoDB answers.

use lunarlight_http::Response;
use lunarlight_store::StoreError;
use serde_json::Value;

/// What DynamoDB calls an item that is not as a write expected it.
const UNEXPECTED: &str = "ConditionalCheckFailedException";

/// The errors that say to ask again, which have the status of one that says the
/// request is wrong: it was too busy, another region of a global table was
/// writing the same item, or a transaction was.
const ASK_AGAIN: [&str; 5] = [
    "ProvisionedThroughputExceededException",
    "ReplicatedWriteConflictException",
    "RequestLimitExceeded",
    "ThrottlingException",
    "TransactionConflictException",
];

/// What DynamoDB calls a transaction it made none of.
const CANCELLED: &str = "TransactionCanceledException";

/// The reasons a transaction was cancelled for that say to ask again: an item
/// was being written by another, or the table was too busy.
const CANCELLED_AGAIN: [&str; 3] = [
    "ProvisionedThroughputExceeded",
    "ThrottlingError",
    "TransactionConflict",
];

/// The body of `response` as JSON, where it is.
fn body(response: &Response) -> Option<Value> {
    let body = response.body.as_deref().unwrap_or_default();
    serde_json::from_slice::<Value>(body).ok()
}

/// The name of the error `body` tells, where it is one of letters alone.
fn error_name(body: Option<&Value>) -> Option<&str> {
    let name = body.and_then(|body| body.get("__type")?.as_str());
    // `com.amazonaws.dynamodb.v20120810#ResourceNotFoundException`
    let name = name.and_then(|name| name.rsplit('#').next());
    name.filter(|name| name.bytes().all(|byte| byte.is_ascii_alphabetic()))
}

/// The place of the item whose condition did not hold, where `response`
/// cancelled a transaction for it, and nothing where it cancelled none.
///
/// DynamoDB gives a reason for each item of a transaction it cancelled, in
/// the order they were sent, `None` for each it had no reason against. Where
/// no condition failed, the transaction is answered by the other reasons:
/// asked again where one says to, and refused otherwise. A reason is told by
/// its code alone, as an error is by its name.
pub(crate) fn cancelled(response: &Response) -> Result<Option<usize>, StoreError> {
    let body = body(response);
    if response.succeeded() || error_name(body.as_ref()) != Some(CANCELLED) {
        return Ok(None);
    }
    let reasons = body
        .as_ref()
        .and_then(|body| body.get("CancellationReasons"));
    let reasons = reasons
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let codes: Vec<&str> = reasons
        .iter()
        .map(|reason| {
            reason
                .get("Code")
                .and_then(Value::as_str)
                .unwrap_or_default()
        })
        .collect();
    if let Some(place) = codes
        .iter()
        .position(|code| *code == "ConditionalCheckFailed")
    {
        return Ok(Some(place));
    }
    let said = format!("DynamoDB answered {} {CANCELLED}", response.status);
    if codes.iter().any(|code| CANCELLED_AGAIN.contains(code)) {
        return Err(StoreError::unavailable(said));
    }
    Err(StoreError::refused(said))
}

/// The body of `response`, or nothing where a condition did not hold.
///
/// An error is told by its name alone. Its message may quote the request, and with it
/// the session token the request was signed with.
pub(crate) fn answered(response: &Response) -> Result<Option<Value>, StoreError> {
    let body = body(response);
    if response.succeeded() {
        let unread = || StoreError::unavailable("DynamoDB's answer cannot be read");
        return body.map(Some).ok_or_else(unread);
    }
    let status = response.status;
    let name = error_name(body.as_ref());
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
            (400, "TransactionConflictException", FailedKind::Unavailable),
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

    fn cancelled_for(codes: &[&str]) -> Result<Option<usize>, (FailedKind, String)> {
        let reasons: Vec<Value> = codes
            .iter()
            .map(|code| json!({"Code": code, "Message": "a token"}))
            .collect();
        let body = json!({
            "__type": "com.amazonaws.dynamodb.v20120810#TransactionCanceledException",
            "CancellationReasons": reasons,
            "Message": "a token",
        });
        let response = Response::new(400, Headers::new(), body.to_string());
        cancelled(&response).map_err(|error| (error.failed(), error.reason().to_owned()))
    }

    #[test]
    fn a_cancelled_transaction_names_the_first_item_whose_condition_did_not_hold() {
        let failed = ["None", "ConditionalCheckFailed", "ConditionalCheckFailed"];
        assert_eq!(cancelled_for(&failed), Ok(Some(1)));
        let before = ["TransactionConflict", "ConditionalCheckFailed"];
        assert_eq!(cancelled_for(&before), Ok(Some(1)));
        let said = "DynamoDB answered 400 TransactionCanceledException".to_owned();
        for codes in [
            &["None", "TransactionConflict"][..],
            &["ThrottlingError"],
            &["ProvisionedThroughputExceeded", "None"],
        ] {
            let away = (FailedKind::Unavailable, said.clone());
            assert_eq!(cancelled_for(codes), Err(away), "{codes:?}");
        }
        for codes in [&["ValidationError", "None"][..], &["None"], &[]] {
            let refused = (FailedKind::Refused, said.clone());
            assert_eq!(cancelled_for(codes), Err(refused), "{codes:?}");
        }
    }

    #[test]
    fn an_answer_that_cancelled_no_transaction_is_left_to_be_read() {
        let unexpected = r#"{"__type": "x#ConditionalCheckFailedException"}"#;
        for (status, body) in [(200, "{}"), (400, unexpected), (500, "<html>")] {
            let response = Response::new(status, Headers::new(), body);
            assert_eq!(cancelled(&response).ok(), Some(None), "{status} {body}");
        }
        let succeeded = r#"{"__type": "x#TransactionCanceledException"}"#;
        let answered = cancelled(&Response::new(200, Headers::new(), succeeded));
        assert_eq!(answered.ok(), Some(None));
    }
}
