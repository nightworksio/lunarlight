//! A key-value store kept in one table of a SQL database.
//!
//! An application that has a SQL database has a key-value store as well,
//! so what stands on [`Kv`], records, a lease, limits on requests coming
//! in, runs on every host that has one. The table is `lunarlight_kv`: the
//! name of the store a row belongs to, the name of its key, its value, and
//! its versionstamp in two columns, an epoch and a version. Several stores
//! share the table, each by its own name, which is bound to each statement
//! as a value and is never part of one. A value is bytes, a `BLOB` in
//! SQLite and a `BYTEA` in Postgres, so a connection made to read no bytes
//! refuses every value it is asked for.
//!
//! A key is named as `names` names it, each part closed by `~` and written
//! in letters, digits, `-` and `_` alone, so the names of the keys under a
//! prefix are the names that start with the prefix's, and lie between the
//! prefix's name and that name with a character after it that no name
//! holds. The names are compared byte by byte: SQLite's text is, and the
//! table's columns are made so in Postgres, whatever the database's own
//! order of text is.
//!
//! The versionstamp is the epoch a key drew when it was made, a `.`, and
//! how many times its value has been written since. A write is conditional
//! in its `WHERE`: a key is made where there is none, and its value is
//! replaced or deleted where it is still at the epoch and the version that
//! were read, and the count of the rows the statement changed says whether
//! it was. The database draws the epoch as 32 hexadecimal digits: sixteen
//! random bytes in SQLite, and a random UUID's digits, 122 random bits, in
//! Postgres, whose core has no call for random bytes. So a key deleted and
//! made again never takes an earlier versionstamp back, and one that is
//! replaced counts up from it.

use std::fmt;

use crate::current::Current;
use crate::error::StoreError;
use crate::kv::{Kv, Pair, Stamped, Versionstamp};
use crate::migrate::{MigrateError, Migration, migrate};
use crate::names;
use crate::page::{Cursor, Page, PageSize};
use crate::sql::{Answer, Dialect, Sql, Statement, Value};

/// The name of the list the table's layout is migrated by, which is the
/// same for every store in the table.
const HISTORY: &str = "lunarlight-kv";

/// A character after every one a key's name holds, which closes the range
/// of the names under a prefix.
const PAST: char = '\u{7f}';

/// A key-value store kept in the table `lunarlight_kv` of a SQL database,
/// as the rows of the store it names.
///
/// It clones where its database does, and each clone is the one store.
#[derive(Clone)]
pub struct SqlKv<S> {
    sql: S,
    store: String,
}

/// The database is not shown, and the name of the store is: it is the
/// caller's own constant, and no key and no value is in it.
impl<S> fmt::Debug for SqlKv<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqlKv")
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

/// The statement that makes the table in `dialect`. Postgres compares
/// the names byte by byte only where their columns say so.
const fn table(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Sqlite => {
            "CREATE TABLE lunarlight_kv (store TEXT NOT NULL, name TEXT NOT NULL, value BLOB NOT NULL, epoch TEXT NOT NULL, version BIGINT NOT NULL, PRIMARY KEY (store, name))"
        }
        Dialect::Postgres => {
            "CREATE TABLE lunarlight_kv (store TEXT COLLATE \"C\" NOT NULL, name TEXT COLLATE \"C\" NOT NULL, value BYTEA NOT NULL, epoch TEXT NOT NULL, version BIGINT NOT NULL, PRIMARY KEY (store, name))"
        }
    }
}

/// An expression the database answers a new epoch with, as 32 lower-case
/// hexadecimal digits: sixteen random bytes in SQLite, and a random UUID's
/// digits in Postgres, of which 122 bits are random and the version's and
/// the variant's are fixed.
const fn epoch(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Sqlite => "lower(hex(randomblob(16)))",
        Dialect::Postgres => "replace(gen_random_uuid()::text, '-', '')",
    }
}

/// The versionstamp of the value at `epoch` and `version`.
fn stamp(epoch: &str, version: i64) -> Versionstamp {
    Versionstamp(format!("{epoch}.{version}"))
}

/// The epoch and the version `versionstamp` names, where it is one this
/// store gives: one that names them otherwise is no value's here.
fn parsed(versionstamp: &Versionstamp) -> Option<(&str, i64)> {
    let (epoch, version) = versionstamp.0.rsplit_once('.')?;
    let version = version.parse().ok()?;
    (stamp(epoch, version) == *versionstamp).then_some((epoch, version))
}

