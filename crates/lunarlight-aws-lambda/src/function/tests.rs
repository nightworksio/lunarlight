use lunarlight_http::Headers;
use lunarlight_testkit::answered;
use serde_json::{Value as Json, json};

use super::*;
use crate::invocation::RequestId;

/// Answers each request with its path and its cookie, and sets two cookies.
struct Echo;

impl Serve for Echo {
    fn serve(
        &self,
        request: RequestPayload,
        context: Context,
    ) -> impl Future<Output = Response> + Send {
        let cookie = request
            .headers()
            .get("cookie")
            .map(|value| value.expose().as_str().to_owned())
            .unwrap_or_default();
        let headers = Headers::received([
            ("Content-Type", "text/plain"),
            ("Set-Cookie", "a=1"),
            ("Set-Cookie", "b=2"),
        ]);
        let said = format!("{} {} {cookie}", context.id(), request.path());
        core::future::ready(Response::new(201, headers, said))
    }
}

/// Answers every request with the status it is given.
struct Status(u16);

impl Serve for Status {
    fn serve(&self, _: RequestPayload, _: Context) -> impl Future<Output = Response> + Send {
        core::future::ready(Response::new(self.0, Headers::new(), ""))
    }
}

/// Answers every event with how long it is.
struct Counted;

impl Function for Counted {
    fn invoked(
        &self,
        invocation: Invocation,
    ) -> impl Future<Output = Result<SecretText, Failure>> + Send {
        let length = invocation.event().len();
        core::future::ready(Ok(SecretText::plain(length.to_string())))
    }
}

fn invocation(event: &Json) -> Invocation {
    let id = RequestId::new("request-1").unwrap();
    Invocation::new(Context::new(id), event.to_string())
}

fn request() -> Json {
    json!({
        "version": "2.0",
        "routeKey": "$default",
        "rawPath": "/hello",
        "rawQueryString": "",
        "cookies": ["session=s1", "theme=dark"],
        "headers": { "accept": "text/plain" },
        "requestContext": { "http": { "method": "GET", "path": "/hello" } },
        "isBase64Encoded": false,
    })
}

fn invoked(function: &impl Function, event: &Json) -> Result<Json, Failure> {
    answered(function.invoked(invocation(event)))
        .unwrap()
        .map(|answer| serde_json::from_str(&answer.expose()).unwrap())
}

#[test]
fn a_request_is_served_and_its_response_written_as_payload_2_0() {
    let answer = invoked(&Served::new(Echo), &request()).unwrap();
    assert_eq!(
        answer,
        json!({
            "statusCode": 201,
            "headers": { "content-type": "text/plain" },
            "cookies": ["a=1", "b=2"],
            "body": "request-1 /hello session=s1; theme=dark",
            "isBase64Encoded": false,
        })
    );
}

#[test]
fn the_answer_holds_what_the_response_held_as_secrets() {
    let answer = answered(Served::new(Echo).invoked(invocation(&request())))
        .unwrap()
        .unwrap();
    assert!(answer.holds_secret());
    assert!(!answer.to_string().contains("session=s1"));
}

#[test]
fn an_event_that_is_no_request_goes_to_the_function_it_is_handed_to() {
    let scheduled = json!({ "source": "aws.events", "detail-type": "Scheduled Event" });
    let refused = invoked(&Served::new(Echo), &scheduled).unwrap_err();
    assert_eq!(refused.kind(), Failure::UNHANDLED_EVENT);
    assert_eq!(
        refused.message(),
        "the function takes HTTP requests of payload 2.0 alone"
    );
    let handed = invoked(&Served::new(Echo).otherwise(Counted), &scheduled).unwrap();
    assert_eq!(handed, json!(scheduled.to_string().len()));
    // A request is still served, and not handed on.
    let served = invoked(&Served::new(Echo).otherwise(Counted), &request()).unwrap();
    assert_eq!(served["statusCode"], json!(201));
}

#[test]
fn an_event_that_cannot_be_read_fails_with_why() {
    let mut malformed = request();
    malformed["requestContext"]["http"]["method"] = json!("get");
    let failed = invoked(&Served::new(Echo), &malformed).unwrap_err();
    assert_eq!(failed.kind(), Failure::UNREADABLE_EVENT);
    assert_eq!(
        failed.message(),
        "the event is not written as Lambda writes a request"
    );
    let unread = answered(
        Served::new(Echo)
            .otherwise(Counted)
            .invoked(Invocation::new(
                Context::new(RequestId::new("request-1").unwrap()),
                "not json",
            )),
    )
    .unwrap()
    .unwrap_err();
    assert_eq!(unread.kind(), Failure::UNREADABLE_EVENT);
    assert_eq!(unread.message(), "the event is not JSON");
}

#[test]
fn a_request_is_read_within_the_limits_it_is_given() {
    let short = Limits::new().bytes(16);
    let failed = invoked(&Served::new(Echo).within(short), &request()).unwrap_err();
    assert_eq!(failed.kind(), Failure::UNREADABLE_EVENT);
    assert_eq!(failed.message(), "the event is longer than is read");
    assert!(invoked(&Served::new(Echo).within(Limits::new()), &request()).is_ok());
}

#[test]
fn a_response_lambda_cannot_answer_with_fails() {
    for status in [99, 600] {
        let failed = invoked(&Served::new(Status(status)), &request()).unwrap_err();
        assert_eq!(failed.kind(), Failure::UNWRITABLE_RESPONSE);
        assert_eq!(
            failed.message(),
            "a response's status is not from 100 to 599"
        );
    }
    for status in [100, 599] {
        let answer = invoked(&Served::new(Status(status)), &request()).unwrap();
        assert_eq!(answer["statusCode"], json!(status));
    }
}

#[test]
fn a_function_and_a_server_are_each_their_own_trait_object() {
    let function: Box<dyn DynFunction> = Box::new(Served::new(Echo));
    assert!(invoked(&function, &request()).is_ok());
    let serve: Box<dyn DynServe> = Box::new(Echo);
    assert!(invoked(&Served::new(serve), &request()).is_ok());
    let unhandled: &dyn DynFunction = &Unhandled;
    assert_eq!(
        invoked(&unhandled, &request()).unwrap_err().kind(),
        Failure::UNHANDLED_EVENT
    );
}
