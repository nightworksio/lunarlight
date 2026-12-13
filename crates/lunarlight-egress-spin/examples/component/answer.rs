//! How a test component answers its host: what its suite said, written as
//! the body of the response, which the host's script reads.
//!
//! Both components of the Spin hosts are served this way. No executor runs
//! in a component: the host answers each call before the component runs
//! on, so what the suite does is over by the time it is polled once.

use std::future::Future;

use wasip2::exports::http::incoming_handler::ResponseOutparam;
use wasip2::http::types::{Fields, OutgoingBody, OutgoingResponse};

/// Answers what `said` answers when it is polled once, or that it waited.
pub(crate) fn serve(out: ResponseOutparam, said: impl Future<Output = String>) {
    let said = lunarlight_testkit::answered(said).unwrap_or_else(|waiting| waiting.to_string());
    answer(out, &said);
}

/// Answers `said`, or as much of it as the host takes: a part is not what
/// the test waits for, so it fails on it.
fn answer(out: ResponseOutparam, said: &str) -> Option<()> {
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
