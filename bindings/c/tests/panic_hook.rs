//! The library's panic hook, in a binary of its own: the hook is the
//! process's, so the one test here is the only code that sets it, and the
//! order it is set in is the test's. A hook is in place before the library
//! is first called, the first call puts the library's over it, and a panic
//! inside a call reaches no hook while one beside the library reaches the
//! hook as it would without it. Miri runs it beside `tests/calls`.

use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_c::LunarlightStatus;
use lunarlight_c::abi::called;

/// How many panics the hook in place before the library was told of.
static TOLD: AtomicUsize = AtomicUsize::new(0);

#[test]
fn a_panic_inside_a_call_reaches_no_hook_and_one_beside_it_the_hook_before() {
    panic::set_hook(Box::new(|_| {
        TOLD.fetch_add(1, Ordering::SeqCst);
    }));
    // The first call puts the library's hook over the one before it.
    let done = called(None, || Ok(LunarlightStatus::Done));
    assert_eq!(done, LunarlightStatus::Done);
    // A panic inside a call, whose payload may quote what the call was
    // lent, reaches no hook the library's wraps.
    assert_eq!(called(None, || panic!("hunter2")), LunarlightStatus::Failed);
    assert_eq!(TOLD.load(Ordering::SeqCst), 0);
    // One beside the library reaches the hook before it, once.
    assert!(panic::catch_unwind(|| panic!("beside the library")).is_err());
    assert_eq!(TOLD.load(Ordering::SeqCst), 1);
}
