//! What a test asks of a value a runtime may move to another thread.

/// `value`, which the compiler lets through only where it may move to
/// another thread.
///
/// A port's futures are `Send` (ADR-0002), so a host that spawns its work
/// across threads can hold them. A test that hands a future here before it
/// polls it fails to build where one is not, which no run of the test could
/// show.
///
/// ```
/// use lunarlight_testkit::{answered, sendable};
///
/// assert_eq!(answered(sendable(async { 7 })), Ok(7));
/// ```
pub const fn sendable<T: Send>(value: T) -> T {
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_that_may_cross_threads_is_handed_back() {
        assert_eq!(sendable(7), 7);
        assert_eq!(sendable(String::from("crossed")), "crossed");
    }
}
