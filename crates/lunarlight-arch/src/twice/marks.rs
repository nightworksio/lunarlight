//! The marks a body's calls of its own file's functions are written with:
//! each callee's body, hashed, so that two callers of copies are copies and
//! two callers of helpers of their own are not.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The mark of the bodies each name is given in a file, all of them
/// together.
pub(super) fn marks<'a, 'b>(
    named: impl Iterator<Item = (&'a str, &'b [String])>,
) -> BTreeMap<&'a str, u64> {
    let mut bodies: BTreeMap<&str, Vec<&[String]>> = BTreeMap::new();
    for (name, body) in named {
        bodies.entry(name).or_default().push(body);
    }
    bodies
        .into_iter()
        .map(|(name, all)| {
            let mut hasher = DefaultHasher::new();
            all.hash(&mut hasher);
            (name, hasher.finish())
        })
        .collect()
}

/// The marks of one file's bodies, by how a call reaches each.
pub(super) struct Marks<'m, 'a> {
    /// A function of a module, by its name alone.
    pub(super) free: &'m BTreeMap<&'a str, u64>,
    /// A method, by its name alone.
    pub(super) methods: &'m BTreeMap<&'a str, u64>,
    /// Every function, by the path below the file it is named by, such as
    /// `service::run` or `Reader::new`.
    pub(super) named: &'m BTreeMap<&'a str, u64>,
    /// A constant of a module, by its name alone.
    pub(super) values: &'m BTreeMap<&'a str, u64>,
}

/// A body with each call of a function of its own file written with the
/// mark of the callee's body: by its name alone for a function of a
/// module, through `self.` or `Self::` for a method, and through the path
/// of a module or a type of the file, `owner::name`, where the file names
/// a function so. A function of a module named alone where it is not
/// called, as one handed to `map` is, is written with its mark too, and so
/// is a constant of a module of the file, read by its name alone, with the
/// mark of its value.
pub(super) fn resolved(body: &[String], marks: &Marks<'_, '_>) -> Vec<String> {
    body.iter()
        .enumerate()
        .map(|(at, token)| {
            let back = |by: usize| {
                at.checked_sub(by)
                    .and_then(|before| body.get(before))
                    .map(String::as_str)
            };
            let reached = matches!(back(1), Some("." | ":"));
            let on_self = (back(1) == Some(".") && back(2) == Some("self"))
                || (back(1) == Some(":") && back(3) == Some("Self"));
            // `owner::name`, where the file has a function of that path.
            let owned = match (back(3), back(2), back(1)) {
                (Some(owner), Some(":"), Some(":")) => {
                    marks.named.get(format!("{owner}::{token}").as_str())
                }
                _ => None,
            };
            let mark = match body.get(at + 1).map(String::as_str) {
                Some("(") if on_self => marks.methods.get(token.as_str()),
                Some("(") if owned.is_some() => owned,
                _ if reached => None,
                // A path, a macro and a field of a struct's literal name no
                // function of the file.
                Some(":" | "!") => None,
                // A name called, handed on or read: a constant called is a
                // function's pointer, so a constant's mark comes first.
                _ => marks
                    .values
                    .get(token.as_str())
                    .or_else(|| marks.free.get(token.as_str())),
            };
            mark.map_or_else(|| token.clone(), |mark| format!("{token}@{mark:016x}"))
        })
        .collect()
}
