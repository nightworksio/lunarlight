//! The shortcuts of a page, for as long as a part of it lives.

use lunarlight_dom::listen;
use lunarlight_shortcuts::{Answer, Shortcuts};
use reactive_graph::owner::{LocalStorage, on_cleanup};
use reactive_graph::signal::RwSignal;
use reactive_graph::traits::{Update as _, UpdateUntracked as _};
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use web_sys::EventTarget;

/// Answers each press that reaches `target` by the list in `shortcuts`, and
/// has `act` do what is to be done, until the current owner is cleaned up.
/// Where there is no owner it ends at once.
///
/// A press changes only which sequence is under way, so what reads the list
/// is not told of one.
///
/// # Errors
///
/// What the target threw, where it could not be listened to.
pub fn use_shortcuts<A, S>(
    target: &EventTarget,
    shortcuts: RwSignal<Shortcuts<A, S>, LocalStorage>,
    act: impl FnMut(A) + 'static,
) -> Result<(), JsValue>
where
    A: Clone + PartialEq + 'static,
    S: Clone + PartialEq + 'static,
{
    let listener = listen(
        target,
        move |press, now_ms| {
            shortcuts
                .try_update_untracked(|list| list.press(press, now_ms))
                .unwrap_or(Answer::Passed)
        },
        act,
    )?;
    let listener = SendWrapper::new(listener);
    on_cleanup(move || drop(listener));
    Ok(())
}

/// Holds `scope` of `shortcuts` open, over those that are open, until the
/// current owner is cleaned up. Any number of parts may hold one: it closes
/// with the last of them.
pub fn use_scope<A, S>(shortcuts: RwSignal<Shortcuts<A, S>, LocalStorage>, scope: S)
where
    A: Clone + PartialEq + 'static,
    S: Clone + PartialEq + 'static,
{
    shortcuts.maybe_update(|list| list.open(&scope));
    let held = SendWrapper::new((shortcuts, scope));
    on_cleanup(move || {
        let (shortcuts, scope) = held.take();
        shortcuts.maybe_update(|list| list.close(&scope));
    });
}
