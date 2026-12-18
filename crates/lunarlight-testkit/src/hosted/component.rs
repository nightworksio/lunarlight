//! How a test component answers the host that serves it over `wasi:http`,
//! with the `component` feature: each crate's component of the test answers
//! through [`serve`], so each answers alike.
//!
//! It is built for `wasm32-wasip2` alone, and its mutants are tested by the
//! suites of the components that answer through it, inside their host.

#![cfg(feature = "component")]

/// Answers the host that serves a test component, over `wasi:http`, with
/// what `said` answers when it is polled once, or that it waited: the body
/// of the response is what the host's script reads.
///
/// No executor runs in a component: the host answers each call before the
/// component runs on, so what the suite does is over by the time it is
/// polled once. With the `component` feature, on `wasm32-wasip2`.
pub fn serve(
    out: wasip2::exports::http::incoming_handler::ResponseOutparam,
    said: impl std::future::Future<Output = String>,
) {
    let said = crate::answered(said).unwrap_or_else(|waiting| waiting.to_string());
    answer(out, &said);
}

/// Answers `said`, or as much of it as the host takes: a part is not what
/// the test waits for, so it fails on it.
fn answer(
    out: wasip2::exports::http::incoming_handler::ResponseOutparam,
    said: &str,
) -> Option<()> {
    use wasip2::exports::http::incoming_handler::ResponseOutparam;
    use wasip2::http::types::{Fields, OutgoingBody, OutgoingResponse};

    let response = OutgoingResponse::new(Fields::new());
    let body = response.body().ok()?;
    ResponseOutparam::set(out, Ok(response));
    let stream = body.write().ok()?;
    for part in said.as_bytes().chunks(4096) {
        stream.blocking_write_and_flush(part).ok()?;
    }
    drop(stream);
    OutgoingBody::finish(body, None).ok()
}
