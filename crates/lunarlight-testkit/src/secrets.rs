//! Secrets a test names.

use std::collections::BTreeMap;
use std::future::{Future, ready};

use lunarlight_secret::{Secret, SecretError, Secrets};

/// A [`Secrets`] with the secrets a test gave it. Any other is missing.
#[derive(Debug, Clone, Default)]
pub struct FakeSecrets(BTreeMap<String, Result<Secret<String>, SecretError>>);

impl FakeSecrets {
    /// The secrets, with `name` set to `value`.
    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.0
            .insert(name.to_owned(), Ok(Secret::named(name, value)));
        self
    }

    /// The secrets, where the one that `error` names cannot be read.
    #[must_use]
    pub fn failing(mut self, error: SecretError) -> Self {
        self.0.insert(error.name().to_owned(), Err(error));
        self
    }
}

impl Secrets for FakeSecrets {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        let missing = || SecretError::Missing {
            name: name.to_owned(),
        };
        ready(self.0.get(name).cloned().unwrap_or_else(|| Err(missing())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;

    #[test]
    fn a_secret_that_was_set_is_read_and_any_other_is_missing() {
        let clashing = SecretError::Clashing {
            name: "KEY".to_owned(),
        };
        let secrets = FakeSecrets::default()
            .with("TOKEN", "tok-4f9a")
            .failing(clashing.clone());
        let token = finished(secrets.get("TOKEN")).unwrap();
        assert_eq!(token, Secret::named("TOKEN", "tok-4f9a"));
        assert_eq!(finished(secrets.get("KEY")), Err(clashing));
        assert_eq!(
            finished(secrets.get("OTHER")),
            Err(SecretError::Missing {
                name: "OTHER".to_owned()
            })
        );
        assert!(!format!("{secrets:?}").contains("tok-4f9a"));
    }
}
