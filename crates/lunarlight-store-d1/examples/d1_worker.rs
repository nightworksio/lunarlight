//! The suite of every SQL database as a module for a Worker, which `workerd.rs`
//! runs inside workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_store_d1::D1;
    use lunarlight_testkit::conformance::sql_conformance;
    use wasm_bindgen::prelude::*;

    /// Runs the suite over `database`, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(database: JsValue) -> String {
        let ran = sql_conformance().run(&D1::new(database)).await;
        ran.map_or_else(
            |failures| failures.to_string(),
            |()| "it conforms".to_owned(),
        )
    }
}
