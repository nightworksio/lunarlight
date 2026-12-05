//! When a fake does what it is asked.

use std::future::ready;

/// What `answer` says, once it is waited for. A call that nobody waits for does
/// nothing to a real host, so it does nothing to a fake.
pub(crate) async fn awaited<T>(answer: impl FnOnce() -> T) -> T {
    ready(answer()).await
}
