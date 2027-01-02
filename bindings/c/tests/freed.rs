//! What `lunarlight_buffer_free` gives back, in a binary of its own: its
//! allocator counts the bytes each thread holds, so a free that gave nothing
//! back, as a body of `()` would, leaves the count where it was. Miri's leak
//! check sees the same of `tests/calls`; this sees it in the suite
//! cargo-mutants runs, which Miri does not.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::mem::MaybeUninit;

use lunarlight_c::LunarlightStatus;
use lunarlight_c::abi::{LunarlightBuffer, lunarlight_buffer_free, lunarlight_buffer_new};

/// The system's allocator, with a count beside it.
struct Counted;

thread_local! {
    /// The bytes this thread was given and has not given back. It is set
    /// up without allocating, so the allocator can read it.
    static HELD: Cell<isize> = const { Cell::new(0) };
}

/// Moves this thread's count by `bytes`. A thread that is ending has no
/// count to move, and what it frees then is no test's.
fn count(bytes: isize) {
    let _ = HELD.try_with(|held| held.set(held.get().saturating_add(bytes)));
}

fn held() -> isize {
    HELD.with(Cell::get)
}

// SAFETY: each call hands the system's allocator what it was handed and
// answers what that answers; the count beside it allocates nothing.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(isize::try_from(layout.size()).unwrap_or(isize::MAX));
        // SAFETY: the layout is the caller's, which `GlobalAlloc::alloc` asks
        // to have a size above 0.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(isize::try_from(layout.size()).map_or(isize::MIN, |size| -size));
        // SAFETY: `ptr` is one this allocator gave for `layout`, as
        // `GlobalAlloc::dealloc` asks, and so one the system's gave.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

/// A buffer of `len` bytes the library made.
fn made(len: usize) -> LunarlightBuffer {
    let mut out = MaybeUninit::new(LunarlightBuffer {
        ptr: std::ptr::null_mut(),
        len: 0,
    });
    assert_eq!(
        lunarlight_buffer_new(len, Some(&mut out), None),
        LunarlightStatus::Done
    );
    // SAFETY: it held a buffer of nothing before the call, and a call that is
    // done wrote its answer over that.
    unsafe { out.assume_init() }
}

#[test]
fn a_buffer_freed_gives_back_every_byte_it_held() {
    // The first call sets the library's panic hook up, which it keeps.
    let first = made(1);
    // SAFETY: the buffer is one the library made, used no more.
    unsafe { lunarlight_buffer_free(first.ptr, first.len) };
    let before = held();
    let buffer = made(64);
    assert!(
        held() >= before.saturating_add(64),
        "the buffer holds its bytes"
    );
    // SAFETY: the buffer is one the library made, used no more.
    unsafe { lunarlight_buffer_free(buffer.ptr, buffer.len) };
    assert_eq!(held(), before, "every byte is given back");
}
