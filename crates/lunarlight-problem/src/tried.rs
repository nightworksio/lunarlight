//! Saying how hard something was tried before it was reported.
//!
//! A service that is still starting, a connection reset while its host
//! restarts, a name that resolved a moment late: these fail once and work on
//! the next breath, so whoever asks tries again before it says anything, and
//! reports only what survives. What survived is then worth more than a
//! failure nobody tried again: "it did not answer" and "it did not answer
//! three times" are different claims, and the second is the one worth acting
//! on.
//!
//! How often to try and how long to wait is not decided here. Whoever tried
//! knows how many attempts it made, and hands that over as a number.

/// How a failure reads that was still there after `attempts` in all, the
/// first among them, so every surface says it the same way.
///
/// Nothing where it was tried once: claiming persistence for something
/// nobody tried again is an overstatement in the other direction.
///
/// ```
/// use lunarlight_problem::still_failing;
///
/// assert_eq!(still_failing(1), None);
/// assert_eq!(still_failing(3).as_deref(), Some("still failing after 3 attempts"));
/// ```
#[must_use]
pub fn still_failing(attempts: u32) -> Option<String> {
    (attempts >= 2).then(|| format!("still failing after {attempts} attempts"))
}

#[cfg(test)]
mod tests {
    use super::still_failing;

    #[test]
    fn only_something_tried_again_is_called_persistent() {
        assert_eq!(still_failing(0), None, "nobody tried at all");
        assert_eq!(still_failing(1), None, "nobody tried twice");
        assert_eq!(
            still_failing(2).as_deref(),
            Some("still failing after 2 attempts")
        );
        assert_eq!(
            still_failing(u32::MAX).as_deref(),
            Some("still failing after 4294967295 attempts")
        );
    }
}
