//! `Lunarlight\Merge\Keyed`, the `Merged` it answers, and a `Conflict` of
//! one.

use std::collections::BTreeMap;

use ext_php_rs::binary::Binary;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, ZendStr, Zval};
use lunarlight_merge::{Judge, merge};

use super::{Kind, Side};
use crate::failure;

/// The arrays a value may be nested within. A value is read, compared and
/// written back by a function that calls itself for each array within it,
/// so the depth is bounded: PHP nests arrays as deep as its memory goes,
/// and the stack of a thread does not.
const MOST_DEPTH: usize = 128;

/// What a value is, said where one is none.
const NOT_A_VALUE: &str = "a value is null, a boolean, a number, a string or an array of them";

/// A key of an array, as the bytes PHP's `(string)` writes it as.
type Key = Vec<u8>;

/// A value of PHP, read out of the request so a merge can hold it: what a
/// map holds for a key.
///
/// An array whose keys are 0, 1, 2 and so on is a list, and any other a
/// map, as PHP itself tells them apart when it writes JSON. A map keeps the
/// order it was written in, which is the order it is handed back in, and
/// is the same as another whatever the order of either.
#[derive(Clone)]
enum Seen {
    Null,
    Truth(bool),
    Whole(i64),
    Real(f64),
    Text(Vec<u8>),
    List(Vec<Self>),
    Map(Vec<(Key, Self)>),
}

impl Seen {
    /// `value` read, within `depth` arrays.
    fn read(value: &Zval, depth: usize) -> Result<Self, PhpException> {
        let value = value.dereference();
        if value.is_null() {
            return Ok(Self::Null);
        }
        if let Some(truth) = value.bool() {
            return Ok(Self::Truth(truth));
        }
        if let Some(whole) = value.long() {
            return Ok(Self::Whole(whole));
        }
        if let Some(real) = value.double() {
            return Ok(Self::Real(real));
        }
        if let Some(text) = value.binary_slice::<u8>() {
            return Ok(Self::Text(text.to_vec()));
        }
        let array = value
            .array()
            .ok_or_else(|| failure::type_error(NOT_A_VALUE))?;
        if depth == MOST_DEPTH {
            let deep = format!("a value is within at most {MOST_DEPTH} arrays");
            return Err(failure::value_error(deep));
        }
        if array.has_sequential_keys() {
            let items = array.values().map(|item| Self::read(item, depth + 1));
            return Ok(Self::List(items.collect::<Result<_, _>>()?));
        }
        let mut entries = Vec::with_capacity(array.len());
        for (key, value) in array {
            entries.push((key_bytes(&key), Self::read(value, depth + 1)?));
        }
        Ok(Self::Map(entries))
    }

    /// Whether `self` and `other` are the same value: the same `null`,
    /// boolean, number or string, lists of the same values in the same
    /// order, or maps of the same keys with the same values, in any order.
    /// An integer is no float, and a float is the same as another by its
    /// bits.
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Truth(one), Self::Truth(other)) => one == other,
            (Self::Whole(one), Self::Whole(other)) => one == other,
            (Self::Real(one), Self::Real(other)) => one.to_bits() == other.to_bits(),
            (Self::Text(one), Self::Text(other)) => one == other,
            (Self::List(one), Self::List(other)) => {
                let mut pairs = one.iter().zip(other);
                one.len() == other.len() && pairs.all(|(one, other)| one.same(other))
            }
            (Self::Map(one), Self::Map(other)) => {
                let (one, other) = (sorted(one), sorted(other));
                let mut pairs = one.iter().zip(&other);
                one.len() == other.len()
                    && pairs.all(|(one, other)| one.0 == other.0 && one.1.same(&other.1))
            }
            _ => false,
        }
    }

    /// The value of PHP it is.
    fn written(&self) -> Result<Zval, PhpException> {
        let mut value = Zval::new();
        match self {
            Self::Null => value.set_null(),
            Self::Truth(truth) => value.set_bool(*truth),
            Self::Whole(whole) => value.set_long(*whole),
            Self::Real(real) => value.set_double(*real),
            Self::Text(text) => value.set_binary(text.clone()),
            Self::List(items) => {
                let mut list = ZendHashTable::new();
                for item in items {
                    list.push(item.written()?)?;
                }
                value.set_hashtable(list);
            }
            Self::Map(entries) => {
                value.set_hashtable(map(entries.iter().map(|(key, held)| (key, held)))?);
            }
        }
        Ok(value)
    }
}

/// The entries of a map in the order of their keys.
fn sorted(entries: &[(Key, Seen)]) -> Vec<&(Key, Seen)> {
    let mut sorted: Vec<_> = entries.iter().collect();
    sorted.sort_by(|one, other| one.0.cmp(&other.0));
    sorted
}

