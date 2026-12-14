//! The suites of every SQL database and of a key-value store kept in a
//! table of one, as a module for a Worker, which `workerd.rs` runs inside
//! workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_store_d1::D1;
    use lunarlight_testkit::conformance::{sql_conformance, sql_kv_conformance};
    use wasm_bindgen::prelude::*;

    /// Runs the suites over `database`, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(database: JsValue) -> String {
        let sql = D1::new(database);
        let failed: Vec<String> = [
            sql_conformance().run(&sql).await,
            sql_kv_conformance().run(&sql).await,
        ]
        .into_iter()
        .filter_map(Result::err)
        .map(|failures| failures.to_string())
        .collect();
        if failed.is_empty() {
            "it conforms".to_owned()
        } else {
            failed.join("\n")
        }
    }
}
