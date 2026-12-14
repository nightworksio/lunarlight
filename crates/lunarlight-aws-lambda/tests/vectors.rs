//! The shared vectors of `vectors/aws-lambda/`, run through this crate.
//!
//! They hold the conversation a runtime has with Lambda's runtime API:
//! where the API is, what each answer it gives is read as, the requests
//! that answer an invocation, and what a function that serves HTTP answers
//! an event with.
//!
//! # The shapes
//!
//! A request written is `{ "method", "url", "headers", "body", "sealed" }`:
//! the method in capitals, the URL, the headers in order as `[name,
//! value]` pairs, the body as text, and whether it is shown by its length
//! alone, as one that carries a secret is.
//!
//! - `address/…`: `input` is `{ "variables" }`, the process's environment
//!   as an object of names and texts. `expect.ok` is `{ "next" }`, the URL
//!   the next invocation is asked for at: `http://`, the address
//!   `AWS_LAMBDA_RUNTIME_API` holds, and `/2018-06-01/runtime/invocation/next`.
//!   The kinds are `unset`, where it is not set or empty, and
//!   `not_an_address`, where it holds anything but ASCII letters, digits,
//!   `.`, `-`, `_`, `:`, `[` and `]`.
//! - `invoked/…`: `input` is `{ "status", "headers", "body", "most" }`,
//!   the runtime API's answer to that request and the most of an event
//!   read, or `{ "unanswered" }`, the kind of failure the client gave
//!   instead, as `http` names it. `expect.ok` is what comes next:
//!   `{ "next": "invoked", "id", "deadline", "function_arn", "trace_id",
//!   "event" }`, the deadline in RFC 3339 and each `null` where its header
//!   was not sent; `{ "next": "unanswerable", "id", "failure" }`, an
//!   invocation answered with a failure of that kind; or `{ "next":
//!   "again" }`, where the wait timed out. The kinds are `unreachable`,
//!   for any other failure, `refused`, with the `status`, for an answer
//!   that is not a success, and `unidentified`, for one without an id
//!   that holds ASCII letters, digits, `-`, `.`, `_` and `~` alone and is
//!   not made of dots alone.
//! - `answer/…`: `input` is `{ "id", "answer", "secret" }`: an answer, and
//!   whether it holds a secret. `expect.ok` is the request that gives it.
//! - `failure/…`: `input` is `{ "id", "type", "message" }`, the id `null`
//!   for a failure to start. `expect.ok` is the request that gives it.
//! - `given/…`: `input` is `{ "status" }`, or `{ "unanswered" }`. `expect.ok`
//!   is `"accepted"`, `{ "refused": <status> }` or `"lost"`. The kind is
//!   `refused`, with the `status`, for a `5xx`.
//! - `served/…`: `input` is `{ "event", "response", "otherwise" }`: an
//!   event, the response the server answers each request with, `{
//!   "status", "headers", "body_base64" }`, and whether another function
//!   takes every other event, answering it with its length in bytes.
//!   `expect.ok` is `{ "answer" }`, the text written back, or
//!   `{ "failure" }`, the kind it fails with.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_aws::lambda::RequestPayload;
    use lunarlight_aws_lambda::{
        Context, Failure, Function, Given, Invocation, Next, RequestId, Runtime, Serve, Served,
        Stopped,
    };
    use lunarlight_http::{Headers, HttpError, Request, Response, UnansweredKind};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::answered;
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Addressed {
        variables: BTreeMap<String, String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        status: Option<u16>,
        headers: Option<Vec<(String, String)>>,
        body: Option<String>,
        most: Option<usize>,
        unanswered: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answering {
        id: String,
        answer: String,
        secret: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Failing {
        id: Option<String>,
        r#type: String,
        message: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Serving {
        event: String,
        response: Responding,
        otherwise: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Responding {
        status: u16,
        headers: Vec<(String, String)>,
        body_base64: String,
    }

    /// Answers every request with the response a case names.
    struct Fixed(Responding);

    impl Serve for Fixed {
        fn serve(&self, _: RequestPayload, _: Context) -> impl Future<Output = Response> + Send {
            let headers = Headers::received(self.0.headers.iter().cloned());
            let body = STANDARD.decode(&self.0.body_base64).unwrap();
            core::future::ready(Response::new(self.0.status, headers, body))
        }
    }

    /// Answers every event with its length in bytes.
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

    fn runtime() -> Runtime {
        Runtime::new("127.0.0.1:9001").unwrap()
    }

    fn id(text: &str) -> RequestId {
        RequestId::new(text).unwrap()
    }

    fn unanswered(name: &str) -> HttpError {
        let kind = UnansweredKind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .unwrap();
        let url = SecretText::plain("http://127.0.0.1:9001/");
        HttpError::new(kind, &url, "the case says so")
    }

    fn response(answered: Answered) -> Result<Response, HttpError> {
        if let Some(name) = answered.unanswered {
            return Err(unanswered(&name));
        }
        let headers = Headers::received(answered.headers.unwrap_or_default());
        let response = Response::new(
            answered.status.unwrap(),
            headers,
            answered.body.unwrap_or_default(),
        );
        Ok(match answered.most {
            Some(most) => response.within(most),
            None => response,
        })
    }

    fn written(request: &Request) -> Json {
        let headers: Vec<(String, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().as_str().to_owned()))
            .collect();
        json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": headers,
            "body": String::from_utf8(request.body.clone()).unwrap(),
            "sealed": request.sealed,
        })
    }

    fn stopped(stopped: &Stopped) -> Json {
        match stopped {
            Stopped::Refused(status) => json!({ "error": stopped.kind(), "status": status }),
            _ => json!({ "error": stopped.kind() }),
        }
    }

    fn address(input: Json) -> Json {
        let input: Addressed = serde_json::from_value(input).unwrap();
        match Runtime::from_vars(|name| input.variables.get(name).cloned()) {
            Ok(runtime) => json!({ "ok": { "next": runtime.next().url.expose().as_str() } }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn invoked(input: Json) -> Json {
        let input: Answered = serde_json::from_value(input).unwrap();
        let runtime = match input.most {
            Some(most) => runtime().reading(most),
            None => runtime(),
        };
        match runtime.invoked(response(input)) {
            Next::Invoked(invocation) => {
                let context = invocation.context();
                json!({ "ok": {
                    "next": "invoked",
                    "id": context.id().as_str(),
                    "deadline": context.deadline().map(|at| at.to_string()),
                    "function_arn": context.function_arn(),
                    "trace_id": context.trace_id(),
                    "event": String::from_utf8(invocation.event().to_vec()).unwrap(),
                } })
            }
            Next::Unanswerable(id, failure) => json!({ "ok": {
                "next": "unanswerable",
                "id": id.as_str(),
                "failure": failure.kind(),
            } }),
            Next::Again => json!({ "ok": { "next": "again" } }),
            Next::Stop(stop) => stopped(&stop),
        }
    }

    fn answer(input: Json) -> Json {
        let input: Answering = serde_json::from_value(input).unwrap();
        let answer = if input.secret {
            SecretText::plain("").and_secret(Secret::new(input.answer))
        } else {
            SecretText::plain(input.answer)
        };
        json!({ "ok": written(&runtime().answer(&id(&input.id), &answer)) })
    }

    fn failure(input: Json) -> Json {
        let input: Failing = serde_json::from_value(input).unwrap();
        let failure = Failure::new(input.r#type, input.message);
        let request = match input.id {
            Some(invocation) => runtime().failure(&id(&invocation), &failure),
            None => runtime().init_failure(&failure),
        };
        json!({ "ok": written(&request) })
    }

    fn given(input: Json) -> Json {
        let input: Answered = serde_json::from_value(input).unwrap();
        match Given::of(response(input)) {
            Ok(Given::Accepted) => json!({ "ok": "accepted" }),
            Ok(Given::Refused(status)) => json!({ "ok": { "refused": status } }),
            Ok(Given::Lost(_)) => json!({ "ok": "lost" }),
            Err(stop) => stopped(&stop),
        }
    }

    fn served(input: Json) -> Json {
        let input: Serving = serde_json::from_value(input).unwrap();
        let invocation = Invocation::new(Context::new(id("request-1")), input.event);
        let served = Served::new(Fixed(input.response));
        let outcome = if input.otherwise {
            answered(served.otherwise(Counted).invoked(invocation))
        } else {
            answered(served.invoked(invocation))
        };
        match outcome.unwrap() {
            Ok(answer) => json!({ "ok": { "answer": answer.expose().as_str() } }),
            Err(failure) => json!({ "ok": { "failure": failure.kind() } }),
        }
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("address") => address(input),
            Some("invoked") => invoked(input),
            Some("answer") => answer(input),
            Some("failure") => failure(input),
            Some("given") => given(input),
            Some("served") => served(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/aws-lambda"),
            "aws-lambda",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
