//! The name a form gives more than once.

use std::collections::BTreeMap;

/// The first of `names`, in the order written, that is there again later, or
/// nothing where each is there once.
///
/// The names are gone through twice, however many they are: a sender chooses
/// them.
pub(crate) fn first<'a>(names: impl Iterator<Item = &'a str> + Clone) -> Option<&'a str> {
    let last: BTreeMap<&str, usize> = names
        .clone()
        .enumerate()
        .map(|(at, name)| (name, at))
        .collect();
    names
        .enumerate()
        .find(|(at, name)| last.get(name) != Some(at))
        .map(|(_, name)| name)
}
