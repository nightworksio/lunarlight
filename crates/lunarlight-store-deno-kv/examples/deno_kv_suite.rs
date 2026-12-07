//! The suite of every key-value store as a module for Deno, which `tests/deno.rs`
//! runs there.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod suite {
    use lunarlight_store::{Kv as _, StoreError};
    use lunarlight_store_deno_kv::DenoKv;
    use lunarlight_testkit::conformance::{kv_conformance, lease_conformance};
    use wasm_bindgen::prelude::*;

    /// Runs the suite of a store over `opened`, and the suite of a lease
    /// over it, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(opened: JsValue) -> String {
        let kv = DenoKv::new(opened);
        let failed: Vec<String> = [
            kv_conformance().run(&kv).await,
            lease_conformance().run(&kv).await,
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

    /// What is said of a value that is larger than Deno holds, and of one that is
    /// no bytes, at `["other"]`.
    #[wasm_bindgen]
    pub async fn refusals(opened: JsValue) -> Vec<String> {
        let kv = DenoKv::new(opened);
        let key = ["other".to_owned()];
        let absent = ["large".to_owned()];
        let large = kv.set_if(&absent, vec![0; 100_000], None);
        let told = |error: Option<StoreError>| format!("{error:?}");
        vec![
            told(large.await.err()),
            told(kv.get(&key).await.err()),
            told(kv.list(&[]).await.err()),
        ]
    }
}
