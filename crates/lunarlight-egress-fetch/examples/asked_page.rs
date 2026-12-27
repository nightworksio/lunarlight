//! What a page asks of the server it came from, for a browser:
//! `.github/scripts/page.sh` builds it beside the example page of
//! `lunarlight-dom`, whose tests call it there.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod asked {
    use lunarlight_egress::Timeout;
    use lunarlight_egress_fetch::{page, page_origin};
    use lunarlight_http::{Http as _, Method, Request};
    use lunarlight_secret::SecretText;
    use wasm_bindgen::prelude::*;

    /// The status `path` of the page's own server answers with, or why
    /// nothing answered.
    #[wasm_bindgen]
    pub async fn asked(path: String) -> String {
        let origin = page_origin().unwrap_or_default();
        let url = SecretText::plain(format!("{origin}{path}"));
        let client = page(Timeout::seconds::<30>(), Timeout::seconds::<30>());
        match client.send(Request::new(Method::Get, url)).await {
            Ok(answer) => answer.status.to_string(),
            Err(error) => error.reason().to_owned(),
        }
    }
}
