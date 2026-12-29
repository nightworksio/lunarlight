//! How long a listener and a scope live, in Node, whose `EventTarget` and
//! `Event` are a browser's. Mutation testing runs each mutant against these
//! (`.cargo/mutants-wasm.toml`).

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lunarlight_leptos::{Acted, use_asking, use_scope, use_shortcuts, use_unsaved};
use lunarlight_parts::{Asking, Leave, Way};
use lunarlight_shortcuts::{Keys, Platform, Scope, Shortcut, Shortcuts};
use reactive_graph::owner::{LocalStorage, Owner};
use reactive_graph::signal::RwSignal;
use reactive_graph::traits::{Dispose as _, GetUntracked as _, Update as _};
use wasm_bindgen::JsCast as _;
use wasm_bindgen_test::wasm_bindgen_test;
use web_sys::{Event, EventTarget, Window};

type List = RwSignal<Shortcuts<&'static str, &'static str>, LocalStorage>;

/// A page with a dialog, each with a shortcut that does its own name.
fn list() -> List {
    let shortcut = |name, key| Shortcut::new(name, name, name, Keys::read(key).unwrap());
    let list = Shortcuts::new(
        Platform::Other,
        1_000,
        vec![Scope::over("page"), Scope::alone("dialog")],
        vec![shortcut("page", "F13"), shortcut("dialog", "F14")],
    );
    RwSignal::new_local(list.unwrap())
}

/// Presses `key` on `target`, and answers whether it was kept from the
/// browser.
fn press(target: &EventTarget, key: &str) -> bool {
    down(target, key, false)
}

/// Tells `target` that `key` is down, `again` where it was already, and
/// answers whether it was kept from the browser.
fn down(target: &EventTarget, key: &str, again: bool) -> bool {
    let source = format!(
        "Object.defineProperties(new Event('keydown', {{ cancelable: true }}), {{
            key: {{ value: '{key}' }}, code: {{ value: '{key}' }}, keyCode: {{ value: 0 }},
            ctrlKey: {{ value: false }}, altKey: {{ value: false }},
            shiftKey: {{ value: false }}, metaKey: {{ value: false }},
            repeat: {{ value: {again} }}, isComposing: {{ value: false }},
            getModifierState: {{ value: () => false }},
        }})"
    );
    let event: Event = js_sys::eval(&source).unwrap().unchecked_into();
    target.dispatch_event(&event).unwrap();
    event.default_prevented()
}

fn target() -> EventTarget {
    js_sys::eval("new EventTarget()").unwrap().unchecked_into()
}

#[wasm_bindgen_test]
fn presses_are_answered_for_as_long_as_the_owner_lives() {
    let page = target();
    let done = Rc::new(RefCell::new(Vec::new()));
    let doing = Rc::clone(&done);
    let outer = Owner::new();
    let part = outer.with(|| {
        let list = list();
        let part = Owner::new();
        part.with(|| {
            use_shortcuts(&page, list, move |does| doing.borrow_mut().push(does)).unwrap();
        });
        part
    });
    assert!(press(&page, "F13"));
    assert!(!press(&page, "F14"));
    assert_eq!(*done.borrow(), ["page"]);
    part.cleanup();
    assert!(!press(&page, "F13"));
    assert_eq!(done.borrow().len(), 1);
}

#[wasm_bindgen_test]
fn a_shortcut_that_is_declined_is_the_browser_s() {
    let page = target();
    let declines = Rc::new(Cell::new(true));
    let asked = Rc::new(Cell::new(0));
    let (declining, asking) = (Rc::clone(&declines), Rc::clone(&asked));
    let owner = Owner::new();
    let list = owner.with(|| {
        let list = list();
        use_shortcuts(&page, list, move |_| {
            asking.set(asking.get() + 1);
            // The list is let go of while it is acted on.
            list.update(|list| {
                list.turn(&"dialog", true);
            });
            if declining.get() {
                Acted::Declined
            } else {
                Acted::Done
            }
        })
        .unwrap();
        list
    });
    assert!(!down(&page, "F13", false));
    assert!(!down(&page, "F13", true));
    assert_eq!(asked.get(), 1);
    declines.set(false);
    assert!(down(&page, "F13", false));
    assert!(down(&page, "F13", true));
    assert_eq!(asked.get(), 2);
    assert!(!press(&page, "F15"));
    list.dispose();
    assert!(!press(&page, "F13"));
    owner.cleanup();
}

#[wasm_bindgen_test]
fn a_sequence_is_kept_from_the_browser_as_it_begins() {
    let page = target();
    let owner = Owner::new();
    let done = Rc::new(Cell::new(0));
    let doing = Rc::clone(&done);
    owner.with(|| {
        let list = Shortcuts::new(
            Platform::Other,
            u64::MAX,
            vec![Scope::over("page")],
            vec![Shortcut::new(
                "both",
                "",
                "page",
                Keys::read("F13 F14").unwrap(),
            )],
        );
        let list = RwSignal::new_local(list.unwrap());
        use_shortcuts(&page, list, move |_| doing.set(doing.get() + 1)).unwrap();
    });
    assert!(press(&page, "F13"));
    assert_eq!(done.get(), 0);
    assert!(press(&page, "F14"));
    assert_eq!(done.get(), 1);
}

