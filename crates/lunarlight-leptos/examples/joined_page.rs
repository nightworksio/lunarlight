//! A shortcut held by the signals of Leptos, for a browser:
//! `.github/scripts/page.sh` builds it beside the example page of
//! `lunarlight-dom`, whose tests call it there.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod joined {
    use js_sys::Function;
    use lunarlight_leptos::{Acted, use_shortcuts};
    use lunarlight_shortcuts::{Error, Keys, Platform, Scope, Shortcut, Shortcuts};
    use reactive_graph::owner::Owner;
    use reactive_graph::signal::RwSignal;
    use wasm_bindgen::prelude::*;

    /// The list of the one shortcut `keys`.
    fn listed(keys: &str) -> Result<Shortcuts<(), ()>, Error> {
        let shortcut = Shortcut::new((), "", (), Keys::read(keys)?).takes_over();
        let scopes = vec![Scope::over(())];
        Shortcuts::new(Platform::Other, 1_000, scopes, vec![shortcut])
    }

    /// Calls `act` as `keys` are pressed, for as long as the page is there.
    /// Where it answers false the shortcut is declined.
    ///
    /// # Errors
    ///
    /// What is wrong with `keys`, or what the browser threw.
    #[wasm_bindgen]
    pub fn shortcut(keys: &str, act: Function) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("there is no window")?;
        let list = listed(keys).map_err(|error| JsValue::from(error.to_string()))?;
        let owner = Owner::new();
        owner.with(|| {
            use_shortcuts(&window, RwSignal::new_local(list), move |()| {
                let done = act.call0(&JsValue::UNDEFINED);
                if done.is_ok_and(|done| done.is_truthy()) {
                    Acted::Done
                } else {
                    Acted::Declined
                }
            })
        })?;
        // An owner that is dropped is cleaned up, and the listener with it.
        Box::leak(Box::new(owner));
        Ok(())
    }
}
