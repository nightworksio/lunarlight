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
//!
//! A batch of writes is one transaction, which the database keeps whole or
//! not at all only where one of its statements fails. A count of the rows
//! changed is read once the transaction is kept, too late for that, so each
//! write of a batch is made to fail where its key is not at what it
//! expects: a key is made by an `INSERT` with no way round its primary key,
//! and a key to be replaced or deleted has its epoch set to `NULL` where
//! its version is another, and is looked for after, by a statement that
//! inserts a row with no epoch where it is not there. The column holds no
//! `NULL`, so the database refuses either, and keeps none of the batch.
//!
//! A key that is only checked is held the same way: one that is to be there
//! by the same update and the same look, which leave it as it was, and one
//! that is to be absent by a row made and deleted again. That row is what
//! another writer of the key waits for, or meets, so of two batches that
//! each write what the other checks one is kept: a read would hold nothing.
//!
//! The update that checks a key also holds its row until the transaction
//! ends, so no other writer moves it between the check and the write, on a
//! database whose reads see what others committed since, as Postgres's do.
//! The writes are ordered by their keys' names, so two batches hold their
//! rows in one order and neither waits for the other in turn.
//!
//! A database does not say which statement it refused for, in words that
//! name no value, so the store reads each key of a refused batch after it,
//! and names the first that is not at what its write expected. Where each
//! is by then, the refusal is answered as it was.

use std::fmt;

use crate::current::Current;
use crate::error::{FailedKind, StoreError};
use crate::kv::{Kv, MOST_KEY_BYTES, Pair, Stamped, Versionstamp, key_held, value_held};
use crate::migrate::{MigrateError, Migration, migrate};
use crate::names;
use crate::page::{Cursor, Page, PageSize};
use crate::sql::{Answer, Dialect, Sql, Statement, Value};
use crate::together::{Together, Write};

/// The name of the list the table's layout is migrated by, which is the
/// same for every store in the table.
const HISTORY: &str = "lunarlight-kv";

/// The most bytes of a row that are neither a name nor the value: the
/// epoch's 32 digits, the version, and what the database writes of each
/// column, with room to spare.
const ROW: usize = 64;

/// The most bytes of a row that are not the value or the store's name: the
/// key's name, in up to three bytes for each of the key's, and the rest.
const NAME_AND_ROW: usize = 3 * MOST_KEY_BYTES + ROW;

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

/// The error of a version counted as far as it goes.
fn spent() -> StoreError {
    StoreError::refused("a value was replaced as often as its version counts")
}

/// What one write of a batch answers, once its transaction is kept.
enum Kept {
    /// A key made, whose epoch the statement at this place of the
    /// transaction answers.
    Made(usize),
    /// A value replaced, at this versionstamp.
    Replaced(Versionstamp),
    /// A key deleted, or only checked, which the batch gives none.
    Unstamped,
}

impl Kept {
    /// The versionstamp the write gave its key, as `answers` tell it.
    fn read(self, answers: &[Answer]) -> Result<Option<Versionstamp>, StoreError> {
        match self {
            Self::Made(at) => {
                let rows = answers.get(at).map(|answer| answer.rows.as_slice());
                match rows.unwrap_or_default() {
                    [row] => match row.as_slice() {
                        [Value::Text(epoch)] => Ok(Some(stamp(epoch, 1))),
                        _ => Err(unlike("an epoch")),
                    },
                    [] => Err(unlike("an epoch")),
                    _ => Err(doubled()),
                }
            }
            Self::Replaced(versionstamp) => Ok(Some(versionstamp)),
            Self::Unstamped => Ok(None),
        }
    }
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

    /// What a key whose version is `version` keeps as its epoch where its
    /// epoch is `epoch`, and `NULL`, which the column refuses, where either
    /// is another: the parameters at `epoch` and `version` name the two.
    fn held_at(&self, epoch: usize, version: usize) -> String {
        format!(
            "CASE WHEN epoch = {} AND version = {} THEN epoch END",
            self.at(epoch),
            self.at(version)
        )
    }

    /// The statement that fails where the key `name` is not at `epoch` and
    /// `version`: it inserts a row with no epoch, which the column refuses,
    /// where there is none at them. Each parameter is named once, as some
    /// hosts count the names and not the numbers.
    fn there(&self, name: &str, epoch: &str, version: i64) -> Statement {
        let there = format!(
            "INSERT INTO lunarlight_kv (store, name, value, epoch, version) SELECT CAST({} AS TEXT), CAST({} AS TEXT), CAST(NULL AS BYTEA), CAST(NULL AS TEXT), 0 WHERE NOT EXISTS (SELECT 1 FROM lunarlight_kv WHERE store = {} AND name = {} AND epoch = {} AND version = {})",
            self.at(1),
            self.at(2),
            self.at(3),
            self.at(4),
            self.at(5),
            self.at(6)
        );
        let store = || Value::from(self.store.as_str());
        let params = vec![
            store(),
            name.into(),
            store(),
            name.into(),
            epoch.into(),
            version.into(),
        ];
        Statement::change(there, params)
    }

