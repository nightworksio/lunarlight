//! The library's panic hook: it writes nothing of a panic inside a call of
//! the library, and hands every other panic to the hook before it.

use std::cell::Cell;
use std::panic;
use std::sync::Once;

thread_local! {
    /// How many calls of the library this thread is inside of.
    static INSIDE: Cell<usize> = const { Cell::new(0) };
}

/// Whether the library's panic hook is in place.
static HOOKED: Once = Once::new();

/// Whether this thread is inside a call of the library, where a panic is
/// caught and told as a [`FAULT`](super::FAULT) that quotes nothing of it.
pub(super) fn inside() -> bool {
    INSIDE.with(Cell::get) > 0
}

/// Puts the library's panic hook in place, once: it writes nothing of a
/// panic inside a call, whose payload may quote a value it was lent, where
/// Rust's own hook writes it to standard error, and hands every other panic
/// of the process to the hook that was there before it, so code beside the
/// library is told of its panics as it would be without it.
pub(super) fn hooked() {
    HOOKED.call_once(|| panic::set_hook(quiet(panic::take_hook())));
}

/// A hook that hands `before` every panic but one inside a call of the
/// library on the thread it panicked on.
pub(super) fn quiet(before: Hook) -> Hook {
    Box::new(move |info| {
        if !inside() {
            before(info);
        }
    })
}

/// A panic hook, as the standard library takes and hands one.
pub(super) type Hook = Box<dyn Fn(&panic::PanicHookInfo<'_>) + Send + Sync + 'static>;

/// This thread inside a call, for as long as it is held.
pub(super) struct Inside;

impl Inside {
    pub(super) fn entered() -> Self {
        INSIDE.with(|depth| depth.set(depth.get().saturating_add(1)));
        Self
    }
}

impl Drop for Inside {
    fn drop(&mut self) {
        INSIDE.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}
