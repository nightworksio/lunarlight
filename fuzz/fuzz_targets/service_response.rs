//! The response a target that reads a service's answers makes of its
//! input, so that each of them splits the input the same way. It is no
//! target itself: `forge_read`, `llm_read` and `translate_read` each take
//! it in.

use lunarlight_http::{Headers, Response};

/// A response of `status` made of `rest`. Where there is a `header` to
/// read it with, its value is the text up to the first newline and the
/// body is what follows that newline; where there is none, the body is
/// all of `rest`.
pub fn response(status: u16, header: Option<&str>, rest: &[u8]) -> Response {
    let Some(name) = header else {
        return Response::new(status, Headers::new(), rest);
    };
    let split = rest
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(rest.len());
    let (value, body) = rest.split_at(split);
    // A response's headers are held as they arrived, as a client holds them.
    let value = String::from_utf8_lossy(value).into_owned();
    Response::new(
        status,
        Headers::received([(name, value)]),
        body.get(1..).unwrap_or_default(),
    )
}
