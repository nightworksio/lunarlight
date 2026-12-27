//! The app as a library, which starts as its module does.

mod app;

use wasm_bindgen::prelude::*;

/// Starts the page.
#[wasm_bindgen(start)]
pub fn start() {
    app::start();
}
