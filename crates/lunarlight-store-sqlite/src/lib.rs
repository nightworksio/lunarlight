//! Layer 3, edges, runtime adapter: the SQL port over SQLite, for native hosts.
//!
//! [`SqliteSql`] is a [`Sql`] over one file, or over memory. SQLite itself is built
//! in, so nothing has to be installed and every machine has the same one. It
//! waits by blocking a thread, so each transaction runs on one of tokio's
//! blocking threads: this is where a runtime is allowed.
//!
//! A database file is its owner's alone. One that is made is made so, and on
//! Unix one that is there, with the log and journal beside it, has group and
//! others taken off as it is opened, as an SSH client holds a key to the same.
//! One whose mode cannot be changed, such as another user's that others could
//! read, is not opened.
//!
//! # Filling the port
//!
//! A function that keeps something takes the port, and the application hands
//! it a `SqliteSql`:
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_store::{Sql, Statement, StoreError, Value};
//! use lunarlight_store_sqlite::SqliteSql;
//!
//! /// Counts one more visit to `page`, and answers how many it has had.
//! async fn visit(sql: &impl Sql, page: &str) -> Result<Option<i64>, StoreError> {
//!     let at = sql.dialect().at(1);
//!     let count = format!(
//!         "INSERT INTO visits (page, seen) VALUES ({at}, 1) \
//!          ON CONFLICT (page) DO UPDATE SET seen = visits.seen + 1"
//!     );
//!     let read = format!("SELECT seen FROM visits WHERE page = {at}");
//!     let answers = sql
//!         .transaction(vec![
//!             Statement::change(count, vec![page.into()]),
//!             Statement::query(read, vec![page.into()]),
//!         ])
//!         .await?;
//!     let row = answers.last().and_then(|read| read.rows.first());
//!     Ok(match row.map(Vec::as_slice) {
//!         Some([Value::Integer(seen)]) => Some(*seen),
//!         _ => None,
//!     })
//! }
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let folder = lunarlight_testkit::Scratch::new("visits")?;
//!
//! // A file of the application's own, which waits up to five seconds for
//! // another process that holds it.
//! let sql = SqliteSql::open(&folder.join("visits.db"), Duration::from_secs(5))?;
//! let table = "CREATE TABLE IF NOT EXISTS visits (page TEXT PRIMARY KEY, seen INTEGER NOT NULL)";
//! sql.transaction(vec![Statement::change(table, vec![])]).await?;
//! visit(&sql, "/").await?;
//! assert_eq!(visit(&sql, "/").await?, Some(2));
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;

use std::fmt;
use std::fs::OpenOptions;
use std::future::Future;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_store::{
    Answer, Answers, Column, Current, Dialect, Said, Sql, Statement, StoreError, Unreadable, Value,
};
use lunarlight_store_sqlite_dialect as sqlite;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, Row, Transaction, TransactionBehavior, params_from_iter};

use crate::error::{unopened, unread, unrun};

/// A SQLite database in one file, or in memory.
///
/// Each transaction takes the file's write lock as it begins. So two processes on
/// one file run theirs one after the other, and neither finds halfway that the
/// other changed what it read. One that is dropped before it answers is finished
/// all the same.
///
/// A database in memory is gone when it is dropped.
pub struct SqliteSql {
    connection: Arc<Mutex<Connection>>,
}

impl SqliteSql {
    /// The database in the file at `path`, which is made where there is none and
    /// is then its owner's alone. A transaction waits up to `busy` for another
    /// process to let go of the file.
    ///
    /// On Unix a file that is there, and the log and journal SQLite keeps
    /// beside it, are made their owner's alone too: one copied in, or made by
    /// another tool for everyone to read, has its group's and others' bits
    /// taken off, as an SSH client holds a key to the same. On Windows a file
    /// keeps what its folder gives it.
    ///
    /// This reads the disk, so open a database before the work begins that a
    /// blocked thread would hold up.
    ///
    /// # Errors
    ///
    /// When the file cannot be made, or made its owner's alone, as for one of
    /// another user's, or is not a SQLite database.
    pub fn open(path: &Path, busy: Duration) -> Result<Self, StoreError> {
        made(path).map_err(|error| {
            let path = path.display();
            StoreError::unavailable(format_args!(
                "{path} cannot be made its owner's alone: {error}"
            ))
        })?;
        Self::kept(Connection::open(path), busy)
    }

    /// A database in memory.
    ///
    /// # Errors
    ///
    /// When there is no memory for one.
    pub fn in_memory() -> Result<Self, StoreError> {
        Self::kept(Connection::open_in_memory(), Duration::ZERO)
    }

