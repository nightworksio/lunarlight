//! What a check saw, in a form that cannot carry a credential by accident.

use std::fmt;

use serde::Serialize;

/// What every renderer prints in place of a value that was withheld.
///
/// It is the one spelling every component redacts with, so a reader that
/// looks for a redaction finds it here too.
pub const WITHHELD: &str = "[REDACTED]";

/// One thing a check saw that led to its finding: a setting and its value, a
/// version, a path, the answer a service gave.
///
/// A doctor prints configuration, and configuration is where credentials
/// live, so evidence is the part of a report most likely to leak one. Two
/// things about this type keep it from being that place:
///
/// - [`withheld`](Self::withheld) takes no value at all. A check that looks
///   at a credential says that it is set and names it, and the credential
///   never enters the report, so no renderer, `Debug` or log line of the
///   report can print it.
/// - [`shown`](Self::shown) takes the value through its `Display`, never as
///   a `String` to move in. A type that holds a credential has a `Display`
///   that prints its redaction (AGENTS.md, rule 3), so handing one here
///   records the redaction. Printing the credential itself takes a call to
///   that type's `expose`, in the check, where a reviewer sees it.
///
/// What this cannot catch is a credential that is already a plain `String`
/// by the time the check holds it, or one inside a longer value, such as a
/// URL with a password in it. A check that shows such a value splits it:
/// the host shown, the password withheld.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(
        description = "One thing a check saw that led to its finding: a setting and its value, a version, a path, the answer a service gave."
    )
)]
pub struct Evidence {
    /// What was looked at, such as a setting's key or `version`.
    name: String,
    /// What it held, as text. Null where the value is withheld because it is
    /// a credential: it is set, and a report never says what it is.
    // An `Option` that schemars is told is required loses its `null`, and
    // the schema would then refuse the reports this crate writes. The type
    // is written out, and the schema's tests validate a report with a null.
    #[cfg_attr(
        test,
        schemars(required, extend("type" = ["string", "null"]))
    )]
    value: Option<String>,
}

impl Evidence {
    /// Evidence whose value a report may print.
    ///
    /// The value is written through its `Display`, which is why a value
    /// that redacts itself stays redacted here.
    #[must_use]
    pub fn shown(name: impl Into<String>, value: &(impl fmt::Display + ?Sized)) -> Self {
        Self {
            name: name.into(),
            value: Some(value.to_string()),
        }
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

    /// What it held, or `None` where the value is withheld.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// What a renderer for people prints as the value: the value, or
    /// [`WITHHELD`] in its place.
    #[must_use]
    pub fn printed(&self) -> &str {
        self.value().unwrap_or(WITHHELD)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A value that holds a credential as the workspace's rule has one: its
    /// `Display` prints the redaction, and only `expose` gives the value.
    struct Credential(&'static str);

    impl Credential {
        fn expose(&self) -> &str {
            self.0
        }
    }

    impl fmt::Display for Credential {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(WITHHELD)
        }
    }

    #[test]
    fn shown_evidence_carries_its_value_as_text() {
        let version = Evidence::shown("version", "8.5.7");
        assert_eq!(version.name(), "version");
        assert_eq!(version.value(), Some("8.5.7"));
        assert_eq!(version.printed(), "8.5.7");
        assert_eq!(
            serde_json::to_value(&version).unwrap(),
            json!({ "name": "version", "value": "8.5.7" })
        );
        let attempts = Evidence::shown("cache.attempts", &12_u8);
        assert_eq!(attempts.value(), Some("12"));
    }

    #[test]
    fn withheld_evidence_holds_no_value_to_print() {
        let key = Evidence::withheld("CACHE_KEY");
        assert_eq!(key.name(), "CACHE_KEY");
        assert_eq!(key.value(), None);
        assert_eq!(key.printed(), "[REDACTED]");
        assert_eq!(
            serde_json::to_value(&key).unwrap(),
            json!({ "name": "CACHE_KEY", "value": null })
        );
        assert_eq!(
            format!("{key:?}"),
            "Evidence { name: \"CACHE_KEY\", value: None }"
        );
    }

    #[test]
    fn a_value_that_redacts_itself_is_recorded_redacted() {
        let credential = Credential("hunter2-hunter2");
        let shown = Evidence::shown("CACHE_KEY", &credential);
        assert_eq!(shown.value(), Some("[REDACTED]"));
        assert!(!format!("{shown:?}").contains("hunter2"));
        assert!(!serde_json::to_string(&shown).unwrap().contains("hunter2"));
        // Printing it takes the explicit call, written in the check.
        let exposed = Evidence::shown("CACHE_KEY", credential.expose());
        assert_eq!(exposed.value(), Some("hunter2-hunter2"));
    }
}
