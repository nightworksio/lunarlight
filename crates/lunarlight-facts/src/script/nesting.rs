//! How deep a source may nest.
//!
//! The parser calls itself once for each level of a source, has no limit, and
//! ends the process where the stack does. So the tokens are read first, in a
//! loop, and a source that nests too deep never reaches the parser.
//!
//! Only the parser knows whether a `/` divides or starts a regular expression,
//! and whether a `<` compares, opens type arguments or opens an element. So
//! every reading the text allows is followed. Most end within a line, at
//! something the parser stops at as well, and readings that meet are one from
//! there on. The parser's own reading is always among them.
//!
//! The parser is given the source up to where the last reading ends. Where it
//! would read on past a token that ends every reading, it finds the end of what
//! it was given instead, so no reading this takes for wrong can let a source
//! through that nests too deep.

mod reading;
#[cfg(test)]
mod tests;

use self::reading::Reading;

/// The weight a source may have. Reading it takes less than half a megabyte of
/// stack, where a thread has two and a wasm module has one: `tests/stack.rs`
/// reads the deepest sources on one.
pub(super) const MOST_WEIGHT: usize = 4096;
/// How many readings are followed at once. Code as people write it has a few.
const MOST_READINGS: usize = 32;

/// How far the parser may read `source`: to its end, or to a token that is wrong
/// and that the parser stops at too. The error is where the source weighs more
/// than `most`.
///
/// Only with `jsx` may a `<` open an element, and only with `types` may it open
/// type arguments.
pub(super) fn safe(source: &str, jsx: bool, types: bool, most: usize) -> Result<usize, usize> {
    let mut end = 0;
    let mut readings = vec![Reading::new(source, jsx, types)];
    let mut others = Vec::new();
    // The one that is behind goes on, so that readings meet.
    while let Some(place) =
        (0..readings.len()).min_by_key(|place| readings.get(*place).map(Reading::at))
    {
        let mut reading = readings.swap_remove(place);
        let next = readings.iter().map(Reading::at).min();
        let next = next.unwrap_or(source.len());
        while reading.step(&mut others) {
            if reading.weight() > most {
                return Err(reading.at());
            }
            end = end.max(reading.at());
            if reading.at() >= next || !others.is_empty() {
                others.push(reading);
                break;
            }
        }
        for reading in others.drain(..) {
            if !readings.iter_mut().any(|other| other.meets(&reading)) {
                readings.push(reading);
            }
        }
        if readings.len() > MOST_READINGS {
            return Err(end);
        }
    }
    Ok(source.ceil_char_boundary(end))
}
