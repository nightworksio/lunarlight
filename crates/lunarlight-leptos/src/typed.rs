//! An answer asked for while a person types, whose waiting ends with the
//! part of the page the field is on.

use std::rc::Rc;

use lunarlight_dom::Timer;
use lunarlight_parts::{Asking, Does};
use reactive_graph::owner::{LocalStorage, StoredValue};
use reactive_graph::signal::RwSignal;
use reactive_graph::traits::{SetValue as _, Update as _};
use wasm_bindgen::JsValue;
use web_sys::Window;

/// What a field calls with its text and the moment it was typed, for
/// `asking` to be told and `act` to do what comes of it: at once, and again
/// when the person paused. The wait is dropped where the next text asks for
/// none, and with the current owner, so a field that is emptied or taken away
/// asks nothing.
///
/// An answer is told to the signal itself, by `Asking::answered`.
///
/// # Errors
///
/// What it answers has the window's error, where it could not wait.
pub fn use_asking<A: 'static>(
    window: Window,
    asking: RwSignal<Asking<A>, LocalStorage>,
    act: impl Fn(Does) + 'static,
) -> impl Fn(&str, u64) -> Result<(), JsValue> {
    let act = Rc::new(act);
    let waiting = StoredValue::new_local(None::<Timer>);
    move |text: &str, now_ms: u64| {
        let typed = asking.try_update(|asking| (asking.typed(text, now_ms), asking.due_ms()));
        let Some((does, due_ms)) = typed else {
            return Ok(());
        };
        act(does);
        let Some(due_ms) = due_ms else {
            // Nothing is waited for now, so an earlier wait is given up.
            waiting.set_value(None);
            return Ok(());
        };
        let acting = Rc::clone(&act);
        let timer = Timer::new(&window, due_ms.saturating_sub(now_ms), move || {
            if let Some(does) = asking.try_update(|asking| asking.tick(due_ms)) {
                acting(does);
            }
        })?;
        waiting.set_value(Some(timer));
        Ok(())
    }
}
