//! The runtime's console, where the application's lines and the host's own
//! are written, and what the host says and throws. This file compiles only
//! for wasm32-unknown-unknown, and is proved by `lunarlight-moth-fetch`'s
//! tests/node.mjs, which reads the console.

use std::fmt;

use lunarlight_log::{Level, Line, Log, LogForm};
use lunarlight_moth::host_line;
use lunarlight_redact::Redactor;
use wasm_bindgen::JsValue;
use web_sys::console;

use crate::answering::Answering;

/// The runtime's console: a sink for
/// [`App::log`](lunarlight_moth::App::log) whose lines the platform's logs
/// read, each at the console's level of its own.
///
/// Each is an object, as [`LogForm::Json`] has its members, and no text:
/// Workers Logs, and Deno's and Node's own inspectors, read the fields of an
/// object, and of a text none. A line reaches it through the application's
/// redactor, so it writes what it is given.
#[derive(Debug, Clone, Copy, Default)]
pub struct Console;

impl Log for Console {
    fn write(&self, line: &Line) {
        // A line writes JSON, which is read back as the object it is; were it
        // not read, the console is told why in its place.
        let (Ok(said) | Err(said)) = js_sys::JSON::parse(&line.written(LogForm::Json));
        match line.level() {
            Level::Debug => console::debug_1(&said),
            Level::Info => console::info_1(&said),
            Level::Warning => console::warn_1(&said),
            _ => console::error_1(&said),
        }
    }
}

/// The host that speaks: its lines on the console and what it throws each
/// begin with its crate's name, so a reader of the log knows whose they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Voice(&'static str);

impl Voice {
    /// The voice of the host `name`, the name of its crate.
    #[must_use]
    pub const fn of(name: &'static str) -> Self {
        Self(name)
    }

    /// Writes a line of the host's own as an error: what kept an event from
    /// the application, or what the application's answer could not do.
    ///
    /// It names no value of a request or a message, and quotes another
    /// system's words only with their credentials withheld; and it passes
    /// through `app`'s redactor all the same, as the application's own lines
    /// do, or through one of every rule that ships where the host holds no
    /// application. That one is built only for such a line, as building it
    /// compiles its rules.
    pub fn said(&self, app: Option<&dyn Answering>, line: impl fmt::Display) {
        let text = format!("{}: {line}", self.0);
        let line = match app {
            Some(app) => app.host_line(Level::Error, &text),
            None => host_line(
                Redactor::builder().build().ok().as_ref(),
                Level::Error,
                &text,
            ),
        };
        Console.write(&line);
    }

    /// What a handler of an event throws: an error that says why, which the
    /// platform counts the event as failed by.
    #[must_use]
    pub fn thrown(&self, why: &impl fmt::Display) -> JsValue {
        js_sys::Error::new(&format!("{}: {why}", self.0)).into()
    }
}
