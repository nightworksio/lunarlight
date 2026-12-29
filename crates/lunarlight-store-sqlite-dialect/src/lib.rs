//! Layer 3, edges, runtime adapter: what the backends over SQLite read
//! alike.
//!
//! It is written once for all of them: those that call the C library, which
//! answers with a code's number; those behind a JavaScript binding, whose
//! message ends in the code's name; and those behind a host that hands over
//! SQLite's message alone. It is a crate of its own so that the ports of
//! `lunarlight-store` hold nothing of one database, and a store that keeps
//! no SQLite builds none of it.
//!
//! A [`StoreError`] says whether the same call may work the next time. Of
//! SQLite's failures, those another process or the disk was in the way of
//! may, and the rest will not. And once a statement runs, what SQLite says
//! may quote a value, such as a path that is not a JSON path, so a backend
//! tells the code's name in its place, but for the constraints whose message
//! is about the table alone and for what quotes the statement's own text.
//!
//! A binding that is handed a text runs every statement in it, and binds the
//! values to the last. [`checked`] holds each statement to being one, and to
//! leaving the transaction to the store, before any is run.
//!
//! What a backend asks SQLite for itself is written here too: how many rows
//! a statement changed, which [`own_changes`] tells of SQLite's counts and
//! [`moved`] and [`changed`] read of them as values, and the refusal of a
//! column that holds a fraction, which [`fraction`] words alike for every
//! backend.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

use lunarlight_store::{Column, Dialect, Said, Statement, StoreError, Unreadable, Value, scan};

/// A result code of SQLite: its number, as the C library returns it, its
/// name, as SQLite's documentation and every binding write it, and the
/// words its message begins with.
///
/// The codes are those of [`MAY_WORK_LATER`] and [`OF_THE_TABLE`]: a
/// backend reads one of them, and makes none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code {
    number: i32,
    name: &'static str,
    said: &'static str,
}

impl Code {
    /// The number, primary in the low eight bits and, for an extended code,
    /// what it adds to that above them.
    #[must_use]
    pub const fn number(&self) -> i32 {
        self.number
    }

    /// The name, such as `SQLITE_BUSY` or `SQLITE_CONSTRAINT_UNIQUE`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The words SQLite's message begins with, such as `database is locked`
    /// or `UNIQUE constraint failed`, which a host that hands over the
    /// message without the code is read by. What follows them is a colon
    /// and more, or nothing.
    #[must_use]
    pub const fn said(&self) -> &'static str {
        self.said
    }
}

/// What SQLite could not do this time, because of the disk or of another
/// that was using the database: primary codes, each of which an extended
/// code of its own is too, such as `SQLITE_IOERR_READ`.
pub const MAY_WORK_LATER: [Code; 6] = [
    Code {
        number: 5,
        name: "SQLITE_BUSY",
        said: "database is locked",
    },
    Code {
        number: 6,
        name: "SQLITE_LOCKED",
        said: "database table is locked",
    },
    Code {
        number: 10,
        name: "SQLITE_IOERR",
        said: "disk I/O error",
    },
    Code {
        number: 13,
        name: "SQLITE_FULL",
        said: "database or disk is full",
    },
    Code {
        number: 14,
        name: "SQLITE_CANTOPEN",
        said: "unable to open database file",
    },
    Code {
        number: 15,
        name: "SQLITE_PROTOCOL",
        said: "locking protocol",
    },
];

/// The constraints whose message is about the table alone: which
/// constraint, and of which columns. A trigger says what it likes, and is
/// not among them. SQLite words a primary key's failure as a unique key's.
pub const OF_THE_TABLE: [Code; 5] = [
    Code {
        number: 275,
        name: "SQLITE_CONSTRAINT_CHECK",
        said: "CHECK constraint failed",
    },
    Code {
        number: 787,
        name: "SQLITE_CONSTRAINT_FOREIGNKEY",
        said: "FOREIGN KEY constraint failed",
    },
    Code {
        number: 2067,
        name: "SQLITE_CONSTRAINT_UNIQUE",
        said: "UNIQUE constraint failed",
    },
    Code {
        number: 1555,
        name: "SQLITE_CONSTRAINT_PRIMARYKEY",
        said: "UNIQUE constraint failed",
    },
    Code {
        number: 1299,
        name: "SQLITE_CONSTRAINT_NOTNULL",
        said: "NOT NULL constraint failed",
    },
];

/// Whether the failure of code `number`, primary or extended, may work the
/// next time.
#[must_use]
pub fn may_work_later(number: i32) -> bool {
    let primary = number & 0xff;
    MAY_WORK_LATER.iter().any(|code| code.number == primary)
}

/// Whether the failure of the code named `name`, primary or extended, may
/// work the next time.
#[must_use]
pub fn may_work_later_named(name: &str) -> bool {
    MAY_WORK_LATER.iter().any(|code| {
        name.strip_prefix(code.name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    })
}

/// Whether what SQLite says of the failure of extended code `number` is
/// about the table alone.
#[must_use]
pub fn of_the_table(number: i32) -> bool {
    OF_THE_TABLE.iter().any(|code| code.number == number)
}

/// Whether what SQLite says of the failure of the code named `name` is
/// about the table alone.
#[must_use]
pub fn of_the_table_named(name: &str) -> bool {
    OF_THE_TABLE.iter().any(|code| code.name == name)
}

/// The failure that may work the next time whose words begin `message`,
/// for a host that hands over SQLite's message without its code.
///
/// What SQLite says of these is its own words, so they are told whole.
#[must_use]
pub fn may_work_later_said(message: &str) -> Option<&'static Code> {
    MAY_WORK_LATER
        .iter()
        .find(|code| begins(message, code.said))
}

