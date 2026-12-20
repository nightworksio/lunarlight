//! The suite every implementation of the files port passes, as a module
//! for a Worker, which `workerd.rs` runs inside workerd over an R2 bucket,
//! twice, the second time over what the first left.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_files_r2::{R2Files, R2Objects};
    use lunarlight_testkit::conformance::files_conformance;
    use lunarlight_testkit::hosted::{kind_alone, said};
    use wasm_bindgen::prelude::*;

    /// Runs the suite over `bucket` twice, and answers what failed, and
    /// whether the bucket shows more of itself than its kind.
    #[wasm_bindgen]
    pub async fn conformance(bucket: JsValue) -> String {
        let objects = R2Objects::new(bucket);
        let shown = kind_alone(&objects, "R2Objects");
        let files = R2Files::new(objects);
        let first = files_conformance().run(&files).await;
        let again = files_conformance().run(&files).await;
        said([
            first.map_err(|failed| failed.to_string()),
            again.map_err(|failed| failed.to_string()),
            shown,
        ])
    }
}
