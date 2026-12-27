//! A panic that says nothing. It is built for a test on the host as well,
//! as no call of the component panics on purpose.

use std::panic;
use std::sync::Once;

/// Has a panic write nothing. What one says may quote the text it broke off
/// in, and Rust's own hook writes it to the host's standard error. The
/// call still traps, and the host is told that alone.
pub(crate) fn quiet() {
    static SET: Once = Once::new();
    SET.call_once(|| panic::set_hook(Box::new(|_| {})));
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// How many panics the hook in place before was told of.
    static TOLD: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn a_panic_reaches_no_hook_that_writes() {
        panic::set_hook(Box::new(|_| {
            TOLD.fetch_add(1, Ordering::SeqCst);
        }));
        assert!(panic::catch_unwind(|| panic!("hunter2")).is_err());
        assert_eq!(TOLD.load(Ordering::SeqCst), 1);
        quiet();
        assert!(panic::catch_unwind(|| panic!("hunter2")).is_err());
        assert_eq!(TOLD.load(Ordering::SeqCst), 1);
    }
}
