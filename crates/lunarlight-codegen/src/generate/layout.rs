//! What the layouts of Rust and of TypeScript share: how wide a text is,
//! and how the lines either makes of one are written.

use crate::writer::Writer;

/// How many columns `text` takes: a character each, which is what both
/// formatters count for every character a terminal shows one column wide.
pub(super) fn width(text: &str) -> usize {
    text.chars().count()
}

/// Writes each of `lines` at the writer's depth.
pub(super) fn put(writer: &mut Writer, lines: Vec<String>) {
    for line in lines {
        writer.line(&line);
    }
}
