//! A list the component answers, left in its memory for the host to copy,
//! then taken back and wiped.

use zeroize::Zeroize;

/// Where a list the host copies is: its bytes and how many, as the
/// canonical ABI lays out a `list<u8>` in memory on wasm32.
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

/// The value [`answer`] left, taken back.
///
/// # Safety
///
/// `answered` is what [`answer`] answered, and it is taken back once.
pub(crate) unsafe fn taken(answered: *mut Answered) -> Box<[u8]> {
    // SAFETY: `answer` leaked `answered` as a box, which is taken back once.
    let Answered { bytes, length } = *unsafe { Box::from_raw(answered) };
    let value = std::ptr::slice_from_raw_parts_mut(bytes, length);
    // SAFETY: `bytes` and `length` are the boxed slice `answer` leaked.
    unsafe { Box::from_raw(value) }
}

/// Writes zeros over `value`, a credential's bytes, before it is freed.
pub(crate) fn wipe(value: &mut [u8]) {
    value.zeroize();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_taken_back_as_it_was_left() {
        let answered = answer(Box::from(&b"hunter2"[..]));
        // SAFETY: what `answer` answered, taken back once.
        let value = unsafe { taken(answered) };
        assert_eq!(&*value, b"hunter2");
    }

    #[test]
    fn what_is_wiped_is_zeros() {
        let mut value = *b"hunter2";
        wipe(&mut value);
        assert_eq!(value, [0; 7]);
    }
}
