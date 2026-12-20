//! The suite of every key-value store as a module for Deno, which `tests/deno.rs`
//! runs there.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod suite {
    use lunarlight_store::{Kv as _, StoreError, Versionstamp};
    use lunarlight_store_deno_kv::DenoKv;
    use lunarlight_testkit::conformance::{kv_conformance, lease_conformance, limit_conformance};
    use lunarlight_testkit::hosted::{kind_alone, said};
    use wasm_bindgen::prelude::*;

    /// Runs the suite of a store over `deno`, and the suites of a lease and
    /// of limits over it, then all three over `counting`, a store that
    /// stands in for Deno KV as a host other than Deno may, and answers
    /// what failed of each.
    #[wasm_bindgen]
    pub async fn conformance(deno: JsValue, counting: JsValue) -> String {
        let mut ran = Vec::new();
        for opened in [deno, counting] {
            let kv = DenoKv::new(opened);
            ran.push(kind_alone(&kv, "DenoKv"));
            for suite in [
                kv_conformance().run(&kv).await,
                lease_conformance().run(&kv).await,
                limit_conformance().run(&kv).await,
            ] {
                ran.push(suite.map_err(|failed| failed.to_string()));
            }
        }
        said(ran)
    }

    /// Whether the versionstamp of a key, in upper case, is held: answers
    /// `not held` where a write and a delete that name it are not made, and
    /// what happened otherwise. Deno reads a check's digits in either case.
    #[wasm_bindgen]
    pub async fn respelled(opened: JsValue) -> String {
        let kv = DenoKv::new(opened);
        let key = ["respelled".to_owned()];
        // A versionstamp with a letter in it, which comes by the tenth write.
        let mut stamp = None;
        let mut value = 0;
        while stamp
            .as_ref()
            .is_none_or(|stamp: &Versionstamp| stamp.0 == stamp.0.to_uppercase())
        {
            value += 1;
            match kv.set_if(&key, vec![value], stamp).await {
                Ok(Some(made)) if value < 32 => stamp = Some(made),
                other => return format!("no versionstamp with a letter: {other:?}"),
            }
        }
        let Some(stamp) = stamp else {
            return "no versionstamp".to_owned();
        };
        let upper = Versionstamp(stamp.0.to_uppercase());
        let set = kv.set_if(&key, vec![0], Some(upper.clone())).await;
        let deleted = kv.delete_if(&key, upper).await;
        let there = kv.get(&key).await;
        let kept = there
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .is_some_and(|there| there.value == [value] && there.versionstamp == stamp);
        if set == Ok(None) && deleted == Ok(false) && kept {
            "not held".to_owned()
        } else {
            format!("held: {set:?} {deleted:?} {there:?}")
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
