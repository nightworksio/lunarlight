//! The suite of every host that connects by itself, as a module for a Worker,
//! which `workerd.rs` runs inside workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
#[path = "../../lunarlight-egress/tests/hosted/suite.rs"]
mod suite;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use wasm_bindgen::prelude::*;

    /// Runs the suite against `service`, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(service: String) -> String {
        crate::suite::conformance(lunarlight_egress_fetch::client, &service).await
    }
}