#[wasm_bindgen_test]
fn a_scope_is_open_for_as_long_as_its_owner_lives() {
    let page = target();
    let outer = Owner::new();
    let (list, dialog) = outer.with(|| {
        let list = list();
        use_shortcuts(&page, list, |_| {}).unwrap();
        (list, Owner::new())
    });
    dialog.with(|| use_scope(list, "dialog"));
    assert!(press(&page, "F14"));
    assert!(!press(&page, "F13"));
    dialog.cleanup();
    assert!(!press(&page, "F14"));
    assert!(press(&page, "F13"));
    // Two that hold it have it open until both are gone, whichever is first.
    for first in [0, 1] {
        let parts = outer.with(|| [Owner::new(), Owner::new()]);
        for part in &parts {
            part.with(|| use_scope(list, "dialog"));
        }
        parts[first].cleanup();
        assert!(press(&page, "F14"));
        parts[1 - first].cleanup();
        assert!(!press(&page, "F14"));
    }
    // A list that is gone answers no press.
    list.dispose();
    assert!(!press(&page, "F13"));
}

/// A window that calls what waits by a `later` event, and keeps how long it
/// was asked to wait in `after`.
fn window() -> Window {
    let source = "Object.assign(new EventTarget(), {
        waiting: [],
        setTimeout(then, after) {
            this.after = after;
            const wait = () => then();
            this.addEventListener('later', wait, { once: true });
            return this.waiting.push(wait);
        },
        clearTimeout(handle) {
            this.removeEventListener('later', this.waiting[handle - 1]);
        },
    })";
    js_sys::eval(source).unwrap().unchecked_into()
}

/// Sends the event `name` to `target`, and answers whether it was kept from
/// the browser.
fn send(target: &EventTarget, name: &str) -> bool {
    let source = format!("new Event('{name}', {{ cancelable: true }})");
    let event: Event = js_sys::eval(&source).unwrap().unchecked_into();
    target.dispatch_event(&event).unwrap();
    event.default_prevented()
}

#[wasm_bindgen_test]
fn a_question_is_asked_after_a_pause_and_not_once_the_field_is_gone() {
    let page = window();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let asking_now = Rc::clone(&asked);
    let outer = Owner::new();
    let asking = outer.with(|| RwSignal::new_local(Asking::<bool>::new(300)));
    let field = outer.with(Owner::new);
    let typed = field.with(|| {
        use_asking(page.clone(), asking, move |does| {
            let question = does.asks.map(|(number, text)| format!("{number} {text}"));
            asking_now.borrow_mut().push((does.drops, question));
        })
    });
    typed("a", 1_000).unwrap();
    let after = js_sys::Reflect::get(&page, &"after".into()).unwrap();
    assert_eq!(
        after.as_f64().map(|after| after.to_string()).unwrap(),
        "300"
    );
    send(&page, "later");
    typed("ab", 2_000).unwrap();
    assert_eq!(
        *asked.borrow(),
        [
            (None, None),
            (None, Some("1 a".to_owned())),
            (Some(1), None)
        ]
    );
    // Once it is answered the same text waits for nothing.
    send(&page, "later");
    asking.update(|asking| {
        asking.answered(2, true);
    });
    typed("ab", 3_000).unwrap();
    assert_eq!(asked.borrow().len(), 5);
    typed("abc", 4_000).unwrap();
    field.cleanup();
    send(&page, "later");
    assert_eq!(asked.borrow().len(), 6);
    asking.dispose();
    typed("abcd", 5_000).unwrap();
    assert_eq!(asked.borrow().len(), 6);
}

#[wasm_bindgen_test]
fn a_wait_given_up_on_leaves_no_timer_behind() {
    let page = window();
    let acted = Rc::new(RefCell::new(Vec::new()));
    let acting = Rc::clone(&acted);
    let owner = Owner::new();
    let asking = owner.with(|| RwSignal::new_local(Asking::<bool>::new(300)));
    let typed = owner.with(|| {
        use_asking(page.clone(), asking, move |does| {
            acting.borrow_mut().push((does.drops, does.asks));
        })
    });
    typed("a", 1_000).unwrap();
    // Asked at once, so the same text waits for nothing more.
    asking.update(|asking| {
        asking.again(1_100);
    });
    typed("a", 1_200).unwrap();
    let before = acted.borrow().len();
    send(&page, "later");
    assert_eq!(
        acted.borrow().len(),
        before,
        "the first wait's timer is gone"
    );
}

#[wasm_bindgen_test]
fn the_browser_asks_while_something_is_not_saved() {
    let page = window();
    let part = Owner::new();
    let unsaved = part.with(|| use_unsaved(page.clone()));
    let closes = || send(&page, "beforeunload");
    assert!(!closes());
    unsaved.tell(|leaving| leaving.changed("body")).unwrap();
    assert!(closes());
    assert!(unsaved.leaving().get_untracked().is_unsaved());
    let leave = unsaved.tell(|leaving| leaving.leave(Way::Close)).unwrap();
    assert_eq!(leave, Some(Leave::Browser));
    unsaved.tell(|leaving| leaving.saved("body")).unwrap();
    assert!(!closes());
    unsaved.tell(|leaving| leaving.changed("body")).unwrap();
    part.cleanup();
    assert!(!closes());
    let told = unsaved.tell(|leaving| leaving.changed("body")).unwrap();
    assert_eq!(told, None);
}
