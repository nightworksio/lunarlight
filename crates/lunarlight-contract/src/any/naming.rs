//! The name of each operation of a document of any writer.
//!
//! An operation keeps its `operationId` where no other operation of the
//! document has one that reads as it does, `listNotes` and `list_notes`
//! being one name. Any other operation is named from its method and its
//! path: an operation of no `operationId`, of one that holds no word or
//! that a client keeps for itself, and each of those that share one.
//!
//! The name made is the method in small letters, then each word of the
//! path in small letters, the word `by` before each parameter: `GET
//! /notes/{noteId}/tags` is `get notes by note id tags`. A path of no word
//! is `root`: `GET /` is `get root`.
//!
//! A name made that reads as a name of the document does, kept or made
//! before it, is given a number after it, the least from `2` up that no
//! name has yet: the operations are named in the order the document writes
//! them, so one document is always named alike.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_codegen::words;

use crate::operation::{Method, folded};

/// The name a TypeScript class keeps for its constructor, which no
/// operation of its client can be named.
const CONSTRUCTOR: &str = "constructor";

/// The name of each of `operations`, in their order: each given by its
/// `operationId`, where it has one, its method and its path.
pub(super) fn names(operations: &[(Option<&str>, Method, &str)]) -> Vec<String> {
    let folds: Vec<Option<String>> = operations
        .iter()
        .map(|(id, _, _)| {
            id.map(folded)
                .filter(|fold| !fold.is_empty() && fold != CONSTRUCTOR)
        })
        .collect();
    let mut shared: BTreeMap<&str, usize> = BTreeMap::new();
    for fold in folds.iter().flatten() {
        let count = shared.entry(fold.as_str()).or_default();
        *count = count.saturating_add(1);
    }
    let kept = |fold: Option<&str>| fold.is_some_and(|fold| shared.get(fold) == Some(&1));
    let mut taken: BTreeSet<String> = folds
        .iter()
        .flatten()
        .filter(|fold| kept(Some(fold.as_str())))
        .cloned()
        .collect();
    // The number each name made is tried with next, so that paths that
    // read alike are numbered in one pass over them.
    let mut next: BTreeMap<String, usize> = BTreeMap::new();
    operations
        .iter()
        .zip(&folds)
        .map(|((id, method, template), fold)| {
            if let Some(id) = id.filter(|_| kept(fold.as_deref())) {
                return id.to_owned();
            }
            let base = made(*method, template);
            let mut number = next.get(&base).copied().unwrap_or(1);
            let mut name = numbered(&base, number);
            while !taken.insert(folded(&name)) {
                number = number.saturating_add(1);
                name = numbered(&base, number);
            }
            next.insert(base, number.saturating_add(1));
            name
        })
        .collect()
}

/// `base`, with `number` after it where it is not the first.
fn numbered(base: &str, number: usize) -> String {
    if number < 2 {
        base.to_owned()
    } else {
        format!("{base} {number}")
    }
}

/// The name made of `method` and `template`.
pub(super) fn made(method: Method, template: &str) -> String {
    let mut spaced = String::with_capacity(template.len());
    for character in template.chars() {
        // Whatever parts two words in the path parts them here, the `}`
        // that ends a parameter among it.
        match character {
            '{' => spaced.push_str(" by "),
            other => spaced.push(other),
        }
    }
    let mut name = method.key().to_owned();
    let found = words(&spaced);
    if found.is_empty() {
        name.push_str(" root");
    }
    for word in found {
        name.push(' ');
        name.push_str(&word.to_ascii_lowercase());
    }
    name
}

#[cfg(test)]
mod tests;
