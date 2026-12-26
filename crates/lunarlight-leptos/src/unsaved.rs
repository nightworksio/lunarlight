//! The guard over a text that is not saved, for as long as a part of the
//! page lives.

use lunarlight_dom::{Listener, ask_before_closing};
use lunarlight_parts::Leaving;
use reactive_graph::owner::{LocalStorage, StoredValue};
use reactive_graph::signal::RwSignal;
use reactive_graph::traits::{SetValue as _, Update as _, WithValue as _};
use wasm_bindgen::JsValue;
use web_sys::Window;

/// What of a page is not saved, as a signal, with the browser asked to ask
/// before the tab closes while anything is.
#[derive(Debug, Clone)]
pub struct Unsaved {
    window: Window,
    leaving: RwSignal<Leaving, LocalStorage>,
    listener: StoredValue<Option<Listener>, LocalStorage>,
}

impl Unsaved {
    /// The signal, to be read: whether anything is not saved.
    #[must_use]
    pub const fn leaving(&self) -> RwSignal<Leaving, LocalStorage> {
        self.leaving
    }

    /// Tells the guard by `tell`, and answers what that did: that a part
    /// changed or was saved, that the person is leaving, or what they
    /// answered. Nothing once the owner is cleaned up.
    ///
    /// # Errors
    ///
    /// What the window threw, where it could not be listened to.
    pub fn tell<T>(&self, tell: impl FnOnce(&mut Leaving) -> T) -> Result<Option<T>, JsValue> {
        let told = self
            .leaving
            .try_update(|leaving| (tell(leaving), leaving.is_unsaved()));
        let Some((told, unsaved)) = told else {
            return Ok(None);
        };
        if self.listener.try_with_value(Option::is_some) != Some(unsaved) {
            let listener = unsaved.then(|| ask_before_closing(&self.window));
            self.listener.set_value(listener.transpose()?);
        }
        Ok(Some(told))
    }
}

/// The guard of a page on `window`, on which all is saved, until the current
/// owner is cleaned up.
#[must_use]
pub fn use_unsaved(window: Window) -> Unsaved {
    Unsaved {
        window,
        leaving: RwSignal::new_local(Leaving::new()),
        listener: StoredValue::new_local(None),
    }
}