/// The bytes of an array's key, as PHP's `(string)` writes it. A key of
/// PHP's own holds bytes, which may be no text; any other is written as
/// it reads.
fn key_bytes(key: &ArrayKey<'_>) -> Key {
    match key {
        ArrayKey::ZendString(text) => text.as_bytes().to_vec(),
        other => other.to_string().into_bytes(),
    }
}

/// The array of `entries`, each under its key as PHP keeps one: a key
/// that reads as an integer is that integer.
fn map<'e>(
    entries: impl Iterator<Item = (&'e Key, &'e Seen)>,
) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut array = ZendHashTable::new();
    for (key, held) in entries {
        let key = ZendStr::new(key, false);
        array.insert(ArrayKey::from(&key), held.written()?)?;
    }
    Ok(array)
}

/// The map `given` is, by its keys.
fn held(given: &ZendHashTable) -> Result<BTreeMap<Key, Seen>, PhpException> {
    let mut held = BTreeMap::new();
    for (key, value) in given {
        held.insert(key_bytes(&key), Seen::read(value, 0)?);
    }
    Ok(held)
}

/// The judge of a base that holds values as the sides do: a side changed a
/// key where what it holds is not the same value as what the base holds.
struct Alike;

impl Judge<Key, Seen, Seen> for Alike {
    fn changed(&self, _: &Key, base: Option<&Seen>, side: Option<&Seen>) -> bool {
        // Where one holds the key and the other does not, the side changed
        // it. A merge asks about no key neither holds.
        let both = base.zip(side);
        both.is_none_or(|(base, side)| !base.same(side))
    }

    fn same(&self, a: &Seen, b: &Seen) -> bool {
        a.same(b)
    }
}

/// What a side holds for a key where the base holds digests: the value,
/// and the digest its caller made of it.
#[derive(Clone)]
struct Digested {
    digest: Vec<u8>,
    value: Seen,
}

/// The judge of a base that holds the digest of each value as it was: a
/// side changed a key where its value's digest is not the base's, and two
/// values are the same where their digests are.
struct ByDigest;

impl Judge<Key, Vec<u8>, Digested> for ByDigest {
    fn changed(&self, _: &Key, base: Option<&Vec<u8>>, side: Option<&Digested>) -> bool {
        base != side.map(|side| &side.digest)
    }

    fn same(&self, a: &Digested, b: &Digested) -> bool {
        a.digest == b.digest
    }
}

/// What `side` is said to hold for each key, by `values`, with the digest
/// `digests` holds for it.
///
/// # Errors
///
/// A `TypeError` where a digest is no string, and a `ValueError` where the
/// keys of the two are not the same.
fn digested(
    side: &str,
    values: &ZendHashTable,
    digests: &ZendHashTable,
) -> Result<BTreeMap<Key, Digested>, PhpException> {
    let mut read = digests_of(digests)?;
    let apart = format!("{side} has a digest for each key it holds, and no other");
    let apart = failure::value_error(apart);
    if read.len() != values.len() {
        return Err(apart);
    }
    let mut held = BTreeMap::new();
    for (key, value) in values {
        let key = key_bytes(&key);
        let Some(digest) = read.remove(&key) else {
            return Err(apart);
        };
        let value = Seen::read(value, 0)?;
        held.insert(key, Digested { digest, value });
    }
    Ok(held)
}

/// The digests `given` holds, by their keys.
///
/// # Errors
///
/// A `TypeError` where one is no string.
fn digests_of(given: &ZendHashTable) -> Result<BTreeMap<Key, Vec<u8>>, PhpException> {
    let mut digests = BTreeMap::new();
    for (key, digest) in given {
        let digest = digest
            .binary_slice::<u8>()
            .ok_or_else(|| failure::type_error("a digest is a string"))?;
        digests.insert(key_bytes(&key), digest.to_vec());
    }
    Ok(digests)
}

/// Merges two maps by their keys, over the map both started from.
#[php_class]
#[php(name = "Lunarlight\\Merge\\Keyed")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Keyed;

#[php_impl]
impl Keyed {
    /// `ours` and `theirs` merged over `base`, each an array of values by
    /// their keys: a key one side changed is as that side holds it, and a
    /// key both changed to values that are not the same is a conflict.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a value is none, and a `ValueError` where one is
    /// within more arrays than are read.
    #[php(sensitive(base, ours, theirs))]
    pub fn merge(
        base: &ZendHashTable,
        ours: &ZendHashTable,
        theirs: &ZendHashTable,
    ) -> Result<Merged, PhpException> {
        let merged = merge(&held(base)?, &held(ours)?, &held(theirs)?, &Alike);
        Ok(Merged {
            merged: merged.merged.into_iter().collect(),
            conflicts: merged
                .conflicts
                .into_iter()
                .map(|conflict| Conflict {
                    key: conflict.key,
                    kind: conflict.kind,
                    base: conflict.base,
                    ours: conflict.ours,
                    theirs: conflict.theirs,
                })
                .collect(),
        })
    }