/// The error of a row that is not what the statement asks for, which
/// something other than this store wrote.
fn unlike(what: &str) -> StoreError {
    StoreError::refused(format!("a row of lunarlight_kv is not {what}"))
}

/// The error of a page whose rows are none of them a key's, with more rows
/// after them: the next page is asked for after a key, and there is none.
fn keyless() -> StoreError {
    StoreError::refused("a page of lunarlight_kv holds no key to go on after")
}

/// The error of a key answered in more than one row, which no table this
/// store made holds.
fn doubled() -> StoreError {
    StoreError::refused("lunarlight_kv answered more than one row for a key")
}

impl<S: Sql> SqlKv<S> {
    /// The store `store` of the table `lunarlight_kv` in `sql`. Nothing is
    /// asked of the database until the store is used; [`lay_out`] makes
    /// the table.
    ///
    /// [`lay_out`]: Self::lay_out
    #[must_use]
    pub fn new(sql: S, store: impl Into<String>) -> Self {
        Self {
            sql,
            store: store.into(),
        }
    }

    /// Makes the table `lunarlight_kv` where it is not made, through
    /// [`migrate`](crate::migrate()), under the history `lunarlight-kv`, and
    /// answers how many of its migrations this call ran. Any number of
    /// programs may call it at once, as any number may migrate.
    ///
    /// A program whose login may not make tables leaves this to one whose
    /// login may.
    ///
    /// # Errors
    ///
    /// As [`migrate`](crate::migrate()) says.
    pub async fn lay_out(&self) -> Result<usize, MigrateError> {
        let layout = Migration::new("a key-value store's table", [table(self.sql.dialect())]);
        migrate(&self.sql, HISTORY, &[layout]).await
    }

    /// How the statement names its parameter at `place`.
    fn at(&self, place: usize) -> String {
        self.sql.dialect().at(place)
    }

    /// The store's name and the name of `key`, the first two parameters of
    /// each statement about one key.
    fn named(&self, key: &[String]) -> Result<Vec<Value>, StoreError> {
        Ok(vec![self.store.as_str().into(), names::name(key)?.into()])
    }

    /// The condition of each statement about one key.
    fn about(&self) -> String {
        format!("store = {} AND name = {}", self.at(1), self.at(2))
    }

    /// The rows under `prefix`, each as its `columns`, in the order of
    /// their names, which the table's key keeps them in: so a list and the
    /// keys alone answer in one order, which a database is otherwise free to
    /// choose for each statement.
    async fn under(&self, columns: &str, prefix: &[String]) -> Result<Vec<Vec<Value>>, StoreError> {
        let under = names::prefix(prefix);
        let past = format!("{under}{PAST}");
        let read = format!(
            "SELECT {columns} FROM lunarlight_kv WHERE store = {} AND name > {} AND name < {} ORDER BY name",
            self.at(1),
            self.at(2),
            self.at(3)
        );
        let params = vec![self.store.as_str().into(), under.into(), past.into()];
        let answers = self
            .sql
            .transaction(vec![Statement::query(read, params)])
            .await?;
        Ok(Answer::first(answers).rows)
    }

    /// Makes `key` with `value` where it holds none, and answers the new
    /// versionstamp, or `None` where it holds one.
    async fn made(
        &self,
        mut params: Vec<Value>,
        value: Vec<u8>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let dialect = self.sql.dialect();
        let made = format!(
            "INSERT INTO lunarlight_kv (store, name, value, epoch, version) VALUES ({}, {}, {}, {}, 1) ON CONFLICT (store, name) DO NOTHING RETURNING epoch",
            self.at(1),
            self.at(2),
            self.at(3),
            epoch(dialect)
        );
        params.push(value.into());
        let answers = self
            .sql
            .transaction(vec![Statement::query(made, params)])
            .await?;
        match Answer::first(answers).rows.as_slice() {
            [] => Ok(None),
            [row] => match row.as_slice() {
                [Value::Text(epoch)] => Ok(Some(stamp(epoch, 1))),
                _ => Err(unlike("an epoch")),
            },
            _ => Err(doubled()),
        }
    }
}

/// As current as its database.
impl<S: Sql + Current> Current for SqlKv<S> {}

