//! What every component adds of its own: where a panic is written, and what
//! the application is handed before it starts. This file compiles only for
//! a component.

use lunarlight_clock::SystemClock;
use lunarlight_log::Line;
use lunarlight_moth::App;
use lunarlight_rand::SystemRandom;

use crate::notes::write;

/// Writes `line`, which says a panic, to the standard error before the
/// instance traps with it: what a component hands `started`.
pub fn panicked(line: &Line) {
    write(std::io::stderr(), std::slice::from_ref(line));
}

/// Has a panic written as a line on the standard error, through one of the
/// rules that ship, before the instance traps: a component calls it first,
/// before anything of its own that may panic runs. `started` has the
/// application's own redactor take it over.
pub fn noting_panics() {
    lunarlight_moth::note_panics(panicked);
}

/// `app`, with what every host of components adds before it starts: the
/// machine's randomness for request ids, and its clock for the log.
#[must_use]
pub fn readied<C: Send + Sync + 'static>(app: App<C>) -> App<C> {
    app.random(SystemRandom).clock(SystemClock)
}
