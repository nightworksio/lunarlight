//! The rows of [`super::COMPONENTS`], one for every crate, kept apart from
//! the lists the rules read beside them, and in a file for each layer or few,
//! as a file has a most lines and each new crate adds some.

use super::{Component, Layer, core};

mod base;
mod beside;
mod edges;
mod engines;
mod moth;
mod proof;
mod values;

/// The rows of each file, in the order of the layers.
const PARTS: &[&[Component]] = &[
    base::BASE,
    values::VALUES,
    engines::ENGINES,
    edges::EDGES,
    proof::PROOF,
    moth::MOTH,
    beside::BESIDE,
];

/// Every crate of the root workspace and of each of [`super::WORKSPACES`].
/// A crate that is not listed here fails the placement rule, and so does a
/// row whose crate no longer exists.
///
/// A row's rank is the one its crate's dependencies give it: 0 where it
/// names no crate of its own layer, which is what a row that writes no
/// rank says, and else one above the highest rank it names there.
pub(super) const ROWS: &[Component] = &joined::<{ count(PARTS) }>(PARTS);

/// How many rows `parts` are together.
const fn count(mut parts: &[&[Component]]) -> usize {
    let mut count: usize = 0;
    while let [part, rest @ ..] = parts {
        count = count.saturating_add(part.len());
        parts = rest;
    }
    count
}

/// The first `N` rows of `parts`, one part after another.
const fn joined<const N: usize>(mut parts: &[&[Component]]) -> [Component; N] {
    let mut all = [core("", Layer::Base); N];
    let mut free: &mut [Component] = &mut all;
    while let [part, rest @ ..] = parts {
        let mut rows = *part;
        while let [row, others @ ..] = rows {
            let [slot, after @ ..] = free else {
                return all;
            };
            *slot = *row;
            free = after;
            rows = others;
        }
        parts = rest;
    }
    all
}

#[cfg(test)]
mod tests;
