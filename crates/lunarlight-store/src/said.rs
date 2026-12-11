//! What a database's driver said of a failure, kept whole beside the store's
//! own words.
//!
//! A [`StoreError`](crate::StoreError)'s reason is worded so that it can be
//! printed anywhere, and so it leaves out what the database said where that
//! may quote a value. A caller that words an error for its own users needs
//! more than that: the code, the statement, where in it, and what the
//! database said. Those are kept here, each on its own, and what may quote a
//! value is a [`Secret`], read only through its `expose`.

use lunarlight_secret::Secret;

/// What a database's driver said of a failure.
///
/// The message and the detail are what the database wrote, and once a
/// statement runs it writes the value it could not take into them: Postgres's
/// `Key (email)=(ada@example.com) already exists` is a detail. So both are
/// [`Secret`]s, which neither `Debug` nor `Display` prints, and a caller that
/// shows one to a person exposes it, knowing whom it shows it to. The rest is
/// about the statement and the table, and is plain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    message: Secret<String>,
    severity: Option<String>,
    sqlstate: Option<String>,
    sqlite_code: Option<i32>,
    detail: Option<Secret<String>>,
    constraint: Option<String>,
    statement: Option<String>,
    offset: Option<usize>,
}

impl Said {
    /// The driver's own message, and nothing else yet.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: Secret::new(message.into()),
            severity: None,
            sqlstate: None,
            sqlite_code: None,
            detail: None,
            constraint: None,
            statement: None,
            offset: None,
        }
    }

    /// The same, with the severity the server gave, such as Postgres's
    /// `ERROR` or `FATAL`.
    #[must_use]
    pub fn with_severity(self, severity: impl Into<String>) -> Self {
        Self {
            severity: Some(severity.into()),
            ..self
        }
    }

    /// The same, with the SQLSTATE the server gave, such as `23505`.
    #[must_use]
    pub fn with_sqlstate(self, sqlstate: impl Into<String>) -> Self {
        Self {
            sqlstate: Some(sqlstate.into()),
            ..self
        }
    }

    /// The same, with SQLite's result code, extended where SQLite gave one,
    /// such as `2067` for `SQLITE_CONSTRAINT_UNIQUE`.
    #[must_use]
    pub fn with_sqlite_code(self, code: i32) -> Self {
        Self {
            sqlite_code: Some(code),
            ..self
        }
    }

    /// The same, with the server's detail, which may quote a value.
    #[must_use]
    pub fn with_detail(self, detail: impl Into<String>) -> Self {
        Self {
            detail: Some(Secret::new(detail.into())),
            ..self
        }
    }

    /// The same, with the name of the constraint that refused the statement.
    #[must_use]
    pub fn with_constraint(self, constraint: impl Into<String>) -> Self {
        Self {
            constraint: Some(constraint.into()),
            ..self
        }
    }

    /// The same, with the text of the statement that could not be read, and
    /// the offset in bytes from its start of where reading it stopped.
    #[must_use]
    pub fn with_statement(self, statement: impl Into<String>, offset: Option<usize>) -> Self {
        Self {
            statement: Some(statement.into()),
            offset,
            ..self
        }
    }

    /// The driver's message, as it wrote it.
    #[must_use]
    pub const fn message(&self) -> &Secret<String> {
        &self.message
    }

    /// The severity, where the server gave one.
    #[must_use]
    pub fn severity(&self) -> Option<&str> {
        self.severity.as_deref()
    }

    /// The SQLSTATE, where the server gave one.
    #[must_use]
    pub fn sqlstate(&self) -> Option<&str> {
        self.sqlstate.as_deref()
    }

    /// SQLite's result code, where SQLite gave one.
    #[must_use]
    pub const fn sqlite_code(&self) -> Option<i32> {
        self.sqlite_code
    }

    /// The server's detail, where it gave one.
    #[must_use]
    pub const fn detail(&self) -> Option<&Secret<String>> {
        self.detail.as_ref()
    }

    /// The constraint that refused the statement, where the server named one.
    #[must_use]
    pub fn constraint(&self) -> Option<&str> {
        self.constraint.as_deref()
    }

    /// The statement that could not be read, where that is what failed.
    #[must_use]
    pub fn statement(&self) -> Option<&str> {
        self.statement.as_deref()
    }

    /// Where in [`statement`](Self::statement) reading it stopped, in bytes
    /// from its start, where the driver said.
    #[must_use]
    pub const fn offset(&self) -> Option<usize> {
        self.offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::a_credential;

    #[test]
    fn each_part_is_kept_as_it_was_given() {
        let said = Said::new("duplicate key value violates unique constraint")
            .with_severity("ERROR")
            .with_sqlstate("23505")
            .with_detail("Key (email)=(ada@example.com) already exists.")
            .with_constraint("people_email_key");
        assert_eq!(
            said.message().expose(),
            "duplicate key value violates unique constraint"
        );
        assert_eq!(said.severity(), Some("ERROR"));
        assert_eq!(said.sqlstate(), Some("23505"));
        assert_eq!(
            said.detail().map(|detail| detail.expose().as_str()),
            Some("Key (email)=(ada@example.com) already exists.")
        );
        assert_eq!(said.constraint(), Some("people_email_key"));
        assert_eq!(said.sqlite_code(), None);
        assert_eq!(said.statement(), None);
        assert_eq!(said.offset(), None);

        let unread = Said::new("near \"SELEC\": syntax error")
            .with_sqlite_code(1)
            .with_statement("SELEC 1", Some(0));
        assert_eq!(unread.sqlite_code(), Some(1));
        assert_eq!(unread.statement(), Some("SELEC 1"));
        assert_eq!(unread.offset(), Some(0));
        assert_eq!(unread.severity(), None);
        assert_eq!(unread.sqlstate(), None);
        assert_eq!(unread.detail(), None);
        assert_eq!(unread.constraint(), None);
    }

    #[test]
    fn what_may_quote_a_value_is_not_printed() {
        let login = a_credential();
        let said = Said::new(format!("invalid input syntax: \"{login}\""))
            .with_detail(format!("Key (token)=({login}) already exists."))
            .with_sqlstate("23505");
        let printed = format!("{said:?}");
        assert!(!printed.contains(&login), "{printed}");
        assert!(printed.contains("23505"), "{printed}");
    }
}
