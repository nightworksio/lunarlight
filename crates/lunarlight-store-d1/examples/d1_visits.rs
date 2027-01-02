//! A count of visits kept in a Worker's D1 database: a module the Worker's
//! JavaScript calls with its binding, such as `env.DB`, and a page.
//!
//! The table is the Worker's own, made by a migration:
//! `CREATE TABLE visits (page TEXT PRIMARY KEY, seen INTEGER NOT NULL)`.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_store::{Sql as _, Statement, Value};
    use lunarlight_store_d1::D1Sql;
    use wasm_bindgen::prelude::*;

    /// Counts one more visit to `page` in the database `binding` reaches,
    /// and answers how many it has had.
    #[wasm_bindgen]
    pub async fn visit(binding: JsValue, page: String) -> Result<i64, JsError> {
        let sql = D1Sql::new(binding);
        let count = "INSERT INTO visits (page, seen) VALUES (?1, 1) \
                     ON CONFLICT (page) DO UPDATE SET seen = visits.seen + 1";
        let read = "SELECT seen FROM visits WHERE page = ?1";
        // Both run in one transaction, so the count read is the one written.
        let answers = sql
            .transaction(vec![
                Statement::change(count, vec![page.as_str().into()]),
                Statement::query(read, vec![page.into()]),
            ])
            .await
            .map_err(|refused| JsError::new(refused.reason()))?;
        let row = answers.last().and_then(|read| read.rows.first());
        match row.map(Vec::as_slice) {
            Some([Value::Integer(seen)]) => Ok(*seen),
            _ => Err(JsError::new("the count was not read")),
        }
    }
}
