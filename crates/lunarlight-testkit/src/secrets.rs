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

/// A secret's value with a sign of every way of writing a text that escapes
/// one: a slash, a plus, an ampersand, a quote, a letter outside ASCII, a
/// space, an angle bracket, an apostrophe, a backslash, a line feed and an
/// equals sign. A check that finds it however a format writes it, escaped,
/// encoded or quoted, finds any secret so written. It is assembled, so no
/// value that reads as a credential sits in a source.
#[must_use]
pub fn escaping_secret() -> String {
    ["hunt/er+2&", "\"\u{e9} <'\\\n=x"].concat()
}

/// A secret's value of 36 letters, plain and long: what a check finds
/// within a longer text, and in an encoding that breaks it over lines.
#[must_use]
pub fn long_secret() -> String {
    "long".repeat(9)
}

/// The [`escaping_secret`] and the [`long_secret`], each a secret with no
/// name: what a check for a leak of either is built over.
#[must_use]
pub fn kept_secrets() -> [Secret<String>; 2] {
    [Secret::new(escaping_secret()), Secret::new(long_secret())]
}

/// The value of each of `secrets`, in order, for a test to compare: what a
/// list of secrets a component made holds.
#[must_use]
pub fn exposed(secrets: &[Secret<String>]) -> Vec<String> {
    secrets
        .iter()
        .map(|secret| secret.expose().clone())
        .collect()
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

    #[test]
    fn the_kept_secrets_are_one_that_escapes_and_one_that_is_long() {
        let escaping = escaping_secret();
        assert_eq!(escaping, "hunt/er+2&\"\u{e9} <'\\\n=x");
        assert_eq!(long_secret(), "long".repeat(9));
        let [first, second] = kept_secrets();
        assert_eq!(first.expose(), &escaping);
        assert_eq!(second.expose(), &long_secret());
        assert_eq!((first.name(), second.name()), (None, None));
        assert_eq!(exposed(&kept_secrets()), [escaping, long_secret()]);
        assert_eq!(exposed(&[]), [] as [String; 0]);
    }
}
