//! What the host says on the Worker's console, and what it throws, each in
//! its crate's name.

use std::fmt;

use lunarlight_moth_fetch_handler::{Answering, Voice};
use wasm_bindgen::JsValue;

use crate::pure::application::Application;

/// Who speaks for this host: a reader of the Worker's log tells its lines
/// from those of the application, and from those of any other host.
pub(crate) const VOICE: Voice = Voice::of("lunarlight-moth-workers");

/// Writes a line of the host's own as an error, through `app`'s redactor
/// where the isolate holds an application, as [`Voice::said`] says.
pub(crate) fn said(app: Option<&dyn Application>, line: impl fmt::Display) {
    VOICE.said(app.map(|app| app as &dyn Answering), line);
}

/// What a handler of an event throws: an error that says why, which the
/// platform counts the event as failed by.
pub(crate) fn thrown(why: &impl fmt::Display) -> JsValue {
    VOICE.thrown(why)
}