    fn kept(opened: rusqlite::Result<Connection>, busy: Duration) -> Result<Self, StoreError> {
        let set_up = |connection: &Connection| {
            connection.busy_timeout(busy)?;
            // Writers append to a log, so a reader in another process is not in
            // their way. A database in memory has no log, and says so.
            connection.pragma_update(None, "journal_mode", "WAL")?;
            connection.pragma_update(None, "foreign_keys", true)
        };
        let connection = opened.and_then(|connection| set_up(&connection).map(|()| connection));
        Ok(Self {
            connection: Arc::new(Mutex::new(connection.map_err(unopened)?)),
        })
    }
}

/// The path is left out, as a connection's address is everywhere.
impl fmt::Debug for SqliteSql {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqliteSql").finish_non_exhaustive()
    }
}

/// Makes the file at `path`, readable and writable by its owner alone, where
/// there is none, and takes group and others off one that is there. SQLite
/// would make it for everyone the process's mask lets in, and it gives the
/// files it keeps beside the database the same mode.
fn made(path: &Path) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => kept(path),
        opened => opened.map(drop),
    }
}

/// Takes group and others off the database at `path` and off each file SQLite
/// keeps beside it that is there. Those it makes later take the database's
/// mode, so a log left over from a copy is the one that would stay open.
#[cfg(unix)]
fn kept(path: &Path) -> io::Result<()> {
    owners(path)?;
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut beside = path.as_os_str().to_owned();
        beside.push(suffix);
        match owners(Path::new(&beside)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            tightened => tightened?,
        }
    }
    Ok(())
}

/// A file of a system with no modes keeps what its folder gives it.
#[cfg(not(unix))]
fn kept(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// Takes group's and others' bits off the file at `path`, leaving its owner's.
/// One that is its owner's alone is left untouched, so a database on a disk
/// that is read only, or one of another user's that is kept to them, opens.
#[cfg(unix)]
fn owners(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = std::fs::metadata(path)?.permissions().mode();
    let owner = mode & 0o700;
    if mode & 0o777 == owner {
        return Ok(());
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(owner))
}

/// Each transaction takes the file's write lock as it begins, so it sees all
/// that was committed before, by any process.
impl Current for SqliteSql {}

impl Sql for SqliteSql {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let connection = Arc::clone(&self.connection);
        // SQLite refuses a text of two statements itself, but a statement
        // that ends the transaction it runs in is one SQLite takes.
        let checked = sqlite::checked(&statements);
        async move {
            checked?;
            let transacted = tokio::task::spawn_blocking(move || {
                // A transaction is rolled back when it is dropped, so one that
                // panicked has left the connection as it was.
                let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                transacted(&mut connection, &statements)
            });
            transacted.await.map_err(StoreError::unavailable)?
        }
    }
}

fn transacted(
    connection: &mut Connection,
    statements: &[Statement],
) -> Result<Vec<Answer>, StoreError> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unopened)?;
    let answers = (1..)
        .zip(statements)
        .map(|(place, statement)| answered(&transaction, statement, place))
        .collect::<Result<_, _>>()?;
    transaction.commit().map_err(unopened)?;
    Ok(answers)
}

/// What `statement`, the one at `place`, answers.
fn answered(
    transaction: &Transaction<'_>,
    statement: &Statement,
    place: usize,
) -> Result<Answer, StoreError> {
    let failed = |error: rusqlite::Error| unrun(place, error);
    let before = transaction.total_changes();
    let mut prepared = transaction
        .prepare(&statement.sql)
        .map_err(|error| unread(place, error))?;
    let columns = prepared.column_count();
    // Read before the statement runs, as SQLite knows them once it is
    // prepared: so a statement that returns no row names its columns too.
    let names: Vec<String> = if statement.answers == Answers::Rows {
        let names = prepared.column_names();
        names.map(str::to_owned).collect()
    } else {
        Vec::new()
    };
    let mut found = prepared
        .query(params_from_iter(statement.params.iter().map(bound)))
        .map_err(failed)?;
    let mut rows = Vec::new();
    while let Some(row) = found.next().map_err(failed)? {
        if statement.answers == Answers::Rows {
            let values = (0..columns).map(|column| read(row, column, place));
            rows.push(values.collect::<Result<_, _>>()?);
        }
    }
    Ok(match statement.answers {
        Answers::Rows => Answer::named(names, rows),
        Answers::Changes => {
            let moved = transaction.total_changes() != before;
            Answer::changed(sqlite::own_changes(moved, transaction.changes()))
        }
    })
}

