//! The pieces of an exchange a test of a flow writes and reads.
//!
//! A test of a flow hands it answers and reads what it asked, and each
//! crate's tests wrote the same few lines for both. They are here once.

use std::fmt::Debug;

use lunarlight_http::{Headers, Request, Response, Step};

/// An answer of `status` with `headers`, as a server sends them, and
/// `body`.
#[must_use]
pub fn response(status: u16, headers: &[(&str, &str)], body: impl Into<Vec<u8>>) -> Response {
    Response::new(status, Headers::received(headers.iter().copied()), body)
}

/// The value of the header `name` of `request`, exposed for the test to
/// compare, where it has one.
#[must_use]
pub fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers
        .get(name)
        .map(|value| value.expose().to_string())
}

/// The request a flow's `step` sends.
///
/// # Panics
///
/// Where the flow is done instead, naming what it found: the test expected
/// it to ask for more.
pub fn sent(step: Step<impl Debug>) -> Request {
    match step {
        Step::Send(request) => request,
        Step::Done(found) => panic!("done with {found:?}"),
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Method;

    use super::*;

    #[test]
    fn an_answer_holds_its_status_its_headers_and_its_body() {
        let answer = response(201, &[("Location", "/a"), ("ETag", "\"1\"")], "made");
        assert_eq!(answer.status, 201);
        let headers: Vec<_> = answer
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.expose().to_string()))
            .collect();
        assert_eq!(
            headers,
            [("Location", "/a".to_owned()), ("ETag", "\"1\"".to_owned())]
        );
        assert_eq!(answer.body.as_deref(), Some(&b"made"[..]));
        assert_eq!(response(204, &[], Vec::new()).headers.iter().count(), 0);
    }

    #[test]
    fn a_header_is_read_where_the_request_has_it() {
        let mut request = Request::new(Method::Get, "https://a.example/".into());
        request.headers.add("Accept", "text/plain".into());
        assert_eq!(header(&request, "accept").as_deref(), Some("text/plain"));
        assert_eq!(header(&request, "Range"), None);
    }

    #[test]
    fn a_step_that_sends_hands_its_request_over() {
        let request = Request::new(Method::Get, "https://a.example/".into());
        let found = sent(Step::<()>::Send(request));
        assert_eq!(found.url.expose().to_string(), "https://a.example/");
    }

    #[test]
    #[should_panic(expected = "done with 7")]
    fn a_step_that_is_done_is_no_request() {
        drop(sent(Step::Done(7)));
    }
}
