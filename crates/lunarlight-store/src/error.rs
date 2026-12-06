//! Why a store did not do what it was asked.

use std::fmt;

use lunarlight_secret::withheld::Quoted;

/// Which side a store failed on.
///
/// What tells the two apart is what may be done next. A store that could not
/// be reached may answer the same question later, and one that refused it will
/// refuse it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FailedKind {
    /// The store could not be reached, was busy for too long, or went away
    /// before it answered. A write may have been kept all the same.
    Unavailable,
    /// The store answered, and the answer was no: the statement is wrong, a
    /// constraint forbids it, or a value is more than it holds. Nothing was
    /// written.
    Refused,
}

impl FailedKind {
    /// The kind's name, in `snake_case`: the same in every language, whatever
    /// the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::Refused => "refused",
        }
    }
}

/// A store did not do what it was asked.
///
/// A driver's own account of a failure may quote the address it connected to,
/// login and all, so the reason is kept as a [`Quoted`], where what reads as a
/// credential is taken out of it. That is a net and not a licence: a value that
/// is nobody's password reads like any other word, so an adapter hands over no
/// text that a database may have put a value into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError {
    failed: FailedKind,
    reason: Quoted,
}

impl StoreError {
    /// The store could not be reached, for `reason`.
    #[must_use]
    pub fn unavailable(reason: impl fmt::Display) -> Self {
        Self::new(FailedKind::Unavailable, reason)
    }

    /// The store refused what it was asked, for `reason`.
    #[must_use]
    pub fn refused(reason: impl fmt::Display) -> Self {
        Self::new(FailedKind::Refused, reason)
    }

    /// The store failed on the side `failed` names, for `reason`: for what
    /// passes an error on with more said, on the side it failed on.
    #[must_use]
    pub fn new(failed: FailedKind, reason: impl fmt::Display) -> Self {
        Self {
            failed,
            reason: Quoted::new(reason),
        }
    }

    /// Which side it failed on.
    #[must_use]
    pub const fn failed(&self) -> FailedKind {
        self.failed
    }

    /// The error's kind, in `snake_case`: the name of the side it failed
    /// on, as [`FailedKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.failed.name()
    }

    /// Why, without any credential the store quoted.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.reason.as_str()
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = &self.reason;
        match self.failed {
            FailedKind::Unavailable => write!(f, "the store could not be reached: {reason}"),
            FailedKind::Refused => write!(f, "the store refused: {reason}"),
        }
    }
}

impl std::error::Error for StoreError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::a_credential;

    #[test]
    fn an_error_says_which_side_failed_and_why() {
        let away = StoreError::unavailable("no answer in 5s");
        assert_eq!(away.failed(), FailedKind::Unavailable);
        assert_eq!(away.kind(), "unavailable");
        assert_eq!(away.reason(), "no answer in 5s");
        assert_eq!(
            away.to_string(),
            "the store could not be reached: no answer in 5s"
        );
        let refused = StoreError::refused("no such table: notes");
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(refused.kind(), "refused");
        assert_eq!(refused.failed().name(), refused.kind());
        assert_eq!(
            refused.to_string(),
            "the store refused: no such table: notes"
        );
    }

    #[test]
    fn an_error_is_made_on_the_side_it_is_named() {
        for failed in [FailedKind::Unavailable, FailedKind::Refused] {
            let error = StoreError::new(failed, format_args!("statement {}: busy", 2));
            assert_eq!(error.failed(), failed);
            assert_eq!(error.reason(), "statement 2: busy");
        }
        assert_eq!(
            StoreError::new(FailedKind::Refused, "no"),
            StoreError::refused("no")
        );
    }

    #[test]
    fn a_login_a_driver_quotes_is_taken_out() {
        let login = a_credential();
        for error in [
            StoreError::unavailable(format_args!("postgres://ada:{login}@db.example is down")),
            StoreError::refused(format_args!("password={login} is wrong")),
        ] {
            let said = format!("{error} {error:?}");
            assert!(!said.contains(&login), "{said}");
            assert!(said.contains("[REDACTED"), "{said}");
        }
    }
}
