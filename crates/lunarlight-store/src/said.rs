//! What a database's driver said of a failure, kept whole beside the store's
//! own words.
//!
//! A [`StoreError`](crate::StoreError)'s reason is worded so that it can be
//! printed anywhere, and so it leaves out what the database said where that
//! may quote a value. A caller that words an error for its own users needs
//! more than that: the code, the statement, where in it, and what the
//! database said. Those are kept here, each on its own, and what may quote a
//! value is a [`Secret`], read only through its `expose`. A column the store
//! would not read for what it held is kept here too, though no driver calls
//! that a failure.

use lunarlight_secret::Secret;

/// What a database's driver said of a failure.
///
/// The message, the detail and the hint are what the database wrote, and
/// once a statement runs it writes the value it could not take into them:
/// Postgres's `Key (email)=(ada@example.com) already exists` is a detail, and
/// a hint may quote what the statement held as well. So all three are
/// [`Secret`]s, which neither `Debug` nor `Display` prints, and a caller that
/// shows one to a person exposes it, knowing whom it shows it to. The rest is
/// about the statement and the table, and is plain.
///
/// Where the driver answered and the store would not read a column of the
/// answer, the message is the store's own and the [`Column`] says which one,
/// and what it held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    message: Secret<String>,
    severity: Option<String>,
    sqlstate: Option<String>,
    sqlite_code: Option<i32>,
    detail: Option<Secret<String>>,
    hint: Option<Secret<String>>,
    constraint: Option<String>,
    statement: Option<String>,
    offset: Option<usize>,
    column: Option<Column>,
}

/// A column of an answer that the store would not read, for what it held.
///
/// Its name is the statement's, as the database gives it back, and holds no
/// value. What it held is told by its kind alone: the value is the
/// application's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Column {
    /// Its place among the columns of the answer, the first being 0.
    pub index: usize,
    /// Its name, as the statement gives it: the expression's own where it
    /// names none.
    pub name: String,
    /// What it held.
    pub held: Unreadable,
}

/// What a column held that no [`Value`](crate::Value) holds.
///
/// A statement that answers one of these casts it to text, which every
/// store reads.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unreadable {
    /// A fraction, which a [`Value`](crate::Value) does not hold.
    Fraction,
    /// Text that is not UTF-8.
    TextNotUtf8,
    /// A value of a type the store reads none of, named as the database
    /// names it, such as Postgres's `numeric` or `bool`. A database that
    /// types its columns is read by their types, so what one held is told
    /// by its type and not by the value.
    Type(String),
    /// A number past [`EXACT_INTEGER`](crate::EXACT_INTEGER), which a
    /// JavaScript binding hands over rounded: the integer the database
    /// holds may be another.
    Rounded,
}

impl Unreadable {
    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as. A type's own name is not in it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Fraction => "fraction",
            Self::TextNotUtf8 => "text_not_utf8",
            Self::Type(_) => "type",
            Self::Rounded => "rounded",
        }
    }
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
            hint: None,
            constraint: None,
            statement: None,
            offset: None,
            column: None,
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

    /// The same, with the server's hint, which may quote a value as the
    /// detail may.
    #[must_use]
    pub fn with_hint(self, hint: impl Into<String>) -> Self {
        Self {
            hint: Some(Secret::new(hint.into())),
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

    /// The same, with the column the store would not read, and what it held.
    #[must_use]
    pub fn with_column(self, column: Column) -> Self {
        Self {
            column: Some(column),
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

    /// The server's hint, where it gave one, as Postgres does: its advice
    /// on what to do about the failure.
    #[must_use]
    pub const fn hint(&self) -> Option<&Secret<String>> {
        self.hint.as_ref()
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

    /// The column the store would not read, where that is what failed.
    #[must_use]
    pub const fn column(&self) -> Option<&Column> {
        self.column.as_ref()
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
            .with_hint("Use another address.")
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
        assert_eq!(
            said.hint().map(|hint| hint.expose().as_str()),
            Some("Use another address.")
        );
        assert_eq!(said.constraint(), Some("people_email_key"));
        assert_eq!(said.sqlite_code(), None);
        assert_eq!(said.statement(), None);
        assert_eq!(said.offset(), None);

        let unread = Said::new("near \"PICK\": syntax error")
            .with_sqlite_code(1)
            .with_statement("PICK 1", Some(0));
        assert_eq!(unread.sqlite_code(), Some(1));
        assert_eq!(unread.statement(), Some("PICK 1"));
        assert_eq!(unread.offset(), Some(0));
        assert_eq!(unread.severity(), None);
        assert_eq!(unread.sqlstate(), None);
        assert_eq!(unread.detail(), None);
        assert_eq!(unread.hint(), None);
        assert_eq!(unread.constraint(), None);
        assert_eq!(unread.column(), None);
    }

    #[test]
    fn a_column_is_told_by_its_place_its_name_and_what_it_held() {
        let price = Column {
            index: 1,
            name: "price".to_owned(),
            held: Unreadable::Fraction,
        };
        let said = Said::new("a column holds a fraction").with_column(price.clone());
        assert_eq!(said.column(), Some(&price));
        assert_eq!(said.statement(), None);
        let printed = format!("{said:?}");
        assert!(printed.contains("price"), "{printed}");
        assert!(printed.contains("Fraction"), "{printed}");
        for (held, name) in [
            (Unreadable::Fraction, "fraction"),
            (Unreadable::TextNotUtf8, "text_not_utf8"),
            (Unreadable::Type("numeric".to_owned()), "type"),
            (Unreadable::Rounded, "rounded"),
        ] {
            assert_eq!(held.name(), name);
        }
        let typed = Said::new("a column is of the type bool").with_column(Column {
            index: 0,
            name: "done".to_owned(),
            held: Unreadable::Type("bool".to_owned()),
        });
        let printed = format!("{typed:?}");
        assert!(printed.contains("bool"), "{printed}");
    }

    #[test]
    fn what_may_quote_a_value_is_not_printed() {
        let login = a_credential();
        let said = Said::new(format!("invalid input syntax: \"{login}\""))
            .with_detail(format!("Key (token)=({login}) already exists."))
            .with_hint(format!("Pick a token other than {login}."))
            .with_sqlstate("23505");
        let printed = format!("{said:?}");
        assert!(!printed.contains(&login), "{printed}");
        assert!(printed.contains("23505"), "{printed}");
    }
}
