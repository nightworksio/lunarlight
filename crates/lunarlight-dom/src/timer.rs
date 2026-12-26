//! A wait that ends with the value that holds it.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::Window;

/// Something done after a time, unless this is dropped before: the pause
/// after which a text that is typed is asked about.
#[must_use = "dropping it is not doing it"]
#[derive(Debug)]
pub struct Timer {
    window: Window,
    handle: i32,
    /// Kept for the browser to call.
    _then: Closure<dyn FnMut()>,
}

impl Timer {
    /// Does `then` once `after_ms` milliseconds are over.
    ///
    /// # Errors
    ///
    /// What the window threw.
    pub fn new(
        window: &Window,
        after_ms: u64,
        then: impl FnOnce() + 'static,
    ) -> Result<Self, JsValue> {
        let then = Closure::once(then);
        let after = i32::try_from(after_ms).unwrap_or(i32::MAX);
        let handle = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            then.as_ref().unchecked_ref(),
            after,
        )?;
        Ok(Self {
            window: window.clone(),
            handle,
            _then: then,
        })
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.window.clear_timeout_with_handle(self.handle);
    }
}
