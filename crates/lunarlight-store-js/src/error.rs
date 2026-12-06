//! What a SQLite behind a binding says went wrong, without a value it says it
//! about.

use lunarlight_store::{Statement, StoreError};

/// What SQLite could not do this time, because of the disk or of another that was
/// using it.
const MAY_WORK_LATER: [&str; 6] = [
    "SQLITE_BUSY",
    "SQLITE_LOCKED",
    "SQLITE_IOERR",
    "SQLITE_FULL",
    "SQLITE_CANTOPEN",
    "SQLITE_PROTOCOL",
];

/// The constraints whose message is about the table alone. A trigger says what it
/// likes, and is not among them.
const OF_THE_TABLE: [&str; 5] = [
    "SQLITE_CONSTRAINT_CHECK",
    "SQLITE_CONSTRAINT_FOREIGNKEY",
    "SQLITE_CONSTRAINT_UNIQUE",
    "SQLITE_CONSTRAINT_PRIMARYKEY",
    "SQLITE_CONSTRAINT_NOTNULL",
];

/// What SQLite writes before and after the part of a statement it cannot read.
const OF_THE_TEXT: [(&str, &str); 6] = [
    ("near \"", "\": syntax error"),
    ("no such table: ", ""),
    ("no such column: ", ""),
    ("no such function: ", ""),
    ("table ", " already exists"),
    ("index ", " already exists"),
];

/// What the binding itself refuses, before SQLite is asked.
const OF_THE_BINDING: [&str; 2] = [
    "Wrong number of parameter bindings",
    "To execute a transaction",
];

/// The error of a database that said `message` when it was given `statements`.
///
/// A message ends in the name of SQLite's error, and that is told. The rest is
/// told where it is about the table, or quotes the text of the statements: any
/// other may quote a value, such as a path that is not a JSON path.
#[must_use]
pub fn failed(message: &str, statements: &[Statement]) -> StoreError {
    let message = message.strip_prefix("D1_ERROR: ").unwrap_or(message);
    // SQLite's error is named last, and by its more exact name after that where it
    // has one: `...: SQLITE_CONSTRAINT (extended: SQLITE_CONSTRAINT_UNIQUE)`.
    let extended = message.strip_suffix(')');
    let extended = extended.and_then(|message| message.rsplit_once(" (extended: "));
    let (named, extended) = extended.map_or((message, None), |(named, code)| (named, Some(code)));
    let Some((said, code)) = named.rsplit_once(": SQLITE_") else {
        let refused = OF_THE_BINDING.iter().any(|said| message.starts_with(said));
        return if refused {
            StoreError::refused(message)
        } else {
            StoreError::unavailable(message)
        };
    };
    let code = extended.map_or_else(|| format!("SQLITE_{code}"), str::to_owned);
    let told = OF_THE_TABLE.contains(&code.as_str()) || of_the_text(said, statements);
    let reason = if told { said } else { &code };
    if MAY_WORK_LATER.iter().any(|later| code.starts_with(later)) {
        StoreError::unavailable(reason)
    } else {
        StoreError::refused(reason)
    }
}

/// Whether `said` quotes the text of `statements` and nothing else.
fn of_the_text(said: &str, statements: &[Statement]) -> bool {
    let said = said
        .rsplit_once(" at offset ")
        .map_or(said, |(said, _)| said);
    OF_THE_TEXT.iter().any(|(before, after)| {
        let quoted = said.strip_prefix(before);
        quoted
            .and_then(|quoted| quoted.strip_suffix(after))
            .is_some_and(|quoted| statements.iter().any(|one| one.sql.contains(quoted)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_store::FailedKind;

    fn told(message: &str) -> (FailedKind, String) {
        let statements = [
            Statement::change("DELETE FROM notes", vec![]),
            Statement::query("SELECT shout(id) FROM old", vec!["a value".into()]),
        ];
        let error = failed(message, &statements);
        (error.failed(), error.reason().to_owned())
    }

    #[test]
    fn what_is_about_the_table_is_told() {
        for (name, said) in [
            ("CHECK", "CHECK constraint failed: n > 0"),
            ("FOREIGNKEY", "FOREIGN KEY constraint failed"),
            ("UNIQUE", "UNIQUE constraint failed: notes.n"),
            ("PRIMARYKEY", "UNIQUE constraint failed: notes.id"),
            ("NOTNULL", "NOT NULL constraint failed: notes.id"),
        ] {
            let message =
                format!("D1_ERROR: {said}: SQLITE_CONSTRAINT (extended: SQLITE_CONSTRAINT_{name})");
            assert_eq!(told(&message), (FailedKind::Refused, said.to_owned()));
        }
        let trigger = "a value: SQLITE_CONSTRAINT (extended: SQLITE_CONSTRAINT_TRIGGER)";
        let name = "SQLITE_CONSTRAINT_TRIGGER".to_owned();
        assert_eq!(told(trigger), (FailedKind::Refused, name));
    }

    #[test]
    fn what_quotes_the_text_of_a_statement_is_told() {
        for said in [
            "near \"FROM\": syntax error at offset 7",
            "no such table: notes",
            "no such column: id at offset 13",
            "no such function: shout",
            "table old already exists at offset 13",
            "index old already exists",
        ] {
            let message = format!("{said}: SQLITE_ERROR");
            assert_eq!(told(&message), (FailedKind::Refused, said.to_owned()));
        }
    }

    #[test]
    fn what_may_quote_a_value_is_told_by_its_name() {
        for said in [
            "bad JSON path: 'a value'",
            "no such column: value",
            "fts5: syntax error near \"value\"",
        ] {
            let message = format!("D1_ERROR: {said}: SQLITE_ERROR");
            let name = "SQLITE_ERROR".to_owned();
            assert_eq!(told(&message), (FailedKind::Refused, name));
        }
    }

    #[test]
    fn what_may_work_later_is_told_from_what_will_not() {
        for name in MAY_WORK_LATER {
            let message = format!("it did not work: {name}");
            assert_eq!(told(&message), (FailedKind::Unavailable, name.to_owned()));
        }
        let extended = told("disk I/O error: SQLITE_IOERR (extended: SQLITE_IOERR_READ)");
        assert_eq!(
            extended,
            (FailedKind::Unavailable, "SQLITE_IOERR_READ".to_owned())
        );
        for said in [
            "Wrong number of parameter bindings for SQL query.",
            "To execute a transaction, please use another.",
        ] {
            let refused = (FailedKind::Refused, said.to_owned());
            assert_eq!(told(&format!("D1_ERROR: {said}")), refused);
        }
        let lost = (
            FailedKind::Unavailable,
            "Network connection lost.".to_owned(),
        );
        assert_eq!(told("D1_ERROR: Network connection lost."), lost);
    }
}
