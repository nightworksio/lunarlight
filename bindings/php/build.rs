//! Lets the extension leave PHP's own functions to be found when PHP loads it.
//!
//! An extension calls into the PHP that loads it, and is not linked against
//! any one PHP. Linux leaves the undefined names of a shared library to the
//! loader by default; macOS has to be told.

fn main() {
    if cfg!(target_os = "macos") {
        println!("cargo::rustc-cdylib-link-arg=-undefined");
        println!("cargo::rustc-cdylib-link-arg=dynamic_lookup");
    }
}
