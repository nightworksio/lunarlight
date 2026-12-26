//! A listener that ends with the value that holds it.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{Event, EventTarget};

/// What listens to one kind of event on a target, until it is dropped. A
/// part of a page that is taken away drops it, and nothing is left behind
/// that still answers.
#[must_use = "it listens until it is dropped"]
#[derive(Debug)]
pub struct Listener {
    target: EventTarget,
    name: &'static str,
    heard: Closure<dyn FnMut(Event)>,
}

impl Listener {
    /// Calls `heard` for each event `name` that reaches `target`.
    ///
    /// # Errors
    ///
    /// What the target threw, where it could not be listened to.
    pub fn new(
        target: &EventTarget,
        name: &'static str,
        heard: impl FnMut(Event) + 'static,
    ) -> Result<Self, JsValue> {
        let heard = Closure::<dyn FnMut(Event)>::new(heard);
        target.add_event_listener_with_callback(name, heard.as_ref().unchecked_ref())?;
        Ok(Self {
            target: target.clone(),
            name,
            heard,
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // A target that throws here has let go of its listeners already.
        let _ = self
            .target
            .remove_event_listener_with_callback(self.name, self.heard.as_ref().unchecked_ref());
    }
}
