//! The suite of every key-value store as a module for Deno, which `tests/deno.rs`
//! runs there.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod suite {
    use js_sys::Function;
    use lunarlight_store::{Cursor, Kv as _, PageSize, StoreError, Together, Versionstamp, Write};
    use lunarlight_store_deno_kv::DenoKv;
    use lunarlight_testkit::conformance::{
        kv_conformance, lease_conformance, limit_conformance, reads_a_longer_key,
        reads_a_page_alone,
    };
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

    /// Whether the record `left`, which the script laid in `opened` under `a`
    /// and a part of `longer` characters, is read, moved and deleted, and
    /// whether nothing is at a key Deno refuses to be asked of: `held`, or why
    /// not.
    #[wasm_bindgen]
    pub async fn longer_keys(opened: JsValue, longer: usize) -> String {
        let kv = DenoKv::new(opened);
        let key = ["a".to_owned(), "k".repeat(longer)];
        if let Err(failed) = reads_a_longer_key(&kv, &key, b"left").await {
            return failed.to_string();
        }
        let past = ["a".to_owned(), "k".repeat(4096)];
        let absent = kv.get(&past).await == Ok(None);
        let stamp = Versionstamp("0".repeat(20));
        let kept = kv.delete_if(&past, stamp).await == Ok(false);
        let listed = kv.list(&past).await == Ok(Vec::new());
        if absent && kept && listed {
            "held".to_owned()
        } else {
            format!("past what Deno takes: {absent} {kept} {listed}")
        }
    }

    /// Whether a page of `opened` reads no more than itself, by `handed`,
    /// which answers as text how many entries the lists of `opened` have
    /// handed over: `alone`, or why not.
    #[wasm_bindgen]
    pub async fn pages(opened: JsValue, handed: Function) -> String {
        let kv = DenoKv::new(opened);
        let read = || {
            let handed = handed.call0(&JsValue::NULL).ok();
            let handed = handed.and_then(|handed| handed.as_string());
            handed.and_then(|handed| handed.parse().ok()).unwrap_or(0)
        };
        match reads_a_page_alone(&kv, read).await {
            Ok(()) => "alone".to_owned(),
            Err(failed) => failed.to_string(),
        }
    }

    /// What a page of the keys under `["apart"]` says from after
    /// `["apart", "a"]` on.
    #[wasm_bindgen]
    pub async fn paged_on(opened: JsValue) -> String {
        let (kv, prefix) = (DenoKv::new(opened), ["apart".to_owned()]);
        let cursor = Cursor::after(&prefix, &["apart".to_owned(), "a".to_owned()]);
        let (Ok(cursor), Ok(size)) = (cursor, PageSize::new(1)) else {
            return "no cursor".to_owned();
        };
        let page = kv.page(&prefix, Some(cursor), size).await;
        format!("{:?}", page.map(|page| page.keys))
    }

    /// Whether the versionstamp of a key, in upper case, is held: answers
    /// `not held` where a write, a delete and a batch that name it are not
    /// made, and what happened otherwise. Deno reads a check's digits in
    /// either case.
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
        let deleted = kv.delete_if(&key, upper.clone()).await;
        let made = ["respelled".to_owned(), "made".to_owned()];
        let batch = vec![
            Write::Set {
                key: made.to_vec(),
                value: vec![0],
                expected: None,
            },
            Write::Delete {
                key: key.to_vec(),
                expected: upper,
            },
        ];
        let together = kv.write_together(batch).await;
        let moved = Together::Moved {
            place: 1,
            key: key.to_vec(),
        };
        let unmade = kv.get(&made).await;
        let there = kv.get(&key).await;
        let kept = there
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .is_some_and(|there| there.value == [value] && there.versionstamp == stamp);
        let batched = together == Ok(moved) && unmade == Ok(None);
        if set == Ok(None) && deleted == Ok(false) && batched && kept {
            "not held".to_owned()
        } else {
            format!("held: {set:?} {deleted:?} {together:?} {unmade:?} {there:?}")
        }
    }

    /// What is said of a value that is larger than Deno holds, and of one that is
    /// no bytes, at `["other"]`, as it is read, listed, and passed over by its key
    /// alone; then of a batch that sets a value larger than Deno holds, and of
    /// one that expects a versionstamp Deno could not have given, which Deno
    /// throws for alike.
    #[wasm_bindgen]
    pub async fn refusals(opened: JsValue) -> Vec<String> {
        let kv = DenoKv::new(opened);
        let key = ["other".to_owned()];
        let absent = ["large".to_owned()];
        let large = kv.set_if(&absent, vec![0; 100_000], None);
        let told = |error: Option<StoreError>| format!("{error:?}");
        let batch = |value: Vec<u8>, expected: Option<Versionstamp>| {
            let key = absent.to_vec();
            vec![Write::Set {
                key,
                value,
                expected,
            }]
        };
        let ungiven = Some(Versionstamp("no versionstamp".to_owned()));
        vec![
            told(large.await.err()),
            told(kv.get(&key).await.err()),
            told(kv.list(&[]).await.err()),
            told(kv.keys(&[]).await.err()),
            told(kv.write_together(batch(vec![0; 100_000], None)).await.err()),
            format!("{:?}", kv.write_together(batch(vec![0], ungiven)).await),
        ]
    }
}
