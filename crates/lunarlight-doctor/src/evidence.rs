//! What a check saw, in a form that cannot carry a credential by accident.

use std::fmt;

use lunarlight_secret::{REDACTED, SecretText, Segment};
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// One thing a check saw that led to its finding: a setting and its value, a
/// version, a path, the answer a service gave.
///
/// A doctor prints configuration, and configuration is where credentials
/// live, so evidence is the part of a report most likely to leak one. The
/// value is therefore a [`SecretText`], which keeps a secret apart from the
/// plain text around it and has no way to print one:
///
/// - [`shown`](Self::shown) takes anything that becomes a `SecretText`. A
///   URL with a password in it is shown with its host readable and its
///   password redacted, with nothing guessed. A `Secret` alone is shown as
///   its redaction.
/// - [`displayed`](Self::displayed) takes any other value through its
///   `Display`: a number, a path, a version. A type that holds a credential
///   has a `Display` that prints its redaction, so one handed here by
///   mistake is recorded redacted too.
/// - [`withheld`](Self::withheld) takes no value at all, for the check that
///   knows a credential is set and never held it.
///
/// No renderer, `Debug` or `Serialize` of a report asks a `SecretText` for
/// its values, so a credential that reached this type as a secret does not
/// leave it. What this cannot catch is a credential that is already plain
/// text by the time the check holds it. A check that reads one says which
/// part is secret where it reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(
        description = "One thing a check saw that led to its finding: a setting and its value, a version, a path, the answer a service gave.",
        transform = crate::schema::every_key
    )
)]
pub struct Evidence {
    /// What was looked at, such as a setting's key or `version`.
    name: String,
    /// What it held, as text, with any credential inside it redacted. Null
    /// where the whole value is a credential: it is set, and a report never
    /// says what it is.
    #[cfg_attr(test, schemars(with = "Option<String>"))]
    value: Option<SecretText>,
}

impl Evidence {
    /// Evidence whose value a report prints, less the secrets in it.
    ///
    /// Plain text is given as a `&str` or a `String`, a credential as a
    /// `Secret`, and a value made of both as the `SecretText` that keeps
    /// them apart.
    #[must_use]
    pub fn shown(name: impl Into<String>, value: impl Into<SecretText>) -> Self {
        Self {
            name: name.into(),
            value: Some(value.into()),
        }
    }

    /// Evidence whose value is whatever its `Display` writes: a count, a
    /// duration, a path.
    ///
    /// The value is written out here, once, so a value that redacts itself
    /// when it is displayed is recorded redacted.
    #[must_use]
    pub fn displayed(name: impl Into<String>, value: &(impl fmt::Display + ?Sized)) -> Self {
        Self::shown(name, value.to_string())
    }

    /// Evidence that a value is there, without the value: a credential that
    /// is set, a key that was read.
    #[must_use]
    pub fn withheld(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
        }
    }

    /// What was looked at.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it held, or `None` where no value was ever handed over
    /// ([`withheld`](Self::withheld)).
    #[must_use]
    pub const fn value(&self) -> Option<&SecretText> {
        self.value.as_ref()
    }

    /// Whether the whole value is withheld: none was handed over, or what
    /// was is made of secrets and no plain text.
    ///
    /// This is what the JSON report writes `null` for. A value that is
    /// partly plain is written as text, with its secrets redacted.
    #[must_use]
    pub fn is_withheld(&self) -> bool {
        self.value.as_ref().is_none_or(|value| {
            let segments = value.segments();
            let secret = segments
                .iter()
                .any(|segment| matches!(segment, Segment::Secret(_)));
            let plain = segments
                .iter()
                .any(|segment| matches!(segment, Segment::Plain(text) if !text.is_empty()));
            secret && !plain
        })
    }

    /// What a renderer for people prints as the value: the text with each
    /// secret in it redacted, or [`REDACTED`] where no value was handed
    /// over.
    #[must_use]
    pub fn printed(&self) -> String {
        self.value
            .as_ref()
            .map_or_else(|| REDACTED.to_owned(), SecretText::redacted)
    }
}

/// Written by hand and not derived, because the value is not written as it
/// is held: `null` where the whole of it is withheld, and its redacted text
/// otherwise. The schema's tests hold this to the published format.
impl Serialize for Evidence {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = (!self.is_withheld()).then(|| self.printed());
        let mut evidence = serializer.serialize_struct("Evidence", 2)?;
        evidence.serialize_field("name", &self.name)?;
        evidence.serialize_field("value", &value)?;
        evidence.end()
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;
    use serde_json::json;

