//! Tells cargo that the shared vectors are an input of this crate.
//!
//! The runner in `tests/vectors.rs` builds every file under
//! `vectors/messageformat/` into itself. Cargo rebuilds it when one of those
//! files changes, and not when a file is added, because nothing it tracks
//! changed. Naming the directory here makes cargo read it before every build,
//! so a vector that was just added is run rather than passed over.

fn main() {
    println!("cargo::rerun-if-changed=../../vectors/messageformat");
}
