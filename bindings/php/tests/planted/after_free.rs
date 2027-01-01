//! Reads memory it has let go of, as PHP loads it: what `sanitized.sh` has to
//! see the address sanitizer tell of before it believes a suite that tells of
//! nothing.
//!
//! It is built by `rustc` alone, as the extension is built for that run, with
//! `--cfg of="rust"` for memory of Rust's, which the program's own `malloc`
//! hands out, and `--cfg of="php"` for memory of PHP's, which the sanitizer
//! sees only where PHP's allocator asks `malloc` for each. It is no extension:
//! the loader runs `read` before PHP looks for one in it.

use std::hint::black_box;

/// Run by the loader, as a constructor of C is.
#[used]
// SAFETY: the section holds pointers to functions that take nothing the
// constructor reads, and `read` is one.
#[unsafe(link_section = ".init_array")]
static READ: extern "C" fn() = read;

#[cfg(of = "rust")]
extern "C" fn read() {
    let held = Box::into_raw(Box::new([7_u8; 64]));
    // SAFETY: it was made by `Box::into_raw` above, and is let go of once.
    drop(unsafe { Box::from_raw(held) });
    // SAFETY: none: this is the read after the memory was let go of.
    black_box(unsafe { held.cast::<u8>().read_volatile() });
}

#[cfg(of = "php")]
extern "C" fn read() {
    // SAFETY: both are the functions of PHP's allocator, as a PHP built
    // without its debug mode exports them.
    unsafe extern "C" {
        fn _emalloc(size: usize) -> *mut u8;
        fn _efree(held: *mut u8);
    }
    // SAFETY: PHP started its allocator before it loads an extension.
    let held = unsafe { _emalloc(64) };
    // SAFETY: it was handed out above and is let go of once.
    unsafe { _efree(held) };
    // SAFETY: none: this is the read after the memory was let go of.
    black_box(unsafe { held.read_volatile() });
}
