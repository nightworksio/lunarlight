//! What a value says, as PHP's values: `Lunarlight\Json\JsonNumber` and
//! `JsonObject`, and lists of them.

use std::collections::HashMap;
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
    /// The number written as `written`, which is taken as it is.
    #[php(sensitive(written))]
    pub fn __construct(written: String) -> Self {
        Self(written)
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
    pub fn member(&self, name: &str) -> PhpResult<Zval> {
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
    pub fn members(&self) -> PhpResult<Zval> {
        let mut names: Vec<&str> = Vec::new();
        let mut last: HashMap<&str, usize> = HashMap::new();
        for member in self.tree.children(self.at) {
            let name = self.tree.name(member);
            if last.insert(name, member).is_none() {
                names.push(name);
            }
        }
        let mut members = ZendHashTable::new();
        for name in names {
            let mut pair = ZendHashTable::new();
            let mut key = Zval::new();
            key.set_string(name, false)?;
            pair.push(key)?;
            let value = last.get(name).copied();
            pair.push(value.map_or_else(|| Ok(Zval::null()), |member| of(&self.tree, member))?)?;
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
pub(super) fn of(tree: &Arc<Tree>, at: usize) -> PhpResult<Zval> {
    if tree.kind(at) != "array" {
        return scalar(tree, at);
    }
    let mut open: Vec<(IntoIter<usize>, ZBox<ZendHashTable>)> =
        vec![(children(tree, at), ZendHashTable::new())];
    loop {
        let next = open.last_mut().and_then(|(left, _)| left.next());
        match next {
            Some(child) if tree.kind(child) == "array" => {
                open.push((children(tree, child), ZendHashTable::new()));
            }
            Some(child) => {
                let value = scalar(tree, child)?;
                if let Some((_, list)) = open.last_mut() {
                    list.push(value)?;
                }
            }
            None => {
                let Some((_, list)) = open.pop() else {
                    return Ok(Zval::null());
                };
                let done = listed(list)?;
                match open.last_mut() {
                    Some((_, outer)) => outer.push(done)?,
                    None => return Ok(done),
                }
            }
        }
    }
}

/// The elements of the array at `at`, by their places.
fn children(tree: &Tree, at: usize) -> IntoIter<usize> {
    tree.children(at).collect::<Vec<_>>().into_iter()
}

/// What the value at `at` says, where it is no array.
fn scalar(tree: &Arc<Tree>, at: usize) -> PhpResult<Zval> {
    let mut said = Zval::new();
    match tree.kind(at) {
        "bool" => said.set_bool(tree.flag(at)),
        "number" => {
            let written = tree.said(at).unwrap_or_default().to_owned();
            return JsonNumber(written)
                .into_zval(false)
                .map_err(PhpException::from);
        }
        "string" => said.set_string(tree.said(at).unwrap_or_default(), false)?,
        "object" => {
            let object = JsonObject {
                tree: Arc::clone(tree),
                at,
            };
            return object.into_zval(false).map_err(PhpException::from);
        }
        _ => said.set_null(),
    }
    Ok(said)
}