impl<S: Sql> Kv for SqlKv<S> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let read = format!(
            "SELECT value, epoch, version FROM lunarlight_kv WHERE {}",
            self.about()
        );
        let statement = Statement::query(read, self.named(key)?);
        let answers = self.sql.transaction(vec![statement]).await?;
        match Answer::first(answers).rows.as_slice() {
            [] => Ok(None),
            [row] => match row.as_slice() {
                [
                    Value::Bytes(value),
                    Value::Text(epoch),
                    Value::Integer(version),
                ] => Ok(Some(Stamped {
                    value: value.clone(),
                    versionstamp: stamp(epoch, *version),
                })),
                _ => Err(unlike("a value, an epoch and a version")),
            },
            _ => Err(doubled()),
        }
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let mut params = self.named(key)?;
        let Some(expected) = expected else {
            return self.made(params, value).await;
        };
        let Some((epoch, version)) = parsed(&expected) else {
            return Ok(None);
        };
        let next = version.checked_add(1).ok_or_else(|| {
            StoreError::refused("a value was replaced as often as its version counts")
        })?;
        let replaced = format!(
            "UPDATE lunarlight_kv SET value = {}, version = {} WHERE {} AND epoch = {} AND version = {}",
            self.at(3),
            self.at(4),
            self.about(),
            self.at(5),
            self.at(6)
        );
        params.extend([value.into(), next.into(), epoch.into(), version.into()]);
        let answers = self
            .sql
            .transaction(vec![Statement::change(replaced, params)])
            .await?;
        Ok((Answer::first(answers).changed == 1).then(|| stamp(epoch, next)))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let mut params = self.named(key)?;
        let Some((epoch, version)) = parsed(&expected) else {
            return Ok(false);
        };
        let deleted = format!(
            "DELETE FROM lunarlight_kv WHERE {} AND epoch = {} AND version = {}",
            self.about(),
            self.at(3),
            self.at(4)
        );
        params.extend([epoch.into(), version.into()]);
        let answers = self
            .sql
            .transaction(vec![Statement::change(deleted, params)])
            .await?;
        Ok(Answer::first(answers).changed == 1)
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let mut pairs = Vec::new();
        for row in self.under("name, value", prefix).await? {
            let Ok([Value::Text(name), Value::Bytes(value)]) = <[Value; 2]>::try_from(row) else {
                return Err(unlike("a name and a value"));
            };
            // A name another program wrote otherwise is no key's.
            if let Some(key) = names::read(&name) {
                pairs.push(Pair { key, value });
            }
        }
        Ok(pairs)
    }

    /// The names alone are read, and no value is sent.
    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let mut keys = Vec::new();
        for row in self.under("name", prefix).await? {
            let Ok([Value::Text(name)]) = <[Value; 1]>::try_from(row) else {
                return Err(unlike("a name"));
            };
            keys.extend(names::read(&name));
        }
        Ok(keys)
    }

    /// The names alone are read, from the name of the cursor's key on and
    /// one more than the page holds, so a page costs what it holds however
    /// many keys lie under the prefix. The order is the names', byte by
    /// byte, which the table's key keeps.
    ///
    /// The row past the page says whether another page comes, and is not
    /// answered. A name another program wrote otherwise is no key's, as in
    /// a list, so a page may hold fewer keys than rows; one whose rows are
    /// none of them a key's, with more rows after them, is refused.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let under = names::prefix(prefix);
        let past = format!("{under}{PAST}");
        // A cursor's key lies under its prefix, so its name lies between
        // the prefix's name and the end of the range.
        let from = match &after {
            Some(cursor) => names::prefix(cursor.under(prefix)?),
            None => under,
        };
        let most = i64::try_from(size.get()).map_or(i64::MAX, |most| most.saturating_add(1));
        let read = format!(
            "SELECT name FROM lunarlight_kv WHERE store = {} AND name > {} AND name < {} ORDER BY name LIMIT {}",
            self.at(1),
            self.at(2),
            self.at(3),
            self.at(4)
        );
        let params = vec![
            self.store.as_str().into(),
            from.into(),
            past.into(),
            most.into(),
        ];
        let answers = self
            .sql
            .transaction(vec![Statement::query(read, params)])
            .await?;
        let rows = Answer::first(answers).rows;
        let more = rows.len() > size.get();
        let mut keys = Vec::new();
        for row in rows.into_iter().take(size.get()) {
            let Ok([Value::Text(name)]) = <[Value; 1]>::try_from(row) else {
                return Err(unlike("a name"));
            };
            keys.extend(names::read(&name));
        }
        if !more {
            return Ok(Page { keys, next: None });
        }
        let last = keys.last().ok_or_else(keyless)?;
        let next = Some(Cursor::after(prefix, last)?);
        Ok(Page { keys, next })
    }
}

#[cfg(test)]
mod tests;
