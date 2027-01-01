//! An audit entry that was not written, or a log that was not read,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{AuditError, messages};

/// An entry that does not fit is the caller's to write within the log's
/// bounds; one the host's clock or random bytes, or its store, kept from
/// the log is theirs; and a log that holds what it does not write, its
/// store's or another writer's. The detail names a field and a bound, and
/// never what an entry held.
impl Explain for AuditError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Empty { .. } | Self::TooLong { .. } | Self::Control { .. } => (
                messages::explained_unfit_what(),
                messages::explained_unwritten(),
                messages::explained_unfit_todo(),
            ),
            Self::Clock | Self::Undrawn { .. } => (
                messages::explained_unkeyed_what(),
                messages::explained_unwritten(),
                messages::explained_unkeyed_todo(),
            ),
            Self::Store { .. } => (
                messages::explained_store_what(),
                messages::explained_store_means(),
                messages::explained_store_todo(),
            ),
            Self::Taken => (
                messages::explained_taken_what(),
                messages::explained_taken_means(),
                messages::explained_taken_todo(),
            ),
            Self::Unreadable { .. } => (
                messages::explained_unreadable_what(),
                messages::explained_unreadable_means(),
                messages::explained_unreadable_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_problem::codes;
    use lunarlight_store::StoreError;

    use super::*;
    use crate::Field;

    codes! {
        index: "https://acme.example/errors",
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
        assert!(unreadable.said().is_some());
        assert_eq!(
            unreadable.detail_said().map(lunarlight_said::Said::json),
            Some(r#"{"id":"audit.unreadable","arguments":{"entry":null}}"#.to_owned())
        );
    }
}
