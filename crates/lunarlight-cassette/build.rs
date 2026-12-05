//! Tells cargo that the shared vectors are an input of this crate.
//!
//! The runner in `tests/vectors.rs` builds every file under
//! `vectors/cassette/` into itself. Cargo rebuilds it when one of those files
//! changes, and not when a file is added, so the directory is named here.

fn main() {
    println!("cargo::rerun-if-changed=../../vectors/cassette");
}
