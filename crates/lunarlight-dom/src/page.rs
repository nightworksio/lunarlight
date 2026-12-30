//! What the parts of a page are told by the page, and do to it.

use lunarlight_parts::{Attribute, Dialog, Direction, Key, Notices, Plan, Pressed, View};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{
    Document, Element, Event, History, HtmlDialogElement, HtmlElement, KeyboardEvent, Window,
};

use crate::Listener;
use crate::keys::has_key;

/// What `KeyboardEvent.keyCode` is for a key an input method has, in
/// browsers that say so in no other way.
const COMPOSING_CODE: u32 = 229;

/// Gives `element` each of `attributes`, and takes from it each that has no
/// value.
///
/// # Errors
///
/// What the browser threw, where it takes no such attribute.
pub fn dress(element: &Element, attributes: &[Attribute]) -> Result<(), JsValue> {
    for attribute in attributes {
        match &attribute.value {
            Some(value) => element.set_attribute(attribute.name, value)?,
            None => element.remove_attribute(attribute.name)?,
        }
    }
    Ok(())
}

/// The key `event` tells of, where a part of a page may answer it, and
/// whether Shift was held, by which rows are chosen. None that is pressed with
/// another modifier, which is a shortcut's or the browser's, and none an input
/// method has. A `keydown` with no `key`, which a browser sends to a field it
/// fills in, is none. Where the part does answer it, the event is kept from the
/// browser, which would scroll the page.
#[must_use]
pub fn pressed(event: &KeyboardEvent) -> Option<Pressed> {
    if !has_key(event) {
        return None;
    }
    let modified = event.ctrl_key() || event.alt_key() || event.meta_key();
    let composing = event.is_composing() || event.key_code() == COMPOSING_CODE;
    if modified || composing {
        return None;
    }
    let shift = event.shift_key();
    Key::named(&event.key()).map(|key| Pressed { key, shift })
}

/// The direction `element` is shown in, which its style or any element
/// around it may have given it.
#[must_use]
pub fn direction(window: &Window, element: &Element) -> Direction {
    let style = window.get_computed_style(element).ok().flatten();
    style
        .and_then(|style| style.get_property_value("direction").ok())
        .and_then(|direction| Direction::named(&direction))
        .unwrap_or(Direction::Ltr)
}

/// `pixels` as a length, which one below nought is none of: a list pulled
/// past its start says so for a moment.
fn length(pixels: i32) -> u32 {
    u32::try_from(pixels).unwrap_or(0)
}

/// What is seen of the list that scrolls in `scroller`, from top to bottom
/// and in pixels, with the rows `beyond` pixels past it to be drawn too.
#[must_use]
pub fn view(scroller: &Element, beyond: u32) -> View {
    View {
        top: u64::from(length(scroller.scroll_top())),
        height: length(scroller.client_height()),
        beyond,
    }
}

/// How high `row` is, in whole pixels, for `List::measure`.
#[must_use]
pub fn height(row: &HtmlElement) -> u32 {
    length(row.offset_height())
}

/// Scrolls `scroller` to `top` pixels.
pub fn scroll(scroller: &Element, top: u64) {
    scroller.set_scroll_top(i32::try_from(top).unwrap_or(i32::MAX));
}

/// Gives the focus to the element `id` of `document`, and answers whether it
/// has it: one that is not there has not, nor has one that cannot take it or
/// is hidden.
fn focus(document: &Document, id: &str) -> bool {
    let Some(element) = document.get_element_by_id(id) else {
        return false;
    };
    let element: HtmlElement = element.unchecked_into();
    let focused = element.focus().is_ok();
    focused
        && document
            .active_element()
            .is_some_and(|active| active == *element)
}

/// Gives the focus to the first place of `plan` that takes it, and answers
/// which that was. Nothing where none did, which is a fault of the page.
#[must_use = "where no place took the focus, the person is at the top of the page"]
pub fn settle<'a>(document: &Document, plan: &'a Plan) -> Option<&'a str> {
    plan.settle(&|id| focus(document, id))
}

