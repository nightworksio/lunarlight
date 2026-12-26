//! The suite of every host that connects by itself, as a module for a Worker,
//! which `workerd.rs` runs inside workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use js_sys::Function;
    use lunarlight_egress::{Outward, Policy, Timeout};
    use lunarlight_http::{Http, Method, Request};
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::hosted::{CONFORMS, HeaderBytes, Timers, egress_conformance, said};
    use wasm_bindgen::prelude::*;

    /// What the suite does not ask of `fetch`: that a request leaves no
    /// timer behind once it is answered, its deadline's among them, as
    /// `timers` counts them. A line where it does, or where `fetch` keeps no
    /// deadline.
    async fn timed(service: &str, timers: &Function) -> Vec<String> {
        let policy = Policy::STANDARD
            .outward(Outward::InternalAllowed)
            .deadline(Timeout::seconds::<30>());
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

    /// How many dripping answers the service has seen closed, or why it did
    /// not say.
    async fn dropped(client: &impl Http, service: &str) -> Result<u64, String> {
        let url = SecretText::plain(format!("{service}/dropped"));
        let answer = client.send(Request::new(Method::Get, url)).await;
        let body = answer.map_err(|error| error.to_string())?.body;
        let said = String::from_utf8(body.unwrap_or_default()).unwrap_or_default();
        said.parse()
            .map_err(|_| format!("{said:?} is no count of answers dropped"))
    }

    /// What the suite does not ask either: that a request given up on at its
    /// deadline is aborted, so the service sees it closed. What is wrong
    /// where it is not.
    async fn aborted(service: &str) -> Result<(), String> {
        let policy = Policy::STANDARD
            .outward(Outward::InternalAllowed)
            .deadline(Timeout::seconds::<1>());
        let client =
            lunarlight_egress_fetch::client(policy).map_err(|unkept| unkept.to_string())?;
        let before = dropped(&client, service).await?;
        let dripping = SecretText::plain(format!("{service}/dripping"));
        let answered = client.send(Request::new(Method::Get, dripping)).await;
        let said = answered.err().map(|error| error.reason().to_owned());
        if said.as_deref() != Some(Policy::DEADLINE_PASSED) {
            return Err(format!("an answer that never ends came to {said:?}"));
        }
        // The service hears of it a little later.
        for _ in 0..100 {
            if dropped(&client, service).await? > before {
                return Ok(());
            }
        }
        Err("a request given up on at its deadline was not aborted".to_owned())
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
        failures.extend(aborted(&service).await.err());
        if suite != CONFORMS {
            failures.insert(0, suite);
        }
        said(failures.into_iter().map(Err::<(), String>))
    }
}
