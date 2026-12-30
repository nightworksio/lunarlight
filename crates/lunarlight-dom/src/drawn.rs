//! What is done once the browser draws the page next.

use lunarlight_parts::Plan;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::Window;

use crate::page::{Waited, settle};

/// Something done just before the browser draws the page next, unless this
/// is dropped before: by then what a framework was asked to draw is there,
/// as it draws in a promise or at a frame it asked for first.
#[must_use = "dropping it is not doing it"]
#[derive(Debug)]
pub struct Drawn {
    window: Window,
    handle: i32,
    /// Kept for the browser to call.
    _then: Closure<dyn FnMut(f64)>,
}

impl Drawn {
    /// Does `then` once, before the browser draws the page next.
    ///
    /// # Errors
    ///
    /// What the window threw.
    pub fn new(window: &Window, then: impl FnOnce() + 'static) -> Result<Self, JsValue> {
        let then = Closure::once(move |_time: f64| then());
        let handle = window.request_animation_frame(then.as_ref().unchecked_ref())?;
        Ok(Self {
            window: window.clone(),
            handle,
            _then: then,
        })
    }
}

impl Drop for Drawn {
    fn drop(&mut self) {
        // A frame that came already is asked for no more, and a window that
        // throws here draws nothing that could call it.
        let _ = self.window.cancel_animation_frame(self.handle);
    }
}

/// Gives the focus to the first place of `plan` that takes it once what was
/// just drawn is there, before the browser draws the page next: a place the
/// page is drawing is not in it yet as the call that draws it ends.
///
/// The focus moves only where it is still the page's to move, as `waited`
/// tells, and `settled` is told then which place took it, or nothing where
/// none did, which is a fault of the page. A person who went on in the
/// meantime keeps it, and `settled` is not called.
///
/// # Errors
///
/// What the window threw.
pub fn settle_drawn(
    window: &Window,
    plan: Plan,
    waited: Waited,
    settled: impl FnOnce(Option<&str>) + 'static,
) -> Result<Drawn, JsValue> {
    let page = window.clone();
    Drawn::new(window, move || {
        let Some(document) = page.document() else {
            return;
        };
        if waited.is_still_here(&document) {
            settled(settle(&document, &plan));
        }
    })
}
