//! What the tests of several flows share.

use lunarlight_http::{Request, Step};

/// The request a flow's `step` sends: a test that calls it expects the
/// flow to ask for more.
pub(crate) fn sent(step: Step<impl std::fmt::Debug>) -> Request {
    match step {
        Step::Send(request) => request,
        Step::Done(found) => panic!("done with {found:?}"),
    }
}
