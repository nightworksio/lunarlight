//! An audit entry that was not written, or a log that was not read,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::AuditError;

/// An entry that does not fit is the caller's to write within the log's
/// bounds; one the host's clock or random bytes, or its store, kept from
/// the log is theirs; and a log that holds what it does not write, its
/// store's or another writer's. The detail names a field and a bound, and
/// never what an entry held.
impl Explain for AuditError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Empty { .. } | Self::TooLong { .. } | Self::Control { .. } => (
                "An audit entry does not fit the log.",
                "Nothing was written to the log.",
                "Write the entry within the log's bounds, as the detail says.",
            ),
            Self::Clock | Self::Undrawn { .. } => (
                "An audit entry could not be given its key.",
                "Nothing was written to the log.",
                "Mend the host's clock or its source of random bytes, as the detail says.",
            ),
            Self::Store { .. } => (
                "The audit log's store failed.",
                "An entry being written may be kept or not; reading the log tells.",
                "Mend the store, as the detail says, and try again.",
            ),
            Self::Taken => (
                "An audit entry's key holds an entry already.",
                "The entry kept there is kept as it is, and this one was not written.",
                "Write the entry again, under a key of its own.",
            ),
            Self::Unreadable { .. } => (
                "The audit log holds what it does not write.",
                "The log was not read.",
                "Find what wrote under the log's prefix, as the detail says, and move it.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_problem::codes;
    use lunarlight_store::StoreError;

    use super::*;
    use crate::Field;

    codes! {
        /// The code every error here is explained under.
        REFUSED = "ACME-1" { status: 400, title: "Refused", docs: "See the detail." }
    }

    #[test]
    fn an_audit_error_says_whose_it_is_and_names_no_field_s_value() {
        let what = |error: AuditError| error.explain(REFUSED).what().to_owned();
        assert_eq!(
            what(AuditError::TooLong {
                field: Field::Actor,
                most: 256
            }),
            "An audit entry does not fit the log."
        );
        assert_eq!(
            what(AuditError::Clock),
            "An audit entry could not be given its key."
        );
        assert_eq!(
            what(AuditError::Store {
                fault: StoreError::unavailable("down")
            }),
            "The audit log's store failed."
        );
        assert_eq!(
            what(AuditError::Taken),
            "An audit entry's key holds an entry already."
        );
        let unreadable = AuditError::Unreadable {
            entry: "x".to_owned(),
        }
        .explain(REFUSED);
        assert_eq!(
            unreadable.what(),
            "The audit log holds what it does not write."
        );
        assert_eq!(
            unreadable.detail(),
            Some("the audit log holds no entry it can read at `x`")
        );
    }
}