    use super::*;

    const KEY: &str = "hunter2-hunter2";

    /// Everything that could print `evidence`, in one text.
    fn every_writing(evidence: &Evidence) -> String {
        format!(
            "{evidence:?} {:?} {} {}",
            evidence.value(),
            evidence.printed(),
            serde_json::to_string(evidence).unwrap()
        )
    }

    #[test]
    fn shown_evidence_carries_its_value_as_text() {
        let version = Evidence::shown("version", "8.5.7");
        assert_eq!(version.name(), "version");
        assert_eq!(version.value(), Some(&SecretText::plain("8.5.7")));
        assert_eq!(version.printed(), "8.5.7");
        assert!(!version.is_withheld());
        assert_eq!(
            serde_json::to_value(&version).unwrap(),
            json!({ "name": "version", "value": "8.5.7" })
        );
        let owned = Evidence::shown(String::from("path"), String::from("app.toml"));
        assert_eq!(owned.printed(), "app.toml");
    }

    #[test]
    fn a_value_is_shown_through_its_display() {
        let attempts = Evidence::displayed("cache.attempts", &12_u8);
        assert_eq!(attempts, Evidence::shown("cache.attempts", "12"));
        let unsized_text: &str = "text";
        assert_eq!(
            Evidence::displayed("a", unsized_text),
            Evidence::shown("a", "text")
        );
        // A secret handed over through its `Display` is already redacted.
        let secret = Secret::<String>::named("CACHE_KEY", KEY);
        let displayed = Evidence::displayed("key", &secret);
        assert_eq!(displayed.printed(), "[REDACTED:CACHE_KEY]");
        assert!(!every_writing(&displayed).contains(KEY));
    }

    #[test]
    fn withheld_evidence_holds_no_value_to_print() {
        let key = Evidence::withheld("CACHE_KEY");
        assert_eq!(key.name(), "CACHE_KEY");
        assert_eq!(key.value(), None);
        assert!(key.is_withheld());
        assert_eq!(key.printed(), "[REDACTED]");
        assert_eq!(
            serde_json::to_value(&key).unwrap(),
            json!({ "name": "CACHE_KEY", "value": null })
        );
    }

    #[test]
    fn a_value_that_is_all_secret_is_withheld_whole() {
        let unnamed = Evidence::shown("key", Secret::new(KEY));
        assert!(unnamed.is_withheld());
        assert_eq!(unnamed.printed(), "[REDACTED]");
        assert_eq!(
            serde_json::to_value(&unnamed).unwrap(),
            json!({ "name": "key", "value": null })
        );
        let named = Evidence::shown("key", Secret::named("CACHE_KEY", KEY));
        assert!(named.is_withheld());
        assert_eq!(named.printed(), "[REDACTED:CACHE_KEY]");
        let two = SecretText::secret(Secret::new(KEY))
            .then("")
            .then_secret(Secret::new(KEY));
        let pair = Evidence::shown("pair", two);
        assert!(pair.is_withheld());
        assert_eq!(pair.printed(), "[REDACTED][REDACTED]");
        for evidence in [unnamed, named, pair] {
            assert!(!every_writing(&evidence).contains(KEY));
        }
    }

    #[test]
    fn a_value_that_is_partly_secret_keeps_its_plain_text() {
        let url = SecretText::plain("redis://cache:")
            .then_secret(Secret::named("CACHE_PASSWORD", KEY))
            .then("@cache.example:6379");
        let shown = Evidence::shown("cache.url", url);
        assert!(!shown.is_withheld());
        assert_eq!(
            shown.printed(),
            "redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example:6379"
        );
        assert_eq!(
            serde_json::to_value(&shown).unwrap(),
            json!({
                "name": "cache.url",
                "value": "redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example:6379",
            })
        );
        assert!(!every_writing(&shown).contains(KEY));
    }

    #[test]
    fn a_value_of_no_text_at_all_is_empty_and_not_withheld() {
        for nothing in [SecretText::default(), SecretText::plain("")] {
            let empty = Evidence::shown("empty", nothing);
            assert!(!empty.is_withheld());
            assert_eq!(empty.printed(), "");
            assert_eq!(
                serde_json::to_value(&empty).unwrap(),
                json!({ "name": "empty", "value": "" })
            );
        }
    }
}