/// Where the focus was as something was asked for that takes time to come: the
/// content of a page that was gone to, or the row a search is to find.
///
/// Once it has come the focus goes there, so that a screen reader reads on
/// from it. A person who went on in the meantime, into a field they are typing
/// in, is not to be pulled out of it.
#[derive(Debug, Clone)]
pub struct Waited {
    at: Option<Element>,
}

impl Waited {
    /// The focus of `document` as it is at this moment, while what is asked
    /// for is waited for.
    #[must_use]
    pub fn from_here(document: &Document) -> Self {
        Self {
            at: document.active_element(),
        }
    }

    /// Whether the focus of `document` is the page's to move: it stayed where
    /// it was, or is nowhere, as where the element that had it was taken away.
    /// [`settle`] moves it.
    #[must_use]
    pub fn is_still_here(&self, document: &Document) -> bool {
        let at = document.active_element();
        let nowhere = at.as_ref().is_none_or(|at| {
            let body = document.body().map(Element::from);
            Some(at) == body.as_ref() || Some(at) == document.document_element().as_ref()
        });
        nowhere || at == self.at
    }
}

/// Opens `element` over the page, which is inert while it is open, with the
/// focus where `dialog` says it starts.
///
/// # Errors
///
/// What the browser threw, as where the dialog is open already.
pub fn open(
    document: &Document,
    element: &HtmlDialogElement,
    dialog: &Dialog,
) -> Result<(), JsValue> {
    element.show_modal()?;
    if let Some(first) = dialog.opened() {
        focus(document, first);
    }
    Ok(())
}

/// Gives the focus back once `dialog` is closed, and answers where it went:
/// called on the element's `close`, which comes however it was closed. The
/// browser has given it back to what opened the dialog by then, where that
/// is there.
#[must_use = "where no place took the focus, the person is at the top of the page"]
pub fn closed<'a>(document: &Document, dialog: &'a Dialog) -> Option<&'a str> {
    dialog.closed(&|id| focus(document, id))
}

/// Has `text` read aloud by writing it in `region`, whose notices
/// `notices` are.
pub fn say(region: &Element, notices: &mut Notices, text: &str) {
    region.set_text_content(Some(notices.say(text)));
}

/// Has the browser ask before the tab closes, or another site is gone to,
/// for as long as the listener is held. It is held only while something is
/// not saved: a browser may keep a page that listens out of the cache that
/// makes going back to it instant.
///
/// The browser asks in its own words, only where the person did something on
/// the page first, and on a phone may not ask at all.
///
/// # Errors
///
/// What the window threw, where it could not be listened to.
pub fn ask_before_closing(window: &Window) -> Result<Listener, JsValue> {
    Listener::new(window, "beforeunload", |event: Event| {
        event.prevent_default();
    })
}

/// Puts the page at `address` again after the browser went back or forward
/// from it, before the person is asked whether to leave. Where they do,
/// `history.back()` goes to where they were going. What was ahead of that
/// place in the history is gone.
///
/// # Errors
///
/// What the browser threw, as where `address` is another site's.
pub fn stay(history: &History, address: &str) -> Result<(), JsValue> {
    push(history, address)
}

/// Puts `address` in the address bar as a place of its own, which going
/// back leaves: a page of the application that was gone to without the
/// browser loading one.
///
/// # Errors
///
/// What the browser threw, as where `address` is another site's.
pub fn push(history: &History, address: &str) -> Result<(), JsValue> {
    history.push_state_with_url(&JsValue::NULL, "", Some(address))
}

/// Puts `address` in the address bar in place of the one that is there, so
/// that going back passes it by: what a person chose that is no place to go
/// back to, as a filter or an order, where a link or a reload finds it.
///
/// # Errors
///
/// What the browser threw, as where `address` is another site's.
pub fn replace(history: &History, address: &str) -> Result<(), JsValue> {
    history.replace_state_with_url(&JsValue::NULL, "", Some(address))
}
