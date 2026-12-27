//! The shortcuts of a page, for as long as a part of it lives.

use lunarlight_dom::listen;
use lunarlight_shortcuts::{Answer, Press, Shortcuts};
use reactive_graph::owner::{LocalStorage, on_cleanup};
use reactive_graph::signal::RwSignal;
use reactive_graph::traits::{Update as _, UpdateUntracked as _};
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use web_sys::EventTarget;

/// What became of a shortcut that a page was to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Acted {
    /// It was done, and the browser does not act on its key. An `act` that
    /// answers nothing did it.
    Done,
    /// The page has nothing to do for it at this moment, as for a step past
    /// the end of a list, so the browser does with the key what it does.
    Declined,
}

impl From<()> for Acted {
    fn from((): ()) -> Self {
        Self::Done
    }
}

/// Answers each press that reaches `target` by the list in `shortcuts`, and
/// has `act` do what is to be done, until the current owner is cleaned up.
/// Where there is no owner it ends at once.
///
/// The browser is kept from a key once `act` answered that it was done, and
/// has one it [declined](Acted::Declined) for as long as it is held down.
///
/// A press changes only which sequence is under way, so what reads the list
/// is not told of one.
///
/// # Errors
///
/// What the target threw, where it could not be listened to.
pub fn use_shortcuts<A, S, R>(
    target: &EventTarget,
    shortcuts: RwSignal<Shortcuts<A, S>, LocalStorage>,
    mut act: impl FnMut(A) -> R + 'static,
) -> Result<(), JsValue>
where
    A: Clone + PartialEq + 'static,
    S: Clone + PartialEq + 'static,
    R: Into<Acted>,
{
    // What is done may open a scope or turn a shortcut off, so the list is
    // let go of before it.
    let answer = move |press: &Press, now_ms| {
        let answered = shortcuts.try_update_untracked(|list| list.press(press, now_ms));
        let does = match answered {
            Some(Answer::Act(does)) => does,
            Some(Answer::Kept | Answer::Begun) => return Answer::Kept,
            Some(Answer::Passed) | None => return Answer::Passed,
        };
        match act(does).into() {
            Acted::Done => Answer::Kept,
            Acted::Declined => {
                let _ = shortcuts.try_update_untracked(Shortcuts::decline);
                Answer::Passed
            }
        }
    };
    // Nothing is left to be done once the press was answered.
    let listener = listen(target, answer, |(): ()| {})?;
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
