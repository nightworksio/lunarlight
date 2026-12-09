//! How the backends over SQLite tell its failures apart, written once for
//! all of them: those that call the C library, which answers with a code's
//! number, and those behind a JavaScript binding, whose message ends in the
//! code's name.
//!
//! A [`StoreError`](crate::StoreError) says whether the same call may work
//! the next time. Of SQLite's failures, those another process or the disk
//! was in the way of may, and the rest will not. And once a statement runs,
//! what SQLite says may quote a value, such as a path that is not a JSON
//! path, so a backend tells the code's name in its place, but for the
//! constraints whose message is about the table alone.

/// A result code of SQLite: its number, as the C library returns it, and
/// its name, as SQLite's documentation and every binding write it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code {
    /// The number, primary in the low eight bits and, for an extended code,
    /// what it adds to that above them.
    pub number: i32,
    /// The name, such as `SQLITE_BUSY` or `SQLITE_CONSTRAINT_UNIQUE`.
    pub name: &'static str,
}

/// What SQLite could not do this time, because of the disk or of another
/// that was using the database: primary codes, each of which an extended
/// code of its own is too, such as `SQLITE_IOERR_READ`.
pub const MAY_WORK_LATER: [Code; 6] = [
    Code {
        number: 5,
        name: "SQLITE_BUSY",
    },
    Code {
        number: 6,
        name: "SQLITE_LOCKED",
    },
    Code {
        number: 10,
        name: "SQLITE_IOERR",
    },
    Code {
        number: 13,
        name: "SQLITE_FULL",
    },
    Code {
        number: 14,
        name: "SQLITE_CANTOPEN",
    },
    Code {
        number: 15,
        name: "SQLITE_PROTOCOL",
    },
];

/// The constraints whose message is about the table alone: which
/// constraint, and of which columns. A trigger says what it likes, and is
/// not among them.
pub const OF_THE_TABLE: [Code; 5] = [
    Code {
        number: 275,
        name: "SQLITE_CONSTRAINT_CHECK",
    },
    Code {
        number: 787,
        name: "SQLITE_CONSTRAINT_FOREIGNKEY",
    },
    Code {
        number: 2067,
        name: "SQLITE_CONSTRAINT_UNIQUE",
    },
    Code {
        number: 1555,
        name: "SQLITE_CONSTRAINT_PRIMARYKEY",
    },
    Code {
        number: 1299,
        name: "SQLITE_CONSTRAINT_NOTNULL",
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

#[cfg(test)]
mod tests;
