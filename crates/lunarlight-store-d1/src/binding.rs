//! D1, through its binding.

use std::fmt;
use std::future::Future;

use js_sys::{Array, Object};
use lunarlight_store::{Answer, Current, Dialect, Sql, Statement, StoreError, Value};
use lunarlight_store_js::{bound, failed, member, message, read};
use lunarlight_store_sqlite_dialect::checked;
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

use crate::batch::{Ran, answers, batched, in_order};

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    type Database;

    type Prepared;

    #[wasm_bindgen(method, catch)]
    fn prepare(this: &Database, sql: &str) -> Result<Prepared, JsValue>;

    #[wasm_bindgen(method, catch, variadic)]
    fn bind(this: &Prepared, values: &Array) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn batch(this: &Database, statements: &Array) -> Result<JsValue, JsValue>;
}

/// A Cloudflare D1 database, through the binding a Worker has to it.
///
/// A transaction is one batch, which D1 runs whole or not at all. What differs
/// from another SQLite is JavaScript's:
///
/// - A row is an object, so of two columns with one name only the last is there.
///   Give each a name of its own.
/// - An answer's names are those of its first row, so a statement that
///   returned no row names no column.
/// - Every number is bound as a fraction, so `?1 / 2` of 5 is 2.5. A column that
///   holds integers makes it one, and so does `CAST(?1 AS INTEGER)`.
/// - An integer past [`EXACT_INTEGER`](lunarlight_store::EXACT_INTEGER) is refused.
///
/// Every transaction is run by the database's primary, so a read sees all that
/// was written before it. D1 asks a read replica only through a session of its
/// Sessions API, and what `withSession` answers is refused here.
pub struct D1Sql {
    database: SendWrapper<Database>,
}

impl D1Sql {
    /// The database that `binding` reaches, as the Worker's `env` holds it.
    ///
    /// It is used on the thread it was made on, which in a Worker is the only one.
    #[must_use]
    pub fn new(binding: JsValue) -> Self {
        Self {
            database: SendWrapper::new(binding.unchecked_into()),
        }
    }
}

impl fmt::Debug for D1Sql {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("D1Sql").finish_non_exhaustive()
    }
}

/// D1 runs what is asked outside a session on the primary alone.
impl Current for D1Sql {}

impl Sql for D1Sql {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    /// D1's own: a row, a text or bytes of up to 2,000,000 bytes.
    fn most_bytes(&self) -> usize {
        crate::MOST_ROW
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let database = self.database.clone();
        SendWrapper::new(async move {
            // A session alone tells how far it has read.
            if member(&database, "getBookmark").is_function() {
                return Err(StoreError::refused(
                    "the binding is a session of D1's, whose reads may be of a replica that lags: give the database itself",
                ));
            }
            checked(&statements)?;
            // D1 refuses a batch of none.
            if statements.is_empty() {
                return Ok(vec![]);
            }
            let thrown = |thrown: JsValue| failed(&message(&thrown), &statements);
            let prepared = Array::new();
            for statement in batched(&statements) {
                let values = bound(&statement.params)?;
                let one = database.prepare(&statement.sql);
                prepared.push(&one.and_then(|one| one.bind(&values)).map_err(thrown)?);
            }
            let results = database.batch(&prepared).await.map_err(thrown)?;
            answers(
                &statements,
                Array::from(&results).iter().map(|one| ran(&one)).collect(),
            )
        })
    }
}

/// What D1 says of one statement.
fn ran(result: &JsValue) -> Ran {
    let meta = member(result, "meta");
    let results = Array::from(&member(result, "results"));
    Ran {
        // Those of the first row, as every row of a statement has the same.
        names: match results.length() {
            0 => vec![],
            _ => names_of(&results.get(0).unchecked_into()),
        },
        rows: results
            .iter()
            .map(|row| row_of(&row.unchecked_into()))
            .collect(),
        changes: member(&meta, "changes").is_truthy(),
        kept: member(&meta, "changed_db").is_truthy(),
    }
}

/// The names of the columns of `row`, which are its keys, in their order.
fn names_of(row: &Object) -> Vec<String> {
    Object::keys(row)
        .iter()
        .map(|name| name.as_string().unwrap_or_default())
        .collect()
}

/// The values of `row`, in the order of its columns, each named by its key
/// where it cannot be read.
fn row_of(row: &Object) -> Result<Vec<Value>, StoreError> {
    let names = names_of(row);
    in_order(&names)?;
    let values = Object::values(row);
    let columns = names.iter().zip(values.iter()).enumerate();
    columns
        .map(|(index, (name, value))| read(&value, index, name))
        .collect()
}
