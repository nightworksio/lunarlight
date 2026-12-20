//! The suites of every SQL database and of a key-value store kept in a
//! table of one, as a module for a Worker, which `workerd.rs` runs inside
//! workerd: in the object, and from the Worker through a stub of it.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_store::{Sql, Statement};
    use lunarlight_store_durable_object::{DurableObject, Reached};
    use lunarlight_testkit::conformance::{sql_conformance, sql_kv_conformance};
    use lunarlight_testkit::hosted::{CONFORMS, kind_alone, said};
    use wasm_bindgen::prelude::*;

    /// Runs the suites over `storage`, in the object, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(storage: JsValue) -> String {
        suites(&DurableObject::new(storage), "DurableObject").await
    }

    /// Runs the suites over the object `reached` of `namespace`, from the
    /// Worker, and answers what failed; and that a stub calling a method
    /// the object's class lacks is answered by none.
    #[wasm_bindgen]
    pub async fn reached(namespace: JsValue) -> String {
        let elsewhere = Reached::new(namespace.clone(), "reached").calling("elsewhere");
        let select = vec![Statement::query("SELECT 1", Vec::new())];
        let called = match elsewhere.transaction(select).await {
            Ok(_) => Err("a stub calling a method its class lacks was answered".to_owned()),
            Err(_) => Ok(()),
        };
        let ran = suites(&Reached::new(namespace, "reached"), "Reached").await;
        said(
            [called]
                .into_iter()
                .chain((ran != CONFORMS).then_some(Err(ran))),
        )
    }

    /// What the object answers a Worker's transaction with.
    #[wasm_bindgen]
    pub fn answer(storage: JsValue, asked: &JsValue) -> JsValue {
        DurableObject::new(storage).answer(asked)
    }

    /// Runs the suites over `sql`, and answers what failed, and whether it
    /// shows more of itself than `kind`.
    async fn suites(sql: &(impl Sql + std::fmt::Debug), kind: &str) -> String {
        let showing = kind_alone(sql, kind);
        said([
            sql_conformance()
                .run(sql)
                .await
                .map_err(|failed| failed.to_string()),
            sql_kv_conformance()
                .run(sql)
                .await
                .map_err(|failed| failed.to_string()),
            showing,
        ])
    }
}