    /// `ours` and `theirs` merged over a base that holds no values: `base`
    /// holds the digest of each value as it was, `mine` the digest of each
    /// value ours holds and `yours` of each theirs holds, by the same keys
    /// and made the same way. A side changed a key where its digest is not
    /// the base's, and two values are the same where their digests are. A
    /// conflict answers the base's digest for its base.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a value is none or a digest is no string, and a
    /// `ValueError` where a side's digests are not of the keys it holds, or
    /// a value is within more arrays than are read.
    #[php(sensitive(base, ours, theirs, mine, yours))]
    pub fn digested(
        base: &ZendHashTable,
        ours: &ZendHashTable,
        theirs: &ZendHashTable,
        mine: &ZendHashTable,
        yours: &ZendHashTable,
    ) -> Result<Merged, PhpException> {
        let base = digests_of(base)?;
        let ours = digested("ours", ours, mine)?;
        let theirs = digested("theirs", theirs, yours)?;
        let merged = merge(&base, &ours, &theirs, &ByDigest);
        let value = |held: Digested| held.value;
        Ok(Merged {
            merged: merged
                .merged
                .into_iter()
                .map(|(key, held)| (key, held.value))
                .collect(),
            conflicts: merged
                .conflicts
                .into_iter()
                .map(|conflict| Conflict {
                    key: conflict.key,
                    kind: conflict.kind,
                    base: conflict.base.map(Seen::Text),
                    ours: conflict.ours.map(value),
                    theirs: conflict.theirs.map(value),
                })
                .collect(),
        })
    }
}

/// Two maps merged: every key the sides agree on, and every key they do
/// not. What it holds is behind `merged()` and `conflicts()`, as a map may
/// hold what its owner keeps to themselves. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Merge\\Merged")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Merged {
    merged: Vec<(Key, Seen)>,
    conflicts: Vec<Conflict>,
}

#[php_impl]
impl Merged {
    /// Whether the sides agree on every key.
    #[php(getter)]
    pub fn get_clean(&self) -> bool {
        self.conflicts.is_empty()
    }

    /// Every key that is settled, with its value, in the order of the
    /// keys' bytes. A key in `conflicts()` is not here: no side's value is
    /// taken for it until somebody chooses.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn merged(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        map(self.merged.iter().map(|(key, held)| (key, held)))
    }

    /// Every key the sides disagree on, in the order of the keys' bytes.
    pub fn conflicts(&self) -> Vec<Conflict> {
        self.conflicts.clone()
    }
}

/// A key both sides changed, to values that are not the same, with what
/// each of the three maps holds for it. The key and the values are behind
/// methods. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Merge\\Conflict")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Conflict {
    key: Key,
    kind: lunarlight_merge::ConflictKind,
    base: Option<Seen>,
    ours: Option<Seen>,
    theirs: Option<Seen>,
}

#[php_impl]
impl Conflict {
    /// How the sides disagree.
    ///
    /// # Errors
    ///
    /// None in practice: a kind of the crate's that PHP has no case for.
    #[php(getter)]
    pub fn get_kind(&self) -> Result<Kind, PhpException> {
        Kind::of(self.kind)
    }

    /// The side that removed the key, for `Kind::EditedAndDeleted` alone:
    /// that side holds nothing for it.
    #[php(getter)]
    pub fn get_deleted(&self) -> Option<Side> {
        self.kind.deleted().map(Side::of)
    }

    /// The key, as the string PHP writes it as.
    pub fn key(&self) -> Binary<u8> {
        Binary::from(self.key.clone())
    }

    /// What the base holds for the key: its value, or its digest where the
    /// base holds digests. `null` for `Kind::BothAdded`, where it holds
    /// nothing.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the value.
    pub fn base(&self) -> Result<Zval, PhpException> {
        written(self.base.as_ref())
    }

    /// What ours holds for the key, and `null` where ours removed it.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the value.
    pub fn ours(&self) -> Result<Zval, PhpException> {
        written(self.ours.as_ref())
    }

    /// What theirs holds for the key, and `null` where theirs removed it.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the value.
    pub fn theirs(&self) -> Result<Zval, PhpException> {
        written(self.theirs.as_ref())
    }
}

/// The value of PHP `held` is, and `null` where nothing is held.
fn written(held: Option<&Seen>) -> Result<Zval, PhpException> {
    held.map_or_else(|| Ok(Zval::null()), Seen::written)
}
