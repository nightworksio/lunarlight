//! The storage of a Durable Object, through what the object is given of it.

use std::fmt;
use std::future::{Future, poll_fn};
use std::task::Poll;

use js_sys::Array;
use lunarlight_store::{Answer, Answers, Current, Dialect, Sql, Statement, StoreError};
use lunarlight_store_js::{bound, failed, message, read};
use lunarlight_store_sqlite_dialect::checked;
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

use crate::crossing::{reply, statements};
use crate::transaction::{Returned, transacted};

#[wasm_bindgen]
extern "C" {
    type Storage;

    type Database;

    type Cursor;

    #[wasm_bindgen(method, getter, catch)]
    fn sql(this: &Storage) -> Result<Database, JsValue>;

    #[wasm_bindgen(method, catch, js_name = transactionSync)]
    fn transaction_sync(
        this: &Storage,
        run: &mut dyn FnMut() -> Result<(), JsValue>,
    ) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch, variadic)]
    fn exec(this: &Database, sql: &str, values: &Array) -> Result<Cursor, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn raw(this: &Cursor) -> Result<Raw, JsValue>;

    #[wasm_bindgen(method, getter, catch, js_name = columnNames)]
    fn column_names(this: &Cursor) -> Result<Array, JsValue>;

    type Raw;

    #[wasm_bindgen(method, catch, js_name = toArray)]
    fn to_array(this: &Raw) -> Result<Array, JsValue>;
}

/// The SQLite database of a Cloudflare Durable Object, for the code in the object.
///
/// The object's class must be one that keeps its state in SQLite. What differs from
/// another SQLite:
///
/// - Every number is bound as a fraction, so `?1 / 2` of 5 is 2.5. A column that
///   holds integers makes it one, and so does `CAST(?1 AS INTEGER)`.
/// - An integer past [`EXACT_INTEGER`](lunarlight_store::EXACT_INTEGER) is refused.
/// - A transaction that changes anything reads each table that has a foreign key
///   `DEFERRABLE INITIALLY DEFERRED`, whole. Large tables are better without one.
pub struct DurableObjectSql {
    storage: SendWrapper<Storage>,
}

impl DurableObjectSql {
    /// The database in `storage`, as the object's `ctx.storage` is.
    ///
    /// It is used on the thread it was made on, which in a Worker is the only one.
    #[must_use]
    pub fn new(storage: JsValue) -> Self {
        Self {
            storage: SendWrapper::new(storage.unchecked_into()),
        }
    }

    /// Runs the statements a Worker sent through [`ReachedSql`](crate::ReachedSql) in
    /// one transaction, as [`transaction`](Sql::transaction) runs them, and
    /// answers what is sent back: the answers, or the error in its parts.
    ///
    /// The object's class calls this from the method the Worker calls,
    /// [`METHOD`](crate::METHOD) unless it names another, with what that
    /// method was given.
    #[must_use]
    pub fn answer(&self, asked: &JsValue) -> JsValue {
        reply(statements(asked).and_then(|statements| self.run(&statements)))
    }

    /// The storage of an object answers at once, so there is nothing to wait for.
    fn run(&self, statements: &[Statement]) -> Result<Vec<Answer>, StoreError> {
        checked(statements)?;
        let thrown = |thrown: JsValue| failed(&message(&thrown), statements);
        let database = self.storage.sql().map_err(thrown)?;
        let mut answers = Ok(vec![]);
        let ended = self.storage.transaction_sync(&mut || {
            answers = transacted(statements, &|statement| rows(&database, statement));
            // What is thrown rolls the transaction back.
            match &answers {
                Ok(_) => Ok(()),
                Err(error) => Err(js_sys::Error::new(error.reason()).into()),
            }
        });
        // An answer that is an error is the one that was thrown.
        answers.and_then(|answers| ended.map(|()| answers).map_err(thrown))
    }
}

impl fmt::Debug for DurableObjectSql {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DurableObjectSql").finish_non_exhaustive()
    }
}

/// An object's storage is private to it, and Cloudflare calls it strongly
/// consistent.
impl Current for DurableObjectSql {}

impl Sql for DurableObjectSql {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    /// An object's SQLite storage holds a row, a text or bytes of up to
    /// 2 MB.
    fn most_bytes(&self) -> usize {
        crate::MOST_ROW
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        poll_fn(move |_| Poll::Ready(self.run(&statements)))
    }
}

/// Runs `statement`, and reads its rows and the names of their columns where
/// they are asked for.
fn rows(database: &Database, statement: &Statement) -> Result<Returned, StoreError> {
    let thrown = |thrown: JsValue| failed(&message(&thrown), std::slice::from_ref(statement));
    let values = bound(&statement.params)?;
    let cursor = database.exec(&statement.sql, &values).map_err(thrown)?;
    let rows = cursor
        .raw()
        .and_then(|rows| rows.to_array())
        .map_err(thrown)?;
    if statement.answers == Answers::Changes {
        return Ok((vec![], vec![]));
    }
    // Asked once, for the answer and for the column a value that cannot be
    // read is in. The cursor knows them where it returned no row too.
    let names: Vec<String> = cursor
        .column_names()
        .map_err(thrown)?
        .iter()
        .map(|name| name.as_string().unwrap_or_default())
        .collect();
    let called = |index: usize| names.get(index).map_or("", String::as_str);
    let rows = rows.iter().map(|row| {
        let values = Array::from(&row);
        let values = values.iter().enumerate();
        values
            .map(|(index, value)| read(&value, index, called(index)))
            .collect()
    });
    let rows = rows.collect::<Result<_, StoreError>>()?;
    Ok((names, rows))
}
