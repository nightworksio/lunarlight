//! A Lambda function, and a server of its HTTP requests, that answer as a
//! test says.

use std::fmt;

use lunarlight_aws::lambda::RequestPayload;
use lunarlight_aws_lambda::{Context, Failure, Function, Invocation, Serve};
use lunarlight_http::Response;
use lunarlight_secret::SecretText;

use crate::awaited::awaited;
use crate::held::Held;

/// How a [`FakeFunction`] answers an invocation.
type Answer = Box<dyn Fn(&Invocation) -> Result<SecretText, Failure> + Send + Sync>;

/// How a [`FakeServe`] answers a request.
type Served = Box<dyn Fn(&RequestPayload, &Context) -> Response + Send + Sync>;

/// A [`Function`] that answers each invocation as the test's `answer`
/// says, at once, and keeps each event it was handed, in order. One that is
/// not awaited was handed nothing.
pub struct FakeFunction {
    answer: Answer,
    events: Held<Vec<Vec<u8>>>,
}

impl FakeFunction {
    /// The function that answers each invocation with what `answer` makes
    /// of it.
    #[must_use]
    pub fn new(
        answer: impl Fn(&Invocation) -> Result<SecretText, Failure> + Send + Sync + 'static,
    ) -> Self {
        Self {
            answer: Box::new(answer),
            events: Held::default(),
        }
    }

    /// Every event it was handed, in order.
    #[must_use]
    pub fn events(&self) -> Vec<Vec<u8>> {
        self.events.lock().clone()
    }
}

/// How many events it was handed, and nothing of what they hold: an event
/// may carry a credential.
impl fmt::Debug for FakeFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeFunction")
            .field("events", &self.events.lock().len())
            .finish_non_exhaustive()
    }
}

impl Function for FakeFunction {
    async fn invoked(&self, invocation: Invocation) -> Result<SecretText, Failure> {
        awaited(|| {
            self.events.lock().push(invocation.event().to_vec());
            (self.answer)(&invocation)
        })
        .await
    }
}

/// A [`Serve`] that answers each request as the test's `answer` says, at
/// once, and keeps the path of each request it was handed, in order. One that
/// is not awaited was handed nothing.
pub struct FakeServe {
    answer: Served,
    paths: Held<Vec<String>>,
}

impl FakeServe {
    /// The server that answers each request with what `answer` makes of it
    /// and its context.
    #[must_use]
    pub fn new(
        answer: impl Fn(&RequestPayload, &Context) -> Response + Send + Sync + 'static,
    ) -> Self {
        Self {
            answer: Box::new(answer),
            paths: Held::default(),
        }
    }

    /// The path of every request it was handed, in order.
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        self.paths.lock().clone()
    }
}

/// How many requests it was handed, and nothing of what they hold.
impl fmt::Debug for FakeServe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeServe")
            .field("requests", &self.paths.lock().len())
            .finish_non_exhaustive()
    }
}

impl Serve for FakeServe {
    async fn serve(&self, request: RequestPayload, context: Context) -> Response {
        awaited(|| {
            self.paths.lock().push(request.path().to_owned());
            (self.answer)(&request, &context)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_aws_lambda::RequestId;
    use lunarlight_http::Headers;

    use super::*;
    use crate::answered;

    fn context() -> Context {
        Context::new(RequestId::new("request-1").unwrap())
    }

    #[test]
    fn a_function_answers_as_it_is_told_and_keeps_each_event() {
        let function = FakeFunction::new(|invocation| {
            Ok(SecretText::plain(invocation.event().len().to_string()))
        });
        let answer = answered(function.invoked(Invocation::new(context(), "{}"))).unwrap();
        assert_eq!(answer.map(|text| text.expose().to_string()), Ok("2".into()));
        let failing = FakeFunction::new(|_| Err(Failure::new("Oops", "it failed")));
        drop(failing.invoked(Invocation::new(context(), "token-0")));
        let refused = answered(failing.invoked(Invocation::new(context(), "token-1")));
        assert!(refused.unwrap().is_err());
        assert_eq!(failing.events(), [b"token-1".to_vec()]);
        let shown = format!("{failing:?}");
        assert_eq!(shown, "FakeFunction { events: 1, .. }");
    }

    #[test]
    fn a_server_answers_as_it_is_told_and_keeps_each_path() {
        let server = FakeServe::new(|request, context| {
            let said = format!("{} {}", context.id().as_str(), request.path());
            Response::new(200, Headers::new(), said)
        });
        let event = br#"{"version": "2.0", "rawPath": "/notes", "requestContext": {"http": {"method": "GET", "path": "/notes"}}}"#;
        let request = RequestPayload::read(event).unwrap();
        drop(server.serve(request.clone(), context()));
        let response = answered(server.serve(request, context())).unwrap();
        assert_eq!(response.body.as_deref(), Some(&b"request-1 /notes"[..]));
        assert_eq!(server.paths(), ["/notes"]);
        assert_eq!(format!("{server:?}"), "FakeServe { requests: 1, .. }");
    }
}
