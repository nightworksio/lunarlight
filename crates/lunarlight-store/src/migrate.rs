//! Bringing a database to the layout a program knows.

use std::fmt;

use crate::error::StoreError;
use crate::sql::{Sql, Statement, Value};

/// Makes the table the migrations that ran are written down in. Its name is
/// fixed and the history a row belongs to is a value, so no name a caller gives
/// is ever part of a statement.
const MADE: &str = "CREATE TABLE IF NOT EXISTS lunarlight_migrations (history TEXT NOT NULL, number BIGINT NOT NULL, name TEXT NOT NULL, PRIMARY KEY (history, number))";

/// One step from a layout of the database to the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    /// What it does, in a few words. It is what tells this migration from
    /// another that was given its place.
    pub name: String,
    /// The statements it runs, in the one transaction that also writes down
    /// that it ran. A statement a database runs only outside a transaction,
    /// such as `VACUUM`, has no place here.
    pub statements: Vec<Statement>,
}

impl Migration {
    /// The migration `name`, which runs each of `statements`.
    #[must_use]
    pub fn new<S: Into<String>>(
        name: impl Into<String>,
        statements: impl IntoIterator<Item = S>,
    ) -> Self {
        Self {
            name: name.into(),
            statements: statements
                .into_iter()
                .map(|sql| Statement::change(sql, vec![]))
                .collect(),
        }
    }
}

/// Why a database was not brought to the layout a program knows.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MigrateError {
    /// Which migrations ran could not be read.
    Unread(StoreError),
    /// The table they are written down in holds something else.
    Foreign,
    /// Another migration ran in the place of this one. Two branches each added
    /// one, or a list was reordered.
    Replaced {
        /// The place, counted from 1.
        number: i64,
        /// The migration the program has there.
        name: String,
        /// The migration that ran there.
        ran: String,
    },
    /// More migrations ran than the program knows, so a newer one was here.
    Newer {
        /// How many ran.
        ran: usize,
        /// How many the program knows.
        known: usize,
    },
    /// A migration failed. Those before it were kept, and of this one nothing
    /// was where the database refused it.
    Failed {
        /// Its place, counted from 1.
        number: i64,
        /// Its name.
        name: String,
        /// Why it failed.
        error: StoreError,
    },
}

impl MigrateError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unread(_) => "unread",
            Self::Foreign => "foreign",
            Self::Replaced { .. } => "replaced",
            Self::Newer { .. } => "newer",
            Self::Failed { .. } => "failed",
        }
    }
}

impl fmt::Display for MigrateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(error) => {
                write!(f, "which migrations ran could not be read: {error}")
            }
            Self::Foreign => f.write_str(
                "the table lunarlight_migrations does not hold a list of migrations that ran",
            ),
            Self::Replaced { number, name, ran } => write!(
                f,
                "migration {number} is \"{name}\" here, and \"{ran}\" ran in its place"
            ),
            Self::Newer { ran: 1, known } => write!(
                f,
                "1 migration ran and this program knows {known}; run the newer program"
            ),
            Self::Newer { ran, known } => write!(
                f,
                "{ran} migrations ran and this program knows {known}; run the newer program"
            ),
            Self::Failed {
                number,
                name,
                error,
            } => write!(f, "migration {number}, \"{name}\", failed: {error}"),
        }
    }
}

impl std::error::Error for MigrateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unread(error) | Self::Failed { error, .. } => Some(error),
            Self::Foreign | Self::Replaced { .. } | Self::Newer { .. } => None,
        }
    }
}

