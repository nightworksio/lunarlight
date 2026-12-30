//! What a value says, as PHP's values: `Lunarlight\Json\JsonNumber` and
//! `JsonObject`, and lists of them.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::mem;
use std::sync::Arc;
use std::vec::IntoIter;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::tree::{Tree, listed};
use crate::thrown::made_by_factories;

/// A number, as it is written: `3600`, `3.5` and `1e3` say different
/// things to a reader that wants a whole number, and a float would lose the
/// difference. It may be a credential, as a one-time code is, so it is read
/// through `written()`.
#[php_class]
#[php(name = "Lunarlight\\Json\\JsonNumber")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct JsonNumber(pub(super) String);

#[php_impl]
impl JsonNumber {
    /// The number written as `written`, read as the crate's `Id::number`
    /// reads it, so that one written as a call's id is one number and
    /// nothing more.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::Spelling` where JSON does not spell a
    /// number so.
    #[php(sensitive(written))]
    pub fn __construct(written: String) -> Result<Self, PhpException> {
        lunarlight_json::New::number(&written).map_err(super::JsonError::thrown)?;
        Ok(Self(written))
    }

    /// The number as it is written.
    pub fn written(&self) -> String {
        self.0.clone()
    }
}

/// An object's members, in the order they are written, each key once: a
/// key written twice is where it was first written, with the value written
/// last, as the readers that keep one keep it. What they say is read
/// through its methods. Only a value makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\JsonObject")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct JsonObject {
    tree: Arc<Tree>,
    at: usize,
}

#[php_impl]
impl JsonObject {
    /// The value of the member `name`, the last written where it is
    /// written twice, or `null` where it has none: a writer that writes
    /// `null` means it has no value to give.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the values.
    #[php(sensitive(name))]
    pub fn member(&self, name: &str) -> Result<Zval, PhpException> {
        let last = self
            .tree
            .children(self.at)
            .filter(|member| self.tree.name(*member) == name)
            .last();
        last.map_or_else(|| Ok(Zval::null()), |member| of(&self.tree, member))
    }

    /// Whether it has the member `name`, `null` or not.
    #[php(sensitive(name))]
    pub fn has(&self, name: &str) -> bool {
        self.tree
            .children(self.at)
            .any(|member| self.tree.name(member) == name)
    }

    /// Each member, `[key, value]`, in the order the keys are first written,
    /// each with the value written last.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the values.
    pub fn members(&self) -> Result<Zval, PhpException> {
        // Each name with the member written last under it, in the order the
        // names are first written, and where in that order each name is.
        let mut last: Vec<(&str, usize)> = Vec::new();
        let mut place: HashMap<&str, usize> = HashMap::new();
        for member in self.tree.children(self.at) {
            let name = self.tree.name(member);
            match place.entry(name) {
                Entry::Occupied(written) => {
                    if let Some(earlier) = last.get_mut(*written.get()) {
                        earlier.1 = member;
                    }
                }
                Entry::Vacant(first) => {
                    first.insert(last.len());
                    last.push((name, member));
                }
            }
        }
        let mut members = ZendHashTable::new();
        for (name, member) in last {
            let mut pair = ZendHashTable::new();
            let mut key = Zval::new();
            key.set_string(name, false)?;
            pair.push(key)?;
            pair.push(of(&self.tree, member)?)?;
            members.push(listed(pair)?)?;
        }
        listed(members)
    }
}

/// What the value at `at` of `tree` says, as PHP's value: `null`, a bool, a
/// string, a `JsonNumber`, a list, or a `JsonObject`, which reads its
/// members as it is asked.
///
/// Arrays within arrays are built with a list of those still open, as the
/// crate reads them, so no depth the limits let through is too deep for it.
///
/// # Errors
///
/// None in practice: memory for the values.
pub(super) fn of(tree: &Arc<Tree>, at: usize) -> Result<Zval, PhpException> {
    if tree.kind(at) != "array" {
        return scalar(tree, at);
    }
    // The array being built, what is left of its elements, and the arrays
    // it is within, each with what is left of its own.
    let mut left = children(tree, at);
    let mut list = ZendHashTable::new();
    let mut within: Vec<(IntoIter<usize>, ZBox<ZendHashTable>)> = Vec::new();
    loop {
        match left.next() {
            Some(child) if tree.kind(child) == "array" => {
                let outer = mem::replace(&mut left, children(tree, child));
                within.push((outer, mem::replace(&mut list, ZendHashTable::new())));
            }
            Some(child) => list.push(scalar(tree, child)?)?,
            None => {
                let done = listed(list)?;
                let Some((outer, mut enclosing)) = within.pop() else {
                    return Ok(done);
                };
                enclosing.push(done)?;
                left = outer;
                list = enclosing;
            }
        }
    }
}

/// The elements of the array at `at`, by their places.
fn children(tree: &Tree, at: usize) -> IntoIter<usize> {
    tree.children(at).collect::<Vec<_>>().into_iter()
}

/// What the value at `at` says, where it is no array.
fn scalar(tree: &Arc<Tree>, at: usize) -> Result<Zval, PhpException> {
    match tree.kind(at) {
        "number" => {
            let written = tree.number(at).unwrap_or_default().to_owned();
            JsonNumber(written)
                .into_zval(false)
                .map_err(PhpException::from)
        }
        "object" => {
            let object = JsonObject {
                tree: Arc::clone(tree),
                at,
            };
            object.into_zval(false).map_err(PhpException::from)
        }
        _ => tree.said(at),
    }
}
