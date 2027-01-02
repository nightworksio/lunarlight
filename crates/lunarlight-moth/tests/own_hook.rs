//! An application that keeps a panic hook of its own and is the first a process
//! starts, so that none was set before it: a process, and a test, of its own.

use std::panic::{catch_unwind, set_hook};
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_log::Line;
use lunarlight_moth::App;

static HEARD: AtomicUsize = AtomicUsize::new(0);
static WRITTEN: AtomicUsize = AtomicUsize::new(0);

fn written(_: &Line) {
    WRITTEN.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn an_application_that_starts_after_it_sets_no_other_hook() {
    set_hook(Box::new(|_| {
        HEARD.fetch_add(1, Ordering::SeqCst);
    }));
    let first = App::new(()).keeping_panic_hook();
    first.note_panics(written);
    let second = App::new(());
    second.note_panics(written);
    assert!(catch_unwind(|| panic!("nothing was found")).is_err());
    assert_eq!(HEARD.load(Ordering::SeqCst), 1);
    assert_eq!(WRITTEN.load(Ordering::SeqCst), 0);
}
