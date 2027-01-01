//! A source of credentials that answers as a test says.

use lunarlight_aws::{CredentialsError, Dated, Provide};

use crate::awaited::awaited;
use crate::held::Held;
use crate::in_turn::InTurn;

/// A [`Provide`] that answers what a test gave it, in turn, and the last of
/// it for ever after, and counts how often it was asked.
///
/// Its `Debug` shows nothing of what it holds.
///
/// ```
/// use lunarlight_aws::{Credentials, CredentialsError, CredentialsKind, Dated, Provide};
/// use lunarlight_secret::Secret;
/// use lunarlight_testkit::{FakeProvide, answered};
///
/// let keys = Dated::lasting(Credentials::new(Secret::new("id"), Secret::new("key")));
/// let down = CredentialsError::new(CredentialsKind::Unavailable, "the source is down");
/// let provide = FakeProvide::answering(Ok(keys.clone())).then(Err(down.clone()));
/// assert_eq!(answered(provide.credentials())?, Ok(keys));
/// assert_eq!(answered(provide.credentials())?, Err(down));
/// assert_eq!(provide.asked(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct FakeProvide(Held<InTurn<Result<Dated, CredentialsError>>>);

impl FakeProvide {
    /// A source that answers `first`.
    #[must_use]
    pub fn answering(first: Result<Dated, CredentialsError>) -> Self {
        Self(Held::from(InTurn::of(first)))
    }

    /// The same, which answers `next` after what it was given before.
    #[must_use]
    pub fn then(self, next: Result<Dated, CredentialsError>) -> Self {
        self.0.lock().push(next);
        self
    }

    /// How often it was asked.
    #[must_use]
    pub fn asked(&self) -> usize {
        self.0.lock().asked()
    }
}

impl Provide for FakeProvide {
    async fn credentials(&self) -> Result<Dated, CredentialsError> {
        awaited(|| self.0.lock().next()).await
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_aws::{Credentials, CredentialsKind};
    use lunarlight_secret::Secret;

    use super::*;
    use crate::testing::finished;

    #[test]
    fn a_source_answers_each_in_turn_and_the_last_for_ever_after() {
        let keys = |id: &'static str| {
            Dated::lasting(Credentials::new(Secret::new(id), Secret::new("hunter2")))
        };
        let down = CredentialsError::new(CredentialsKind::Unavailable, "down");
        let provide = FakeProvide::answering(Ok(keys("first")))
            .then(Err(down.clone()))
            .then(Ok(keys("last")));
        assert_eq!(provide.asked(), 0);
        for wanted in [
            Ok(keys("first")),
            Err(down),
            Ok(keys("last")),
            Ok(keys("last")),
        ] {
            assert_eq!(finished(provide.credentials()), wanted);
        }
        assert_eq!(provide.asked(), 4);
        assert_eq!(format!("{provide:?}"), "FakeProvide(..)");
    }
}
