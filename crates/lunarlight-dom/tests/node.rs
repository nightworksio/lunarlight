//! What the crate reads from a page and does to one, in Node, whose
//! `EventTarget` and `Event` are a browser's, over the elements of
//! `page.js`. Mutation testing runs each mutant against these
//! (`.cargo/mutants-wasm.toml`).
//!
//! What only a browser shows is not here: which keys it hands to a page,
//! where Tab goes and whether the focus is seen. `.github/scripts/page.sh`
//! asks those of a browser, over the page in `examples/`.

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Function, Object, Reflect};
use lunarlight_dom::{
    Length, Listener, NotCopied, Timer, Waited, ask_before_closing, closed, copy, direction, dress,
    forget, height, keep, kept, language_in, languages, listen, mark_of, mark_value, moment_in,
    names, open, platform, press, pressed, push, replace, say, scroll, select, settle,
    settle_drawn, stay, storage, view,
};
use lunarlight_parts::{
    Area, Attribute, Dialog, Direction, Key, List, Mark, Name, Notices, Plan, Pressed, Role, Shelf,
    Uncopied, Unkept, View,
};
use lunarlight_shortcuts::{Answer, Input, Modifier, Platform, Press};
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_test::wasm_bindgen_test;
use web_sys::{
    Document, Element, Event, EventTarget, History, HtmlElement, KeyboardEvent, Navigator, Storage,
    Window,
};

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
fn keyed(key: &str, at: f64) -> KeyboardEvent {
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
        sent(&page, &keyed("Escape", 0.0)),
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
    let into = |members: &[(&str, JsValue)], input| {
        let read = sent(&element(members), &keyed("k", 0.0));
        read == Press::new("k", "k").typing(Some(input))
    };
    let typing = |members: &[(&str, JsValue)]| into(members, Input::Text);
    assert!(into(&[("tagName", "SELECT".into())], Input::Select));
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
fn a_listener_that_is_dropped_is_taken_from_its_target() {
    let source = "(function (name) { this.gone = name; })";
    let page = element(&[("removeEventListener", js_sys::eval(source).unwrap())]);
    let listener = Listener::new(&page, "keydown", |_| {}).unwrap();
    assert!(!Reflect::has(&page, &"gone".into()).unwrap());
    drop(listener);
    assert_eq!(of(&page, "gone").as_string().as_deref(), Some("keydown"));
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
        let event = keyed(key, at);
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
    let used = keyed("a", 1_504.0);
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

/// A window over the elements `ids`, as `page.js` describes them, shown in
/// `style`.
fn window(ids: &str, style: &str) -> Window {
    made("window", &[("ids", ids.into()), ("style", style.into())]).unchecked_into()
}

/// The member `name` of `value`.
fn of(value: &JsValue, name: &str) -> JsValue {
    Reflect::get(value, &name.into()).unwrap()
}

/// What was done to `window`, a line each.
fn done(window: &Window) -> String {
    let done: js_sys::Array = of(window, "done").unchecked_into();
    done.join("\n").into()
}

fn document(window: &Window) -> Document {
    of(window, "document").unchecked_into()
}

fn found(window: &Window, id: &str) -> Element {
    document(window).get_element_by_id(id).unwrap()
}

#[wasm_bindgen_test]
fn an_element_is_given_attributes_and_loses_others() {
    let window = window("row", "ltr");
    let row = found(&window, "row");
    let give = |name, value: Option<&str>| {
        let value = value.map(str::to_owned);
        dress(&row, &[Attribute { name, value }]).unwrap();
    };
    let has = |name: &str| of(&of(&row, "attributes"), name).as_string();
    give("tabindex", Some("0"));
    give("hidden", Some(""));
    assert_eq!(has("tabindex").as_deref(), Some("0"));
    assert_eq!(has("hidden").as_deref(), Some(""));
    give("hidden", None);
    assert_eq!(has("hidden"), None);
    assert_eq!(has("tabindex").as_deref(), Some("0"));
}

#[wasm_bindgen_test]
fn a_part_answers_a_key_that_is_pressed_alone_or_with_shift() {
    let down = |name: &str, value: JsValue| {
        pressed(&keydown(&[("key", "ArrowDown".into()), (name, value)]))
    };
    let key = Key::Down;
    let pressed_with = |shift| Some(Pressed { key, shift });
    assert_eq!(down("repeat", true.into()), pressed_with(false));
    assert_eq!(down("shiftKey", true.into()), pressed_with(true));
    for name in ["ctrlKey", "altKey", "metaKey", "isComposing"] {
        assert_eq!(down(name, true.into()), None, "{name}");
    }
    assert_eq!(down("keyCode", 229.into()), None);
    assert_eq!(pressed(&keydown(&[("key", "k".into())])), None);
    let filled = js_sys::eval("new Event('keydown')").unwrap();
    assert_eq!(pressed(filled.unchecked_ref()), None);
}

#[wasm_bindgen_test]
fn a_part_is_shown_in_the_direction_its_style_says() {
    for (style, expected) in [
        ("rtl", Direction::Rtl),
        ("ltr", Direction::Ltr),
        ("", Direction::Ltr),
    ] {
        let window = window("row", style);
        assert_eq!(direction(&window, &found(&window, "row")), expected);
    }
}

#[wasm_bindgen_test]
fn a_list_is_measured_and_scrolled_in_pixels() {
    let scroller: Element = object(&[
        ("scrollTop", 40.into()),
        ("clientHeight", 600.into()),
        ("offsetHeight", 21.into()),
    ])
    .unchecked_into();
    let seen = View {
        top: 40,
        height: 600,
        beyond: 100,
    };
    assert_eq!(view(&scroller, 100), seen);
    assert_eq!(height(scroller.unchecked_ref()), 21);
    scroll(&scroller, 90);
    assert_eq!(view(&scroller, 100).top, 90);
    scroll(&scroller, u64::MAX);
    assert_eq!(view(&scroller, 100).top, 2_147_483_647);
    // Pulled past its start.
    let pulled: Element =
        object(&[("scrollTop", (-5).into()), ("clientHeight", 0.into())]).unchecked_into();
    assert_eq!(view(&pulled, 0).top, 0);
}

#[wasm_bindgen_test]
fn where_a_person_was_in_a_list_is_kept_as_a_value() {
    let mark = Mark {
        active: Some("b".to_owned()),
        at: 9,
        first: 1,
        into: 4,
        rows: vec![("a".to_owned(), 20), ("b".to_owned(), 30)],
    };
    let written = |mark: &Mark| {
        let value = mark_value(mark).unwrap();
        assert_eq!(mark_of(&value).as_ref(), Some(mark));
        String::from(js_sys::JSON::stringify(&value).unwrap())
    };
    let text = r#"{"active":"b","at":9,"first":1,"into":4,"rows":[{"key":"a","height":20},{"key":"b","height":30}]}"#;
    assert_eq!(written(&mark), text);
    let read = |text: &str| mark_of(&js_sys::JSON::parse(text).unwrap());
    assert_eq!(read(text), Some(mark));
    let none = Mark {
        active: None,
        at: 0,
        first: 0,
        into: 0,
        rows: Vec::new(),
    };
    let empty = r#"{"at":0,"first":0,"into":0,"rows":[]}"#;
    assert_eq!(written(&none), empty);
    assert_eq!(read(empty), Some(none));
}

#[wasm_bindgen_test]
fn what_is_no_mark_is_not_read_as_one() {
    let read = |text: &str| mark_of(&js_sys::JSON::parse(text).unwrap());
    for text in [
        "null",
        "7",
        "{}",
        r#"{"at":0,"first":0,"into":0,"rows":"ab"}"#,
        r#"{"active":7,"at":0,"first":0,"into":0,"rows":[]}"#,
        r#"{"active":null,"at":0,"first":0,"into":0,"rows":[]}"#,
        r#"{"first":0,"into":0,"rows":[]}"#,
        r#"{"at":0,"first":1.5,"into":0,"rows":[]}"#,
        r#"{"at":0,"first":0,"into":-1,"rows":[]}"#,
        r#"{"at":0,"first":0,"into":0,"rows":[7]}"#,
        r#"{"at":0,"first":0,"into":0,"rows":[{"key":"a"}]}"#,
        r#"{"at":0,"first":0,"into":0,"rows":[{"key":1,"height":2}]}"#,
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[wasm_bindgen_test]
fn the_focus_goes_to_the_first_place_that_takes_it() {
    let window = window("!disabled toolbar main", "ltr");
    let page = document(&window);
    let plan = Plan::new("main").or("gone").or("disabled").or("toolbar");
    assert_eq!(settle(&page, &plan), Some("toolbar"));
    assert_eq!(done(&window), "focus disabled\nfocus toolbar");
    let nowhere = Plan::new("gone");
    assert_eq!(settle(&page, &nowhere), None);
}

#[wasm_bindgen_test]
fn a_list_has_one_stop_and_a_neighbour_takes_the_focus_of_a_row_that_is_gone() {
    let window = window("l-a l-b l-c main", "ltr");
    let page = document(&window);
    let rows = |text: &str| text.chars().map(String::from).collect::<Vec<_>>();
    let mut list = List::new("l", Role::Listbox, rows("abc"), 10).unwrap();
    let stops = |list: &List| {
        let mut stops = Vec::new();
        for key in list.keys() {
            let row = found(&window, &format!("l-{key}"));
            dress(&row, &list.row(key).unwrap()).unwrap();
            if of(&of(&row, "attributes"), "tabindex")
                .as_string()
                .as_deref()
                == Some("0")
            {
                stops.push(key.clone());
            }
        }
        stops.join(" ")
    };
    assert_eq!(stops(&list), "a");
    list.go("b");
    assert_eq!(stops(&list), "b");
    let moved = list.change(rows("ac"), 0).unwrap().moved.unwrap();
    assert_eq!(stops(&list), "c");
    let plan = Plan::new("main").or(&moved.id);
    assert_eq!(settle(&page, &plan), Some("l-c"));
    assert_eq!(done(&window), "focus l-c");
}

#[wasm_bindgen_test]
fn late_content_takes_the_focus_only_from_where_it_was() {
    let window = window("body root search field title", "ltr");
    let page = document(&window);
    let to = |id: &str| {
        let went = settle(&page, &Plan::new(id)).is_some();
        assert!(went, "{id} takes the focus");
    };
    let nowhere = Waited::from_here(&page);
    assert!(nowhere.is_still_here(&page));
    to("search");
    assert!(!nowhere.is_still_here(&page));
    let search = Waited::from_here(&page);
    assert!(search.is_still_here(&page));
    to("field");
    assert!(!search.is_still_here(&page));
    // What had the focus was taken away, and it is nowhere.
    for id in ["body", "root"] {
        to(id);
        assert!(search.is_still_here(&page), "{id}");
    }
    let lost = Waited::from_here(&page);
    to("title");
    assert!(!lost.is_still_here(&page));
}

#[wasm_bindgen_test]
fn a_dialog_opens_and_gives_the_focus_back() {
    let window = window("dialog cancel main", "ltr");
    let page = document(&window);
    let element = found(&window, "dialog");
    let back = Plan::new("main").or("opener");
    let dialog = Dialog::new("dialog", Name::Text("Delete?".to_owned()), back);
    open(&page, element.unchecked_ref(), &dialog).unwrap();
    assert_eq!(done(&window), "open dialog");
    let dialog = dialog.first("cancel");
    open(&page, element.unchecked_ref(), &dialog).unwrap();
    assert_eq!(done(&window), "open dialog\nopen dialog\nfocus cancel");
    assert_eq!(closed(&page, &dialog), Some("main"));
}

#[wasm_bindgen_test]
fn a_notice_is_written_in_its_region() {
    let region = object(&[]);
    let mut notices = Notices::new();
    say(region.unchecked_ref(), &mut notices, "Saved");
    assert_eq!(of(&region, "textContent").as_string().unwrap(), "Saved");
    say(region.unchecked_ref(), &mut notices, "Saved");
    let again = of(&region, "textContent").as_string().unwrap();
    assert_eq!(again, "Saved\u{a0}");
}

#[wasm_bindgen_test]
fn the_browser_asks_for_as_long_as_the_page_listens() {
    let window = window("main", "ltr");
    let closes = || {
        let source = "new Event('beforeunload', { cancelable: true })";
        let event: Event = js_sys::eval(source).unwrap().unchecked_into();
        window.dispatch_event(&event).unwrap();
        event.default_prevented()
    };
    let listener = ask_before_closing(&window).unwrap();
    assert!(closes());
    drop(listener);
    assert!(!closes());
}

#[wasm_bindgen_test]
fn a_page_that_was_left_is_put_back() {
    let window = window("main", "ltr");
    let history: History = of(&window, "history").unchecked_into();
    stay(&history, "/notes/1").unwrap();
    assert_eq!(done(&window), r#"[null,"","/notes/1"]"#);
}

#[wasm_bindgen_test]
fn the_address_bar_is_pushed_or_replaced() {
    let window = window("main", "ltr");
    let history: History = of(&window, "history").unchecked_into();
    push(&history, "/notes").unwrap();
    replace(&history, "/notes?order=new").unwrap();
    assert_eq!(
        done(&window),
        "[null,\"\",\"/notes\"]\nreplace [null,\"\",\"/notes?order=new\"]"
    );
}

#[wasm_bindgen_test]
fn the_focus_moves_once_what_was_drawn_is_there_and_not_from_a_person() {
    let window = window("body root field title", "ltr");
    let page = document(&window);
    let drawn: Function = of(&window, "drawn").unchecked_into();
    let went = Rc::new(RefCell::new(Vec::new()));
    let moving = |waited: Waited| {
        let went = Rc::clone(&went);
        let settled = move |to: Option<&str>| went.borrow_mut().push(to.map(str::to_owned));
        settle_drawn(&window, Plan::new("title"), waited, settled).unwrap()
    };
    let waiting = moving(Waited::from_here(&page));
    assert_eq!(done(&window), "frame");
    drawn.call0(&window).unwrap();
    assert_eq!(*went.borrow(), [Some("title".to_owned())]);
    drop(waiting);
    // A person who went on in the meantime keeps the focus.
    let waiting = moving(Waited::from_here(&page));
    assert_eq!(settle(&page, &Plan::new("field")), Some("field"));
    drawn.call0(&window).unwrap();
    drop(waiting);
    // Dropped before the browser draws, it does nothing.
    drop(moving(Waited::from_here(&page)));
    drawn.call0(&window).unwrap();
    assert_eq!(went.borrow().len(), 1);
    assert_eq!(
        done(&window),
        "frame\nfocus title\ncancel 8\nframe\nfocus field\ncancel 8\nframe\ncancel 8"
    );
}

#[wasm_bindgen_test]
fn a_timer_that_is_dropped_does_nothing() {
    let window = window("main", "ltr");
    let count = Rc::new(RefCell::new(0));
    let timer = |after| {
        let counted = Rc::clone(&count);
        Timer::new(&window, after, move || *counted.borrow_mut() += 1).unwrap()
    };
    let later: Function = of(&window, "later").unchecked_into();
    let waiting = timer(300);
    later.call0(&window).unwrap();
    assert_eq!(*count.borrow(), 1);
    drop(waiting);
    assert_eq!(done(&window), "wait 300\nclear 7");
    drop(timer(u64::MAX));
    later.call0(&window).unwrap();
    assert_eq!(*count.borrow(), 1);
    assert!(done(&window).ends_with("wait 2147483647\nclear 7"));
}

/// A window with a clipboard and one element of `tag`, a field of text that
/// holds one unless `members` say otherwise.
fn copier(tag: &str, members: &[(&str, JsValue)]) -> (Window, HtmlElement) {
    let mut all = vec![
        ("tagName", tag.into()),
        ("type", "text".into()),
        ("value", "a link".into()),
    ];
    all.extend_from_slice(members);
    let window: Window = made("copier", &all).unchecked_into();
    let field = of(&window, "field").unchecked_into();
    (window, field)
}

#[wasm_bindgen_test]
async fn a_text_is_copied_as_it_is_asked_for_and_the_field_left_alone() {
    let (window, field) = copier("INPUT", &[]);
    let copied = copy(&window, "a link", Some(&field));
    assert_eq!(done(&window), "write a link", "before it is awaited");
    assert_eq!(copied.await, Ok(()));
    assert_eq!(done(&window), "write a link");
}

#[wasm_bindgen_test]
async fn a_text_that_is_not_copied_says_why_and_is_selected() {
    let refused = || ("throws", "NotAllowedError".into());
    for (members, why) in [
        (vec![("clipboard", "none".into())], Uncopied::Missing),
        (vec![("clipboard", "bare".into())], Uncopied::Missing),
        (vec![refused()], Uncopied::Refused),
        (vec![refused(), ("gesture", true.into())], Uncopied::Refused),
        (
            vec![refused(), ("gesture", false.into())],
            Uncopied::Gesture,
        ),
        (
            vec![refused(), ("focused", false.into())],
            Uncopied::Unfocused,
        ),
        (vec![("throws", "DataError".into())], Uncopied::Failed),
    ] {
        let (window, field) = copier("INPUT", &members);
        let copied = copy(&window, "a link", Some(&field)).await;
        let selected = true;
        assert_eq!(copied, Err(NotCopied { why, selected }));
        assert!(done(&window).ends_with("focus\nselect"), "{why:?}");

        let (window, _) = copier("INPUT", &members);
        let copied = copy(&window, "a link", None).await;
        let selected = false;
        assert_eq!(copied, Err(NotCopied { why, selected }));
        assert!(!done(&window).contains("select"), "{why:?}");
    }
}

#[wasm_bindgen_test]
fn a_field_is_selected_where_it_has_the_focus_and_a_text() {
    let selects = |tag: &str, members: &[(&str, JsValue)]| {
        let (window, field) = copier(tag, members);
        (select(&window, &field), done(&window))
    };
    let field = |selected| (selected, "focus\nselect".to_owned());
    assert_eq!(selects("TEXTAREA", &[]), field(true));
    assert_eq!(selects("INPUT", &[("takes", false.into())]), field(false));
    assert_eq!(selects("INPUT", &[("value", "".into())]), field(false));
    let password = [("type", "password".into())];
    assert_eq!(selects("INPUT", &password), (false, String::new()));
    let page = |selected| (selected, "contents CODE".to_owned());
    assert_eq!(selects("CODE", &[]), page(true));
    assert_eq!(selects("CODE", &[("selects", false.into())]), page(false));
}

/// A storage that holds `held`, a key and its value each. Where `throws` is
/// not empty, whatever it is asked throws an error of that name.
fn stored(held: &[(&str, &str)], throws: &str) -> Storage {
    let held: Vec<(&str, JsValue)> = held
        .iter()
        .map(|(key, value)| (*key, (*value).into()))
        .collect();
    made(
        "storage",
        &[("kept", object(&held)), ("throws", throws.into())],
    )
    .unchecked_into()
}

/// The shelf of the tests.
fn editor() -> Shelf {
    Shelf::new("editor").unwrap()
}

#[wasm_bindgen_test]
fn a_value_is_kept_read_listed_and_forgotten_on_its_shelf() {
    let theirs = ("other:draft", "theirs");
    let older = ("editor:api-token", "an older page wrote it");
    let storage = stored(&[theirs, older], "");
    let shelf = editor();
    assert_eq!(keep(&storage, &shelf, "draft", "Dear all,"), Ok(()));
    let read = kept(&storage, &shelf, "draft");
    assert_eq!(read, Ok(Some("Dear all,".to_owned())));
    assert_eq!(kept(&storage, &shelf, "title"), Ok(None));
    assert_eq!(names(&storage, &shelf), ["draft"]);
    assert_eq!(forget(&storage, &shelf, "draft"), Ok(()));
    assert_eq!(kept(&storage, &shelf, "draft"), Ok(None));
    assert_eq!(names(&storage, &shelf), Vec::<String>::new());
    let left = storage.get_item("other:draft").unwrap();
    assert_eq!(left.as_deref(), Some("theirs"));
}

#[wasm_bindgen_test]
fn nothing_is_kept_by_the_name_of_a_credential_or_where_the_browser_throws() {
    let shelf = editor();
    let storage = stored(&[], "");
    assert_eq!(
        keep(&storage, &shelf, "api-token", "x"),
        Err(Unkept::Secret)
    );
    let long = "x".repeat(1_048_577);
    assert_eq!(keep(&storage, &shelf, "draft", &long), Err(Unkept::Long));
    assert_eq!(kept(&storage, &shelf, "password"), Err(Unkept::Secret));
    assert_eq!(forget(&storage, &shelf, "a b"), Err(Unkept::Name));
    assert_eq!(storage.length().unwrap(), 0);
    for (throws, why) in [
        ("QuotaExceededError", Unkept::Full),
        ("SecurityError", Unkept::Refused),
        ("TypeError", Unkept::Failed),
    ] {
        let storage = stored(&[("editor:draft", "kept")], throws);
        assert_eq!(keep(&storage, &shelf, "draft", "x"), Err(why));
        assert_eq!(kept(&storage, &shelf, "draft"), Err(why));
        assert_eq!(forget(&storage, &shelf, "draft"), Err(why));
        assert_eq!(names(&storage, &shelf), Vec::<String>::new());
    }
}

#[wasm_bindgen_test]
fn a_window_answers_its_storage_or_why_it_has_none() {
    let (local, session) = (stored(&[], ""), stored(&[], ""));
    let window =
        |members: &[(&str, JsValue)]| -> Window { made("stored", members).unchecked_into() };
    let both = window(&[
        ("local", local.clone().into()),
        ("session", session.clone().into()),
    ]);
    assert_eq!(storage(&both, Area::Local), Ok(local));
    assert_eq!(storage(&both, Area::Session), Ok(session));
    assert_eq!(storage(&window(&[]), Area::Local), Err(Unkept::Missing));
    assert_eq!(storage(&window(&[]), Area::Session), Err(Unkept::Missing));
    let refusing = window(&[("refuses", "SecurityError".into())]);
    assert_eq!(storage(&refusing, Area::Local), Err(Unkept::Refused));
    assert_eq!(storage(&refusing, Area::Session), Err(Unkept::Refused));
}

#[wasm_bindgen_test]
fn the_readers_languages_are_the_browsers_in_their_order() {
    let set = Array::new();
    for language in [JsValue::from("nl-NL"), 7.into(), "en".into()] {
        set.push(&language);
    }
    let navigator: Navigator = object(&[("languages", set.into())]).unchecked_into();
    assert_eq!(languages(&navigator), ["nl-NL", "en"]);
}

#[wasm_bindgen_test]
fn a_language_is_named_in_the_readers_words() {
    assert_eq!(language_in(&["nl"], "en").as_deref(), Some("Engels"));
    let british = language_in(&["en"], "en-GB");
    assert_eq!(british.as_deref(), Some("British English"));
    // A tag the browser does not read is passed over, and the next is asked.
    let french = language_in(&["en_US", "de"], "fr");
    assert_eq!(french.as_deref(), Some("Französisch"));
    assert!(language_in(&[] as &[&str], "en").is_some());
    assert_eq!(language_in(&["en"], "not a tag"), None);
    assert_eq!(language_in(&["en"], "zz"), None);
}

#[wasm_bindgen_test]
fn a_moment_is_written_in_the_readers_words() {
    // Noon of the first day of 1970, which is that day in nearly every zone.
    let noon = 43_200_000.0;
    let date = |languages: &[&str], length| moment_in(languages, noon, Some(length), None);
    assert_eq!(date(&["en-US"], Length::Short).as_deref(), Some("1/1/70"));
    assert_eq!(
        date(&["en-US"], Length::Medium).as_deref(),
        Some("Jan 1, 1970")
    );
    assert_eq!(
        date(&["en-US"], Length::Long).as_deref(),
        Some("January 1, 1970")
    );
    let full = date(&["en-US"], Length::Full);
    assert_eq!(full.as_deref(), Some("Thursday, January 1, 1970"));
    assert_eq!(
        date(&["nl"], Length::Long).as_deref(),
        Some("1 januari 1970")
    );
    let figures = moment_in(&["en-US"], noon, None, None);
    assert_eq!(figures.as_deref(), Some("1/1/1970"));
    let time = moment_in(&["en-US"], noon, None, Some(Length::Short)).unwrap();
    assert!(time.ends_with("PM") || time.ends_with("AM"), "{time}");
    assert!(!time.contains("1970"), "{time}");
    let both = moment_in(&["en-US"], noon, Some(Length::Long), Some(Length::Short)).unwrap();
    assert!(both.starts_with("January 1, 1970"), "{both}");
    assert_eq!(moment_in(&["en"], f64::NAN, Some(Length::Long), None), None);
    let named = Length::ALL.map(Length::name);
    assert_eq!(named, ["short", "medium", "long", "full"]);
}
