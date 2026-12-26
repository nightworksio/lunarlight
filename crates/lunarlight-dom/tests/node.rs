//! What the crate reads from a page and does to one, in Node, whose
//! `EventTarget` and `Event` are a browser's, over the elements of
//! `page.js`. Mutation testing runs each mutant against these
//! (`.cargo/mutants-wasm.toml`).
//!
//! What only a browser shows is not here: which keys it hands to a page,
//! where the focus is drawn, and what a screen reader says. The page in
//! `examples/` is for a person to try those with.

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Function, Object, Reflect};
use lunarlight_dom::{Listener, listen, platform, press};
use lunarlight_shortcuts::{Answer, Modifier, Platform, Press};
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_test::wasm_bindgen_test;
use web_sys::{Event, EventTarget, KeyboardEvent};

/// The object `members` names, each as its name and its value.
fn object(members: &[(&str, JsValue)]) -> JsValue {
    let object = Object::new();
    for (name, value) in members {
        Reflect::set(&object, &(*name).into(), value).unwrap();
    }
    object.into()
}

/// What the function `name` of `page.js` makes of `members`.
fn made(name: &str, members: &[(&str, JsValue)]) -> JsValue {
    let page = js_sys::eval(include_str!("page.js")).unwrap();
    let make: Function = Reflect::get(&page, &name.into()).unwrap().unchecked_into();
    make.call1(&page, &object(members)).unwrap()
}

fn element(members: &[(&str, JsValue)]) -> EventTarget {
    made("element", members).unchecked_into()
}

fn keydown(members: &[(&str, JsValue)]) -> KeyboardEvent {
    made("keydown", members).unchecked_into()
}

/// A press of `key` at `at` milliseconds.
fn pressed(key: &str, at: f64) -> KeyboardEvent {
    keydown(&[("key", key.into()), ("code", key.into()), ("at", at.into())])
}

/// The press read from `event`, where it is sent to `target`.
fn sent(target: &EventTarget, event: &KeyboardEvent) -> Press {
    let read = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&read);
    let listener = Listener::new(target, "keydown", move |event: Event| {
        *kept.borrow_mut() = Some(press(event.unchecked_ref()));
    });
    target.dispatch_event(event).unwrap();
    drop(listener);
    read.take().unwrap()
}

#[wasm_bindgen_test]
fn a_press_is_read_with_all_an_event_holds() {
    let page = element(&[]);
    assert_eq!(
        sent(&page, &pressed("Escape", 0.0)),
        Press::new("Escape", "Escape")
    );
    for (name, modifier) in [
        ("ctrlKey", Modifier::Control),
        ("altKey", Modifier::Alt),
        ("shiftKey", Modifier::Shift),
        ("metaKey", Modifier::Meta),
    ] {
        let event = keydown(&[
            ("key", "k".into()),
            ("code", "KeyK".into()),
            (name, true.into()),
        ]);
        let expected = Press::new("k", "KeyK").holding(modifier);
        assert_eq!(sent(&page, &event), expected, "{name}");
    }
    let plain = || Press::new("", "");
    for (name, value, expected) in [
        ("altGraph", JsValue::TRUE, plain().alt_graph(true)),
        ("repeat", JsValue::TRUE, plain().repeated(true)),
        ("isComposing", JsValue::TRUE, plain().composing(true, 0)),
        ("keyCode", 229.into(), plain().composing(false, 229)),
    ] {
        assert_eq!(sent(&page, &keydown(&[(name, value)])), expected, "{name}");
    }
}

#[wasm_bindgen_test]
fn a_text_is_typed_where_the_event_was_sent() {
    let typing = |members: &[(&str, JsValue)]| {
        let read = sent(&element(members), &pressed("k", 0.0));
        read == Press::new("k", "k").typing(true)
    };
    assert!(typing(&[
        ("tagName", "INPUT".into()),
        ("type", "text".into())
    ]));
    assert!(!typing(&[
        ("tagName", "INPUT".into()),
        ("type", "checkbox".into())
    ]));
    assert!(typing(&[("tagName", "TEXTAREA".into())]));
    assert!(typing(&[
        ("tagName", "DIV".into()),
        ("isContentEditable", true.into())
    ]));
    assert!(!typing(&[
        ("tagName", "DIV".into()),
        ("isContentEditable", false.into())
    ]));
    assert!(!typing(&[]));
}

#[wasm_bindgen_test]
fn a_press_is_kept_from_the_browser_where_it_was_taken() {
    let page = element(&[]);
    let asked = Rc::new(RefCell::new(Vec::new()));
    let done = Rc::new(RefCell::new(Vec::new()));
    let (asking, doing) = (Rc::clone(&asked), Rc::clone(&done));
    let listener = listen(
        &page,
        move |press, now_ms| {
            asking.borrow_mut().push(now_ms);
            [
                ("a", Answer::Act("done")),
                ("b", Answer::Begun),
                ("k", Answer::Kept),
            ]
            .into_iter()
            .find(|(key, _)| *press == Press::new(key, key))
            .map_or(Answer::Passed, |(_, answer)| answer)
        },
        move |does| doing.borrow_mut().push(does),
    )
    .unwrap();
    let taken = |key: &str, at: f64| {
        let event = pressed(key, at);
        page.dispatch_event(&event).unwrap();
        event.default_prevented()
    };
    assert!(taken("a", 1_500.75));
    assert!(taken("b", 1_501.0));
    assert!(taken("k", 1_502.0));
    assert!(!taken("z", 1_503.0));
    assert_eq!(*asked.borrow(), [1_500, 1_501, 1_502, 1_503]);
    assert_eq!(*done.borrow(), ["done"]);

    // One that another listener took is that listener's.
    let used = pressed("a", 1_504.0);
    used.prevent_default();
    page.dispatch_event(&used).unwrap();
    assert_eq!(asked.borrow().len(), 4);

    // One a browser sends to a field it fills in is no press.
    let filled: Event = js_sys::eval("new Event('keydown')")
        .unwrap()
        .unchecked_into();
    page.dispatch_event(&filled).unwrap();
    assert_eq!(asked.borrow().len(), 4);

    // Nothing answers once it is dropped.
    drop(listener);
    assert!(!taken("a", 1_505.0));
    assert_eq!(asked.borrow().len(), 4);
}

#[wasm_bindgen_test]
fn the_platform_is_what_the_browser_runs_on() {
    let on = |name: JsValue| platform(object(&[("platform", name)]).unchecked_ref());
    assert_eq!(on("MacIntel".into()), Platform::Apple);
    assert_eq!(on("Win32".into()), Platform::Other);
}
