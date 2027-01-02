//! The suites of every SQL database and of a key-value store kept in a
//! table of one, as a module for a Worker, which `workerd.rs` runs inside
//! workerd, and `node.rs` runs in Node over a fake of D1.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub(crate) mod worker {
    use lunarlight_store::Sql as _;
    use lunarlight_store_d1::D1Sql;
    use lunarlight_testkit::conformance::{sql_conformance, sql_kv_conformance};
    use lunarlight_testkit::hosted::{kind_alone, said};
    use wasm_bindgen::prelude::*;

    /// Runs the suites over `database`, and answers what failed, whether the
    /// binding shows more of itself than its kind, and whether `session`, a
    /// session of the database's, is taken for it.
    #[wasm_bindgen]
    pub async fn conformance(database: JsValue, session: JsValue) -> String {
        let sql = D1Sql::new(database);
        let shown = kind_alone(&sql, "D1Sql");
        let taken = match D1Sql::new(session).transaction(Vec::new()).await {
            Err(refused) if refused.reason().contains("a session of D1's") => Ok(()),
            other => Err(format!("a session is no database: {other:?}")),
        };
        said([
            sql_conformance()
                .run(&sql)
                .await
                .map_err(|failed| failed.to_string()),
            sql_kv_conformance()
                .run(&sql)
                .await
                .map_err(|failed| failed.to_string()),
            shown,
            taken,
        ])
    }
}