/// The constraint of the table whose words begin `message`, for a host that
/// hands over SQLite's message without its code.
///
/// Without the code, a trigger's message cannot be told from SQLite's own,
/// and since SQLite 3.48 a trigger may write a value into it. So only the
/// code's words are to be told, and never what follows them.
#[must_use]
pub fn of_the_table_said(message: &str) -> Option<&'static Code> {
    OF_THE_TABLE.iter().find(|code| begins(message, code.said))
}

/// Whether `message` is `words`, or `words` and a colon and more.
fn begins(message: &str, words: &str) -> bool {
    message
        .strip_prefix(words)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(": "))
}

/// What SQLite writes before and after the part of a statement it cannot read.
const OF_THE_TEXT: [(&str, &str); 6] = [
    ("near \"", "\": syntax error"),
    ("no such table: ", ""),
    ("no such column: ", ""),
    ("no such function: ", ""),
    ("table ", " already exists"),
    ("index ", " already exists"),
];

/// Whether `said` quotes the text of `statements` and nothing else, and so
/// may be told: SQLite says so of a name it cannot find, and of the word a
/// statement could not be read at. A name a value holds is not in the text
/// of any statement, so where SQLite quotes it, nothing is told.
///
/// What a binding writes after it, ` at offset ` and a number, is passed
/// over.
#[must_use]
pub fn quotes_the_text(said: &str, statements: &[Statement]) -> bool {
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

/// Whether each of `statements` is one statement, which a binding does not
/// ask, as [`scan`] reads a text of SQLite's, and one that leaves the
/// transaction it is run in to the store.
///
/// A binding runs every statement of a text it was given, and binds the
/// values to the last of them. A second one is how a value that was spliced
/// into the first does its harm. And a statement that begins or ends a
/// transaction would end the store's early, which keeps what came before
/// it however the rest goes.
///
/// # Errors
///
/// When a text holds no statement, or more than one, or one that begins or
/// ends a transaction; the reason says which statement it is, counted from
/// 1.
pub fn checked(statements: &[Statement]) -> Result<(), StoreError> {
    (1..).zip(statements).try_for_each(|(place, statement)| {
        let why = match scan::statements(&statement.sql, Dialect::Sqlite).len() {
            1 => return statement.uncontrolled(place, Dialect::Sqlite),
            0 => "the text holds no statement",
            _ => "the text holds more than one statement",
        };
        Err(StoreError::refused(why).at_statement(place))
    })
}

/// Whether a statement changed any row, be it by a trigger or a foreign
/// key: whether `total_changes()`, which answered `before` ahead of it and
/// `after` once it ran, moved across it.
///
/// # Errors
///
/// Where either is not an integer, so nothing can be told of the count:
/// the statement ran, and the backend rolls it back with the rest.
pub fn moved(before: &Value, after: &Value) -> Result<bool, StoreError> {
    match (before, after) {
        (Value::Integer(before), Value::Integer(after)) => Ok(before != after),
        _ => Err(uncounted()),
    }
}

/// How many rows a statement changed itself, of `changes`, what `changes()`
/// answered once it ran, and of whether it `moved` the total, as [`moved`]
/// tells, the C library's counts tell or a database says of it.
///
/// SQLite keeps the count of the last statement that had one, and a
/// statement that changes no row, such as `CREATE INDEX`, leaves it as it
/// was. So the count is this statement's own only where the total moved,
/// and none where it did not.
#[must_use]
pub const fn own_changes(moved: bool, changes: u64) -> u64 {
    if moved { changes } else { 0 }
}

/// [`own_changes`], of `changes` as a binding or a host answers it: a value.
///
/// # Errors
///
/// Where `changes` is not an integer, or is one below zero, moved or not,
/// as [`moved`] says.
pub fn changed(moved: bool, changes: &Value) -> Result<u64, StoreError> {
    match changes {
        // SQLite counts no fewer than none, so a count below is no count.
        Value::Integer(changes) => u64::try_from(*changes)
            .map(|changes| own_changes(moved, changes))
            .map_err(|_| uncounted()),
        _ => Err(uncounted()),
    }
}

/// What a backend answers where SQLite's counts could not be read.
fn uncounted() -> StoreError {
    StoreError::unavailable("the database did not answer how many rows were changed")
}

/// What reading the column at `index` of a row, called `name`, that holds a
/// fraction is refused with. No [`Value`] holds one: a database behind a
/// JavaScript binding cannot tell `1.0` from `1`, so a statement casts a
/// fraction to text, which every backend reads alike.
///
/// The reason names no column and no statement, which a backend tells
/// before it; the error's [`Said`] names the column and what it held, for a
/// caller that words it.
#[must_use]
pub fn fraction(index: usize, name: &str) -> StoreError {
    let why = "a column holds a fraction; cast it to text in the statement";
    let column = Column {
        index,
        name: name.to_owned(),
        held: Unreadable::Fraction,
    };
    StoreError::refused(why).with_said(Said::new(why).with_column(column))
}

#[cfg(test)]
mod tests;
