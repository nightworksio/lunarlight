//! A text put on the clipboard, or selected for the person to copy.

use js_sys::{Function, Promise};
use lunarlight_parts::{ByHand, Copying, Uncopied};
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlElement, HtmlInputElement, Window};

use crate::keys::member;

/// A text that is not on the clipboard. It holds nothing of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NotCopied {
    /// Why it is not.
    pub why: Uncopied,
    /// Whether the text of the field is selected, so that the platform's own
    /// keys copy it.
    pub selected: bool,
}

/// The text of the member `name` of `value`, empty where it has none.
fn text_of(value: &JsValue, name: &str) -> String {
    member(value, name).as_string().unwrap_or_default()
}

/// Asks the clipboard of `window` to hold `text`, and answers what the page
/// was as it asked. The clipboard is looked for: a page that came by plain
/// `http` from another machine has none.
fn ask(window: &Window, text: &str) -> (Copying, Result<Promise, JsValue>) {
    let navigator = window.navigator();
    let clipboard = member(&navigator, "clipboard");
    let write = member(&clipboard, "writeText").dyn_into::<Function>();
    let document = window.document();
    let copying = Copying {
        there: write.is_ok(),
        focused: document.is_some_and(|page| page.has_focus().unwrap_or(false)),
        gesture: member(&member(&navigator, "userActivation"), "isActive").as_bool(),
    };
    let asked = write
        .and_then(|write| write.call1(&clipboard, &text.into()))
        .map(|answered| Promise::resolve(&answered));
    (copying, asked)
}

/// Copies `text` to the clipboard, and where that fails selects the text of
/// `field` for the person to copy by hand, as [`select`] does.
///
/// It asks the browser as it is called, before its future is awaited, so
/// that it counts as done by the press it is called in: call it in the
/// listener itself. The future holds nothing of the text.
///
/// A secret is handed over by its `expose`, as anything that reads it is.
/// Once it is copied, every program of the person's machine can read it.
///
/// # Errors
///
/// Why the text is not on the clipboard, and whether `field` is selected.
pub fn copy(
    window: &Window,
    text: &str,
    field: Option<&HtmlElement>,
) -> impl Future<Output = Result<(), NotCopied>> + use<> {
    let (copying, asked) = ask(window, text);
    let (window, field) = (window.clone(), field.cloned());
    async move {
        let done = match asked {
            Ok(promise) => JsFuture::from(promise).await,
            Err(thrown) => Err(thrown),
        };
        let Err(thrown) = done else {
            return Ok(());
        };
        Err(NotCopied {
            why: copying.uncopied(&text_of(&thrown, "name")),
            selected: field.is_some_and(|field| select(&window, &field)),
        })
    }
}

/// Selects the text of `element` for the person to copy by hand, and answers
/// whether it is: a field is given the focus and selected whole, and the text
/// of any other element is selected as the page's is.
///
/// It is not where the element is empty, disabled or hidden, nor in a
/// password's field, which a browser copies nothing out of.
#[must_use = "where nothing is selected, the person is to be told another way"]
pub fn select(window: &Window, element: &HtmlElement) -> bool {
    match ByHand::of(&element.tag_name(), &text_of(element, "type")) {
        ByHand::Field => {
            let focused = element.focus().is_ok();
            element.unchecked_ref::<HtmlInputElement>().select();
            // The root is the shadow root the field is in, where it is in
            // one: the document would name that one's host.
            let active = member(&element.get_root_node(), "activeElement");
            let field: &JsValue = element.as_ref();
            focused && active == *field && !text_of(element, "value").is_empty()
        }
        ByHand::Contents => {
            let selection = window.get_selection().ok().flatten();
            selection.is_some_and(|selection| {
                selection.select_all_children(element).is_ok() && !selection.is_collapsed()
            })
        }
        ByHand::Nothing => false,
    }
}