/// Runs each of `migrations` that has not run on `sql`, in order, and answers
/// how many this call ran.
///
/// `history` names the list, so that two components with tables in one database
/// each keep their own. A migration is known by its place in the list: add new
/// ones at the end, and leave the ones that ran where they are. What ran is never
/// run again, so a change to it changes nothing.
///
/// Any number of programs may call this at once. Each migration runs in one
/// transaction that begins by writing down that it ran, and only one transaction
/// can write down the same. The others find that it did, and go on.
///
/// # Errors
///
/// When a migration fails, or the database is not one these migrations lead to,
/// as [`MigrateError`] says.
pub async fn migrate<S: Sql + ?Sized>(
    sql: &S,
    history: &str,
    migrations: &[Migration],
) -> Result<usize, MigrateError> {
    let mut ran = ran(sql, history).await?;
    let mut here = 0;
    loop {
        held_to(migrations, &ran)?;
        let Some((number, next)) = (1..).zip(migrations).nth(ran.len()) else {
            return Ok(here);
        };
        match sql.transaction(written(sql, history, number, next)).await {
            Ok(_) => {
                // No more run here than there are migrations in the list.
                here = here.saturating_add(1);
                ran.push(next.name.clone());
            }
            Err(error) => {
                // Another program may have run it first, and a connection may
                // have broken after the database kept it. What is written down
                // tells both from a migration that failed.
                let now = read(sql, history).await.unwrap_or_default();
                if now.len() <= ran.len() {
                    return Err(MigrateError::Failed {
                        number,
                        name: next.name.clone(),
                        error,
                    });
                }
                ran = now;
            }
        }
    }
}

/// Whether the migrations that `ran` are the first of `migrations`.
fn held_to(migrations: &[Migration], ran: &[String]) -> Result<(), MigrateError> {
    for (number, (migration, ran)) in (1..).zip(migrations.iter().zip(ran)) {
        if migration.name != *ran {
            return Err(MigrateError::Replaced {
                number,
                name: migration.name.clone(),
                ran: ran.clone(),
            });
        }
    }
    if ran.len() > migrations.len() {
        return Err(MigrateError::Newer {
            ran: ran.len(),
            known: migrations.len(),
        });
    }
    Ok(())
}

/// The transaction that runs `migration`. Writing down that it ran comes first:
/// a second program waits there, and has changed no table when it is refused.
fn written<S: Sql + ?Sized>(
    sql: &S,
    history: &str,
    number: i64,
    migration: &Migration,
) -> Vec<Statement> {
    let dialect = sql.dialect();
    let insert = format!(
        "INSERT INTO lunarlight_migrations (history, number, name) VALUES ({}, {}, {})",
        dialect.at(1),
        dialect.at(2),
        dialect.at(3)
    );
    let params = vec![
        history.into(),
        number.into(),
        migration.name.as_str().into(),
    ];
    std::iter::once(Statement::change(insert, params))
        .chain(migration.statements.iter().cloned())
        .collect()
}

/// The names of the migrations that ran, in order, with the table they are
/// written down in made where there is none.
///
/// The table is looked for before it is made, so that a program whose login may
/// not make tables still starts. Making it may fail and leave it there all the
/// same: where two programs make it at once, Postgres refuses one of them.
async fn ran<S: Sql + ?Sized>(sql: &S, history: &str) -> Result<Vec<String>, MigrateError> {
    match read(sql, history).await {
        Err(MigrateError::Unread(_)) => {}
        read => return read,
    }
    let made = sql.transaction(vec![Statement::change(MADE, vec![])]).await;
    match (read(sql, history).await, made) {
        (Err(MigrateError::Unread(_)), Err(error)) => Err(MigrateError::Unread(error)),
        (read, _) => read,
    }
}

/// The names of the migrations that ran, in order.
async fn read<S: Sql + ?Sized>(sql: &S, history: &str) -> Result<Vec<String>, MigrateError> {
    let query = format!(
        "SELECT number, name FROM lunarlight_migrations WHERE history = {} ORDER BY number",
        sql.dialect().at(1)
    );
    let answers = sql
        .transaction(vec![Statement::query(query, vec![history.into()])])
        .await
        .map_err(MigrateError::Unread)?;
    (1..)
        .zip(answers.into_iter().flat_map(|answer| answer.rows))
        .map(|(number, row)| match <[Value; 2]>::try_from(row) {
            Ok([Value::Integer(found), Value::Text(name)]) if found == number => Ok(name),
            _ => Err(MigrateError::Foreign),
        })
        .collect()
}

#[cfg(test)]
mod tests;
