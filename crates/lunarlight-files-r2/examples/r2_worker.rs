//! The suite every implementation of the files port passes, as a module
//! for a Worker, which `workerd.rs` runs inside workerd over an R2 bucket,
//! twice, the second time over what the first left.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_files_r2::{R2Files, R2Objects};
    use lunarlight_testkit::conformance::files_conformance;
    use lunarlight_testkit::hosted::said;
    use wasm_bindgen::prelude::*;

    /// Runs the suite over `bucket` twice, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(bucket: JsValue) -> String {
        let files = R2Files::new(R2Objects::new(bucket));
        let first = files_conformance().run(&files).await;
        let again = files_conformance().run(&files).await;
        said([first, again])
    }
}

