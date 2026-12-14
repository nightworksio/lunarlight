//! The Worker's console, where the application's lines and the host's own
//! are written.

use std::fmt;

use lunarlight_moth::{Level, Line, Log};
use wasm_bindgen::JsValue;
use worker::web_sys::console;

/// The Worker's console: a sink for
/// [`App::log`](lunarlight_moth::App::log) whose lines the platform's logs
/// and `wrangler tail` read, each at the console's level of its own.
///
/// A line reaches it through the application's redactor, so it writes
/// what it is given.
#[derive(Debug, Clone, Copy, Default)]
pub struct Console;

impl Log for Console {
    fn write(&self, line: &Line) {
        let text = JsValue::from_str(&line.to_string());
        match line.level() {
            Level::Debug => console::debug_1(&text),
            Level::Info => console::info_1(&text),
            Level::Warning => console::warn_1(&text),
            _ => console::error_1(&text),
        }
    }
}

/// Writes a line of the host's own as an error: what kept an event from
/// the application, or what the application's answer could not do.
///
/// It names no value of a request or a message, and quotes another
/// system's words only with their credentials withheld.
pub(crate) fn said(line: impl fmt::Display) {
    let text = format!("lunarlight-moth-workers: {line}");
    console::error_1(&JsValue::from_str(&text));
}
