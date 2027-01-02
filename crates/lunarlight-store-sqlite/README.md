# lunarlight-store-sqlite

Layer 3, edges, runtime adapter: the SQL port over SQLite, for native hosts.

`SqliteSql` is a `Sql` over one file, or over memory. SQLite itself is built
in, so nothing has to be installed and every machine has the same one. It
waits by blocking a thread, so each transaction runs on one of tokio's
blocking threads: this is where a runtime is allowed.

A database file is its owner's alone. One that is made is made so, and on
Unix one that is there, with the log and journal beside it, has group and
others taken off as it is opened, as an SSH client holds a key to the same.
One whose mode cannot be changed, such as another user's that others could
read, is not opened.

## Filling the port

A function that keeps something takes the port, and the application hands
it a `SqliteSql`:

```rust
use std::time::Duration;

use lunarlight_store::{Sql, Statement, StoreError, Value};
use lunarlight_store_sqlite::SqliteSql;

/// Counts one more visit to `page`, and answers how many it has had.
async fn visit(sql: &impl Sql, page: &str) -> Result<Option<i64>, StoreError> {
    let at = sql.dialect().at(1);
    let count = format!(
        "INSERT INTO visits (page, seen) VALUES ({at}, 1) \
         ON CONFLICT (page) DO UPDATE SET seen = visits.seen + 1"
    );
    let read = format!("SELECT seen FROM visits WHERE page = {at}");
    let answers = sql
        .transaction(vec![
            Statement::change(count, vec![page.into()]),
            Statement::query(read, vec![page.into()]),
        ])
        .await?;
    let row = answers.last().and_then(|read| read.rows.first());
    Ok(match row.map(Vec::as_slice) {
        Some([Value::Integer(seen)]) => Some(*seen),
        _ => None,
    })
}

// A file of the application's own, which waits up to five seconds for
// another process that holds it.
let sql = SqliteSql::open(&folder.join("visits.db"), Duration::from_secs(5))?;
let table = "CREATE TABLE IF NOT EXISTS visits (page TEXT PRIMARY KEY, seen INTEGER NOT NULL)";
sql.transaction(vec![Statement::change(table, vec![])]).await?;
visit(&sql, "/").await?;
assert_eq!(visit(&sql, "/").await?, Some(2));
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
