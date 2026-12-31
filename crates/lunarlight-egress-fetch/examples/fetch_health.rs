//! A Worker that asks another service how it is: a module the Worker's
//! JavaScript calls with the service's address.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_http::{Http as _, Method, Request};
    use lunarlight_secret::SecretText;
    use wasm_bindgen::prelude::*;

    /// The status the health page at `url` answers with.
    #[wasm_bindgen]
    pub async fn health(url: String) -> Result<u16, JsError> {
        // `fetch` looks a name up by itself, so only an address the URL
        // spells is judged, and the policy says that this is enough.
        let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let client = lunarlight_egress_fetch::client(policy)
            .map_err(|unkept| JsError::new(&unkept.to_string()))?;
        let asked = Request::new(Method::Get, SecretText::plain(url));
        match client.send(asked).await {
            Ok(answer) => Ok(answer.status),
            Err(refused) => Err(JsError::new(refused.reason())),
        }
    }
}