fn bound(value: &Value) -> ValueRef<'_> {
    match value {
        Value::Null => ValueRef::Null,
        Value::Integer(integer) => ValueRef::Integer(*integer),
        Value::Text(text) => ValueRef::Text(text.as_bytes()),
        Value::Bytes(bytes) => ValueRef::Blob(bytes),
    }
}

/// The value of the column at `index` of `row`, which the statement at `place`
/// answered.
///
/// One that no [`Value`] holds is refused. The reason names no column; the
/// error's [`Said`] names it and what it held, for a caller that words it.
fn read(row: &Row<'_>, index: usize, place: usize) -> Result<Value, StoreError> {
    let name = || row.as_ref().column_name(index).unwrap_or_default();
    match row.get_ref(index).map_err(|error| unrun(place, error))? {
        ValueRef::Null => Ok(Value::Null),
        ValueRef::Integer(integer) => Ok(Value::Integer(integer)),
        ValueRef::Blob(bytes) => Ok(Value::Bytes(bytes.to_vec())),
        ValueRef::Text(text) => std::str::from_utf8(text).map_or_else(
            |_| {
                let why = "a column holds text that is not UTF-8";
                let column = Column {
                    index,
                    name: name().to_owned(),
                    held: Unreadable::TextNotUtf8,
                };
                let refused =
                    StoreError::refused(why).with_said(Said::new(why).with_column(column));
                Err(refused.at_statement(place))
            },
            |text| Ok(Value::Text(text.to_owned())),
        ),
        ValueRef::Real(_) => Err(sqlite::fraction(index, name()).at_statement(place)),
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::fs::Permissions;
    use std::io::ErrorKind;
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    use std::path::Path;
    use std::time::Duration;

    use lunarlight_testkit::Scratch;

    use super::{kept, owners};

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().mode() & 0o777
    }

    /// Each file SQLite keeps beside a database is made its owner's alone,
    /// whichever of them is there, and nothing else in the folder is.
    #[test]
    fn each_file_beside_a_database_is_made_its_owner_s_alone() {
        let scratch = Scratch::new("lunarlight-store-sqlite-beside").unwrap();
        let path = scratch.join("store.sqlite");
        let names = ["", "-wal", "-shm", "-journal", "-other"];
        for name in names {
            let file = scratch.join(format!("store.sqlite{name}"));
            std::fs::write(&file, "").unwrap();
            std::fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
        }
        kept(&path).unwrap();
        for name in names {
            let file = scratch.join(format!("store.sqlite{name}"));
            let wanted = if name == "-other" { 0o644 } else { 0o600 };
            assert_eq!(mode(&file), wanted, "{name}");
        }
        for name in ["-wal", "-shm"] {
            std::fs::remove_file(scratch.join(format!("store.sqlite{name}"))).unwrap();
        }
        std::fs::set_permissions(&path, Permissions::from_mode(0o640)).unwrap();
        kept(&path).unwrap();
        assert_eq!(mode(&path), 0o600);
    }

    /// One that is its owner's alone is not written to, so a database on a
    /// disk that is read only opens: the time its mode last changed stays.
    #[test]
    fn a_file_that_is_its_owner_s_alone_is_left_untouched() {
        let changed = |path: &Path| {
            let metadata = std::fs::metadata(path).unwrap();
            (metadata.ctime(), metadata.ctime_nsec(), metadata.mode())
        };
        let scratch = Scratch::new("lunarlight-store-sqlite-untouched").unwrap();
        let path = scratch.join("store.sqlite");
        std::fs::write(&path, "").unwrap();
        std::fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
        // Long enough for a file system that keeps time coarsely to see one.
        std::thread::sleep(Duration::from_millis(50));
        let before = changed(&path);
        owners(&path).unwrap();
        assert_eq!(changed(&path), before);
    }

    /// A folder nobody may write in has no database made in it, and is no
    /// folder that lacks one.
    #[test]
    fn why_a_database_is_not_made_is_said_as_the_system_said_it() {
        let scratch = Scratch::new("lunarlight-store-sqlite-shut").unwrap();
        let shut = scratch.join("shut");
        std::fs::create_dir(&shut).unwrap();
        let mode = |bits| std::fs::set_permissions(&shut, Permissions::from_mode(bits)).unwrap();
        mode(0o500);
        let refused = super::made(&shut.join("store.sqlite"));
        mode(0o700);
        assert_eq!(refused.unwrap_err().kind(), ErrorKind::PermissionDenied);
    }
}
