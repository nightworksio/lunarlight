//! What the tests of several flows share.

use lunarlight_http::{Request, Step};

/// The request a flow's `step` sends: a test that calls it expects the
/// flow to ask for more.
pub(crate) fn sent<T>(step: Step<T>) -> Request {
    lunarlight_testkit::exchange::sent(step).expect("the flow is done")
}
