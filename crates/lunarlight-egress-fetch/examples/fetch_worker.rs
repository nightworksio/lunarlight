//! The suite of every host that connects by itself, as a module for a Worker,
//! which `workerd.rs` runs inside workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use wasm_bindgen::prelude::*;

    /// Runs the suite against `service`, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(service: String) -> String {
        // workerd reads a header's bytes as UTF-8, where Fetch reads
        // each as a character of its own.
        let reads = lunarlight_testkit::hosted::HeaderBytes::Utf8;
        lunarlight_testkit::hosted::egress_conformance(
            lunarlight_egress_fetch::client,
            &service,
            reads,
        )
        .await
    }
}
