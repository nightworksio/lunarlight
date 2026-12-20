//! The suite of every host that connects by itself, as a module for a Worker,
//! which `workerd.rs` runs inside workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use js_sys::Function;
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_http::{Http as _, Method, Request};
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::hosted::{CONFORMS, HeaderBytes, Timers, egress_conformance, said};
    use wasm_bindgen::prelude::*;

    /// What the suite does not ask of `fetch`: that a request leaves no
    /// timer behind once it is answered, as `timers` counts them. A line
    /// where it does.
    async fn timed(service: &str, timers: &Function) -> Vec<String> {
        let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
        let Ok(client) = lunarlight_egress_fetch::client(policy) else {
            return vec!["no client is made".to_owned()];
        };
        let said = SecretText::plain(format!("{service}/said"));
        let count = || timers.call0(&JsValue::UNDEFINED).ok()?.as_string();
        let before = Timers::counted(count);
        if let Err(error) = client.send(Request::new(Method::Get, said)).await {
            return vec![format!("a request was not answered: {error}")];
        }
        let after = Timers::counted(count);
        Timers::left("a request", before, after)
            .into_iter()
            .collect()
    }

    /// Runs the suite against `service`, with `timers` counting the timers
    /// the Worker set that wait, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(service: String, timers: Function) -> String {
        // workerd reads a header's bytes as UTF-8, where Fetch reads
        // each as a character of its own.
        let reads = HeaderBytes::Utf8;
        let suite = egress_conformance(lunarlight_egress_fetch::client, &service, reads).await;
        let mut failures = timed(&service, &timers).await;
        if suite != CONFORMS {
            failures.insert(0, suite);
        }
        said(failures.into_iter().map(Err::<(), String>))
    }
}
