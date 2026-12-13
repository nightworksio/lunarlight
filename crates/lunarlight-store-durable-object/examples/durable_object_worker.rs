//! The suite of every SQL database as a module for a Worker, which `workerd.rs`
//! runs inside workerd: in the object, and from the Worker through a stub of it.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_store::Sql;
    use lunarlight_store_durable_object::{DurableObject, Reached};
    use lunarlight_testkit::conformance::sql_conformance;
    use wasm_bindgen::prelude::*;

    /// Runs the suite over `storage`, in the object, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(storage: JsValue) -> String {
        said(&DurableObject::new(storage)).await
    }

    /// Runs the suite over the object `reached` of `namespace`, from the
    /// Worker, and answers what failed.
    #[wasm_bindgen]
    pub async fn reached(namespace: JsValue) -> String {
        said(&Reached::new(namespace, "reached")).await
    }

    /// What the object answers a Worker's transaction with.
    #[wasm_bindgen]
    pub fn answer(storage: JsValue, asked: &JsValue) -> JsValue {
        DurableObject::new(storage).answer(asked)
    }

    async fn said(sql: &impl Sql) -> String {
        let ran = sql_conformance().run(sql).await;
        ran.map_or_else(
            |failures| failures.to_string(),
            |()| "it conforms".to_owned(),
        )
    }
}
