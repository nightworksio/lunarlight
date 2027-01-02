//! Lets the extension leave Python's own functions to be found when Python
//! loads it.
//!
//! A module calls into the interpreter that loads it, and is linked against no
//! libpython. Linux leaves the undefined names of a shared library to the
//! loader by default; macOS has to be told, whoever builds it: a wheel, its
//! source distribution where it is installed, or cargo.

fn main() {
    if cfg!(target_os = "macos") {
        println!("cargo::rustc-cdylib-link-arg=-undefined");
        println!("cargo::rustc-cdylib-link-arg=dynamic_lookup");
    }
}