    /// The statements that make `write`, whose key's name is `name`, in the
    /// transaction of a batch, where its first one is at the place `at`,
    /// with what it answers once that is kept. Each fails where the key is
    /// not at what the write expects. `None` where the write expects a
    /// versionstamp this store gives no value.
    fn batched(
        &self,
        write: &Write,
        name: &str,
        at: usize,
    ) -> Result<Option<(Vec<Statement>, Kept)>, StoreError> {
        let mut params = vec![self.store.as_str().into(), name.into()];
        let Some(expected) = write.expected() else {
            return Ok(Some(match write {
                Write::Set { value, .. } => {
                    (vec![self.unheld(params, value.clone())], Kept::Made(at))
                }
                _ => {
                    let gone = format!("DELETE FROM lunarlight_kv WHERE {}", self.about());
                    let made = self.unheld(params.clone(), Vec::new());
                    (vec![made, Statement::change(gone, params)], Kept::Unstamped)
                }
            }));
        };
        let Some((epoch, version)) = parsed(expected) else {
            return Ok(None);
        };
        if let Write::Set { value, .. } = write {
            let next = version.checked_add(1).ok_or_else(spent)?;
            let replaced = format!(
                "UPDATE lunarlight_kv SET value = {}, version = {}, epoch = {} WHERE {}",
                self.at(3),
                self.at(4),
                self.held_at(5, 6),
                self.about()
            );
            params.extend([
                value.clone().into(),
                next.into(),
                epoch.into(),
                version.into(),
            ]);
            let statements = vec![
                Statement::change(replaced, params),
                self.there(name, epoch, next),
            ];
            return Ok(Some((statements, Kept::Replaced(stamp(epoch, next)))));
        }
        let held = format!(
            "UPDATE lunarlight_kv SET epoch = {} WHERE {}",
            self.held_at(3, 4),
            self.about()
        );
        params.extend([epoch.into(), version.into()]);
        let mut statements = vec![
            Statement::change(held, params.clone()),
            self.there(name, epoch, version),
        ];
        if matches!(write, Write::Delete { .. }) {
            let deleted = format!(
                "DELETE FROM lunarlight_kv WHERE {} AND epoch = {} AND version = {}",
                self.about(),
                self.at(3),
                self.at(4)
            );
            statements.push(Statement::change(deleted, params));
        }
        Ok(Some((statements, Kept::Unstamped)))
    }

    /// The statement that makes a key with `value` and answers its epoch,
    /// and that fails where the key holds one: `params` name the key.
    fn unheld(&self, mut params: Vec<Value>, value: Vec<u8>) -> Statement {
        let made = format!(
            "INSERT INTO lunarlight_kv (store, name, value, epoch, version) VALUES ({}, {}, {}, {}, 1) RETURNING epoch",
            self.at(1),
            self.at(2),
            self.at(3),
            epoch(self.sql.dialect())
        );
        params.push(value.into());
        Statement::query(made, params)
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
        key_held(key, MOST_KEY_BYTES)?;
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
        key_held(key, MOST_KEY_BYTES)?;
        value_held(&value, self.most_value())?;
        let mut params = self.named(key)?;
        let Some(expected) = expected else {
            return self.made(params, value).await;
        };
        let Some((epoch, version)) = parsed(&expected) else {
            return Ok(None);
        };
        let next = version.checked_add(1).ok_or_else(spent)?;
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

    /// What the database keeps in a row, less what the rest of the row
    /// takes: the store's name, the key's, which `names` writes in up to
    /// three bytes for each of its own, and the versionstamp.
    fn most_value(&self) -> usize {
        let rest = self.store.len().saturating_add(NAME_AND_ROW);
        self.sql.most_bytes().saturating_sub(rest)
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        key_held(key, MOST_KEY_BYTES)?;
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

    /// Every batch, in one transaction: the database's own limits refuse
    /// one past them, and keep none of it.
    fn together(&self) -> usize {
        usize::MAX
    }

    /// A batch is one transaction, of the statements of each write in the
    /// order of their keys' names, as the module says.
    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::checked(&writes, usize::MAX)?;
        Write::held(&writes, MOST_KEY_BYTES, self.most_value())?;
        if writes.is_empty() {
            return Ok(Together::Written(Vec::new()));
        }
        let mut named = Vec::with_capacity(writes.len());
        for (place, write) in writes.iter().enumerate() {
            named.push((names::name(write.key())?, place, write));
        }
        // A key is named once in a batch, so the names alone order it.
        named.sort_by(|(one, ..), (other, ..)| one.cmp(other));
        let mut statements = Vec::new();
        let mut kept = Vec::with_capacity(writes.len());
        for (name, place, write) in named {
            let Some((more, answer)) = self.batched(write, &name, statements.len())? else {
                let key = write.key().to_vec();
                return Ok(Together::Moved { place, key });
            };
            statements.extend(more);
            kept.push((place, answer));
        }
        kept.sort_by_key(|(place, _)| *place);
        let answers = match self.sql.transaction(statements).await {
            Ok(answers) => answers,
            Err(refused) if refused.failed() == FailedKind::Refused => {
                return Together::found(self, &writes).await?.ok_or(refused);
            }
            Err(error) => return Err(error),
        };
        let written = kept.into_iter().map(|(_, kept)| kept.read(&answers));
        Ok(Together::Written(written.collect::<Result<_, _>>()?))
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
