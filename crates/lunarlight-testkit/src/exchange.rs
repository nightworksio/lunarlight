//! The answer a test hands a flow, and the header it reads of what was
//! asked.
//!
//! A test of a flow hands it answers and reads what it asked, and each
//! crate's tests wrote the same few lines for both. They are here once.

use lunarlight_http::{Headers, Request, Response};

/// An answer of `status` with `headers`, as a server sends them, and
/// `body`, whether it is held as text or as bytes.
#[must_use]
pub fn response(status: u16, headers: &[(&str, &str)], body: impl AsRef<[u8]>) -> Response {
    let body = body.as_ref().to_vec();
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
}
