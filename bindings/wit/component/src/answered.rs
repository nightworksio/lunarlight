//! A list the component answers, left in its memory for the host to copy,
//! then taken back and wiped.

use zeroize::Zeroize;

/// Where a list the host copies is: its bytes and how many, as the
/// canonical ABI lays out a `list<u8>` in memory on wasm32.
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) struct Answered {
    bytes: *mut u8,
    length: usize,
}

/// `value`, left in memory for the host to copy, and where it is told to.
pub(crate) fn answer(value: Box<[u8]>) -> *mut Answered {
    let length = value.len();
    let bytes = Box::into_raw(value).cast::<u8>();
    Box::into_raw(Box::new(Answered { bytes, length }))
}

/// The value [`answer`] left, taken back with zeros written over each of
/// its bytes, to be freed.
///
/// # Safety
///
/// `answered` is what [`answer`] answered, and it is taken back once.
pub(crate) unsafe fn wiped(answered: *mut Answered) -> Box<[u8]> {
    // SAFETY: `answer` leaked `answered` as a box, which is taken back once.
    let Answered { bytes, length } = *unsafe { Box::from_raw(answered) };
    let value = std::ptr::slice_from_raw_parts_mut(bytes, length);
    // SAFETY: `bytes` and `length` are the boxed slice `answer` leaked.
    let mut value = unsafe { Box::from_raw(value) };
    value.zeroize();
    value
}

/// What the host hands back once it has copied what [`answer`] left. It is
/// taken back and wiped as it is dropped, so a post-return that takes one
/// is an empty body.
#[repr(transparent)]
pub(crate) struct Copied(*mut Answered);

impl Drop for Copied {
    fn drop(&mut self) {
        // SAFETY: the host hands back what `answer` answered, once, and one
        // value is dropped once.
        drop(unsafe { wiped(self.0) });
    }
}

#[cfg(test)]
mod tests {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    use super::*;

    thread_local! {
        /// How many bytes this thread holds. It is set up without
        /// allocating, so the allocator can read it.
        static HELD: Cell<usize> = const { Cell::new(0) };
    }

    /// Moves this thread's count. A thread that is ending has no count to
    /// move, and what it frees then is no test's.
    fn count(moved: impl FnOnce(usize) -> usize) {
        let _ = HELD.try_with(|held| held.set(moved(held.get())));
    }

    /// The system's allocator, counting what each thread holds.
    struct Counting;

    // SAFETY: every call is the system allocator's, handed on as it came.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            count(|held| held.wrapping_add(layout.size()));
            // SAFETY: the caller keeps what the system's allocator asks.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
            count(|held| held.wrapping_sub(layout.size()));
            // SAFETY: the caller keeps what the system's allocator asks.
            unsafe { System.dealloc(block, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    #[test]
    fn what_the_host_has_copied_is_given_back_as_it_is_dropped() {
        let before = HELD.get();
        let copied = Copied(answer(Box::from(&b"hunter2"[..])));
        assert!(HELD.get() >= before + 7, "the answer holds its bytes");
        drop(copied);
        assert_eq!(HELD.get(), before, "every byte is given back");
    }

    #[test]
    fn an_answer_is_left_whole_and_taken_back_as_zeros() {
        let answered = answer(Box::from(&b"hunter2"[..]));
        // SAFETY: what `answer` answered, read as the host reads it.
        let left = unsafe { *answered };
        // SAFETY: the bytes `answer` left, which are there until taken back.
        let copied = unsafe { std::slice::from_raw_parts(left.bytes, left.length) }.to_vec();
        assert_eq!(copied, b"hunter2");
        // SAFETY: what `answer` answered, taken back once.
        let value = unsafe { wiped(answered) };
        assert_eq!(*value, [0; 7]);
    }
}
