//! A press of a key, read from its event and answered.

use std::time::Duration;

use js_sys::Reflect;
use lunarlight_shortcuts::{Answer, Modifier, Platform, Press, takes_text};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{Event, EventTarget, KeyboardEvent, Navigator};

use crate::Listener;

/// The keyboard the person is at, by what the browser says it runs on. An
/// iPad says it is a Mac, and its keyboard is one's.
#[must_use]
pub fn platform(navigator: &Navigator) -> Platform {
    Platform::of(&navigator.platform().unwrap_or_default())
}

/// The member `name` of `value`, or nothing where it has none.
pub(crate) fn member(value: &JsValue, name: &str) -> JsValue {
    Reflect::get(value, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// Whether a text is typed where `event` was sent to: the innermost element
/// it names, inside a shadow root where that is open, which `target` alone
/// would name the host of.
fn is_typing(event: &KeyboardEvent) -> bool {
    let innermost = event.composed_path().get(0);
    let text = |name: &str| member(&innermost, name).as_string().unwrap_or_default();
    takes_text(
        &text("tagName"),
        &text("type"),
        member(&innermost, "isContentEditable").is_truthy(),
    )
}

/// Whether `event` tells of a key. A browser that fills a field in for the
/// person sends it a `keydown` that is no `KeyboardEvent` and has no `key`.
pub(crate) fn has_key(event: &Event) -> bool {
    member(event, "key").is_string()
}

/// The press `event` tells of, which [`listen`] reads for its caller. A
/// `keydown` with no `key`, as a browser sends to a field it fills in, is no
/// press, and is passed over there.
#[must_use]
pub fn press(event: &KeyboardEvent) -> Press {
    let held = [
        (Modifier::Control, event.ctrl_key()),
        (Modifier::Alt, event.alt_key()),
        (Modifier::Shift, event.shift_key()),
        (Modifier::Meta, event.meta_key()),
    ];
    held.into_iter()
        .filter(|(_, down)| *down)
        .fold(
            Press::new(&event.key(), &event.code()),
            |press, (modifier, _)| press.holding(modifier),
        )
        .alt_graph(event.get_modifier_state("AltGraph"))
        .typing(is_typing(event))
        .repeated(event.repeat())
        .composing(event.is_composing(), event.key_code())
}

/// The moment of `event` in whole milliseconds, by the page's own clock,
/// which never turns back: what `Shortcuts::press` and `Asking::typed` are
/// handed.
#[must_use]
pub fn moment(event: &Event) -> u64 {
    let since = Duration::try_from_secs_f64(event.time_stamp() / 1_000.0).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// Asks `answer` what each press that reaches `target` comes to, at its
/// moment in milliseconds, and has `act` do what is to be done. A press the
/// answer took is kept from the browser before anything is done.
///
/// A press another listener kept from the browser already is passed over,
/// and so is a `keydown` that tells of no key.
/// The target is the window for the shortcuts of a page.
///
/// # Errors
///
/// What the target threw, where it could not be listened to.
pub fn listen<A>(
    target: &EventTarget,
    mut answer: impl FnMut(&Press, u64) -> Answer<A> + 'static,
    mut act: impl FnMut(A) + 'static,
) -> Result<Listener, JsValue> {
    Listener::new(target, "keydown", move |event: Event| {
        if event.default_prevented() || !has_key(&event) {
            return;
        }
        let answered = answer(&press(event.unchecked_ref()), moment(&event));
        if !matches!(answered, Answer::Passed) {
            event.prevent_default();
        }
        if let Answer::Act(does) = answered {
            act(does);
        }
    })
}
