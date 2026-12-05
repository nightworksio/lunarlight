//! The suite of every SQL database as a module for a Worker, which `workerd.rs`
//! runs inside workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_store_durable_object::DurableObject;
    use lunarlight_testkit::conformance::sql_conformance;
    use wasm_bindgen::prelude::*;

    /// Runs the suite over `storage`, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(storage: JsValue) -> String {
        let ran = sql_conformance().run(&DurableObject::new(storage)).await;
        ran.map_or_else(
            |failures| failures.to_string(),
            |()| "it conforms".to_owned(),
        )
    }
}
