//! Two maps merged by their keys, over the map both started from.

use std::collections::{BTreeMap, BTreeSet};

/// One of the two sides of a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// The side the merge is made for.
    Ours,
    /// The side that is merged in.
    Theirs,
}

impl Side {
    /// Both sides, ours first.
    pub const ALL: [Self; 2] = [Self::Ours, Self::Theirs];

    /// The side's name, in lower case: `ours` or `theirs`, the same in
    /// every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ours => "ours",
            Self::Theirs => "theirs",
        }
    }

    /// The other side.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Ours => Self::Theirs,
            Self::Theirs => Self::Ours,
        }
    }
}

/// What tells a merge whether a side changed a key, and whether two sides
/// came to the same value.
///
/// A merge holds three maps and decides by two questions alone, so what a
/// value is, and what it means for one to have changed, is the caller's:
/// `K` is a key, `B` what the base holds for it, and `V` what a side
/// holds.
///
/// The base need not hold values. Where it holds a digest of each value as
/// it was, `B` is the digest, and the caller's judge answers
/// [`changed`](Self::changed) by the digest of the side's value: a merge
/// then needs no copy of what both sides started from.
pub trait Judge<K, B, V> {
    /// Whether a side changed `key`: `base` is what the base holds for it,
    /// and `side` what the side does, each `None` where it holds nothing.
    ///
    /// A merge never asks about a key neither holds: nothing became
    /// nothing, which is no change.
    fn changed(&self, key: &K, base: Option<&B>, side: Option<&V>) -> bool;

    /// Whether two sides that both changed a key came to the same value, so
    /// that there is nothing to choose between them.
    fn same(&self, a: &V, b: &V) -> bool;
}

/// The judge of a base that holds values as the sides do: a side changed a
/// key where what it holds is not equal to what the base holds, and two
/// sides came to the same value where theirs are equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Equal;

impl<K, V: PartialEq> Judge<K, V, V> for Equal {
    fn changed(&self, _: &K, base: Option<&V>, side: Option<&V>) -> bool {
        base != side
    }

    fn same(&self, a: &V, b: &V) -> bool {
        a == b
    }
}

/// How two sides disagree about a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ConflictKind {
    /// The base holds the key, and each side changed it to another value.
    BothEdited,
    /// The base holds the key, one side changed its value and the other
    /// removed it.
    EditedAndDeleted {
        /// The side that removed it.
        deleted: Side,
    },
    /// The base does not hold the key, and each side added it with another
    /// value.
    BothAdded,
}

impl ConflictKind {
    /// The kind's name, in `snake_case`: `both_edited`,
    /// `edited_and_deleted` or `both_added`, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BothEdited => "both_edited",
            Self::EditedAndDeleted { .. } => "edited_and_deleted",
            Self::BothAdded => "both_added",
        }
    }

    /// The side that removed the key, where one did.
    #[must_use]
    pub const fn deleted(self) -> Option<Side> {
        match self {
            Self::EditedAndDeleted { deleted } => Some(deleted),
            Self::BothEdited | Self::BothAdded => None,
        }
    }

    /// The same kind seen from the other side: the conflict a merge names
    /// when ours and theirs change places.
    #[must_use]
    pub const fn swapped(self) -> Self {
        match self {
            Self::EditedAndDeleted { deleted } => Self::EditedAndDeleted {
                deleted: deleted.other(),
            },
            Self::BothEdited | Self::BothAdded => self,
        }
    }
}

/// A key both sides changed, to values that are not the same.
///
/// It holds what each of the three maps holds for the key, `None` where
/// one holds nothing, so that whoever settles it has everything the merge
/// had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict<K, B, V> {
    /// The key.
    pub key: K,
    /// What the base holds for it.
    pub base: Option<B>,
    /// What ours holds for it.
    pub ours: Option<V>,
    /// What theirs holds for it.
    pub theirs: Option<V>,
    /// How the sides disagree.
    pub kind: ConflictKind,
}

/// Two maps merged: every key the sides agree on, and every key they do
/// not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged<K, B, V> {
    /// Every key that is settled, with its value. A key in
    /// [`conflicts`](Self::conflicts) is not here: no side's value is taken
    /// for it until somebody chooses.
    pub merged: BTreeMap<K, V>,
    /// Every key the sides disagree on, in the order of the keys.
    pub conflicts: Vec<Conflict<K, B, V>>,
}

impl<K, B, V> Merged<K, B, V> {
    /// Whether the sides disagree on no key, so that
    /// [`merged`](Self::merged) is the whole merge.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.conflicts.is_empty()
    }
}

/// `ours` and `theirs` merged over `base`, the map both started from, as
/// `judge` tells a change.
///
/// For each key any of the three holds:
///
/// - where neither side changed it, it is as ours holds it;
/// - where one side changed it, it is as that side holds it, so a value one
///   side edited, a key one side added and a key one side removed each
///   survive;
/// - where both changed it and came to the same, both removing it or both
///   holding values the judge calls the same, it is as ours holds it;
/// - where both changed it otherwise, it is a [`Conflict`], and no value is
///   taken for it.
///
/// A merge of a map with itself over itself is that map, and a merge with
/// ours and theirs in each other's place settles the same keys and names
/// the same conflicts, each seen from the other side.
///
/// ```
/// use std::collections::{BTreeMap, BTreeSet};
///
/// use lunarlight_merge::{ConflictKind, Equal, merge};
///
/// let base = BTreeMap::from([("colour", "red"), ("size", "small")]);
/// let ours = BTreeMap::from([("colour", "blue"), ("size", "small")]);
/// let theirs = BTreeMap::from([("colour", "green"), ("size", "large")]);
///
/// let merged = merge(&base, &ours, &theirs, &Equal);
/// assert_eq!(merged.merged, BTreeMap::from([("size", "large")]));
/// assert_eq!(merged.conflicts[0].key, "colour");
/// assert_eq!(merged.conflicts[0].kind, ConflictKind::BothEdited);
/// ```
#[must_use]
pub fn merge<K, B, V>(
    base: &BTreeMap<K, B>,
    ours: &BTreeMap<K, V>,
    theirs: &BTreeMap<K, V>,
    judge: &impl Judge<K, B, V>,
) -> Merged<K, B, V>
where
    K: Ord + Clone,
    B: Clone,
    V: Clone,
{
    let mut merged = BTreeMap::new();
    let mut conflicts = Vec::new();
    let keys: BTreeSet<&K> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();
    for key in keys {
        let held = Held {
            base: base.get(key),
            ours: ours.get(key),
            theirs: theirs.get(key),
        };
        match held.settled(key, judge) {
            Ok(Some(value)) => {
                merged.insert(key.clone(), value.clone());
            }
            Ok(None) => {}
            Err(kind) => conflicts.push(Conflict {
                key: key.clone(),
                base: held.base.cloned(),
                ours: held.ours.cloned(),
                theirs: held.theirs.cloned(),
                kind,
            }),
        }
    }
    Merged { merged, conflicts }
}

/// What each of the three maps holds for one key.
struct Held<'a, B, V> {
    base: Option<&'a B>,
    ours: Option<&'a V>,
    theirs: Option<&'a V>,
}

impl<'a, B, V> Held<'a, B, V> {
    /// The value the key is settled as, `None` where it is settled as
    /// removed, or how the sides disagree about it.
    fn settled<K>(
        &self,
        key: &K,
        judge: &impl Judge<K, B, V>,
    ) -> Result<Option<&'a V>, ConflictKind> {
        // Nothing that became nothing is no change, whatever the judge
        // would say of it: so a key a side is said to have changed is one
        // the base or that side holds.
        let changed = |side: Option<&V>| {
            (self.base.is_some() || side.is_some()) && judge.changed(key, self.base, side)
        };
        match (changed(self.ours), changed(self.theirs)) {
            (_, false) => Ok(self.ours),
            (false, true) => Ok(self.theirs),
            (true, true) => match (self.ours, self.theirs) {
                (None, None) => Ok(None),
                (Some(ours), Some(theirs)) if judge.same(ours, theirs) => Ok(Some(ours)),
                (Some(_), Some(_)) if self.base.is_some() => Err(ConflictKind::BothEdited),
                (Some(_), Some(_)) => Err(ConflictKind::BothAdded),
                (None, Some(_)) => Err(ConflictKind::EditedAndDeleted {
                    deleted: Side::Ours,
                }),
                (Some(_), None) => Err(ConflictKind::EditedAndDeleted {
                    deleted: Side::Theirs,
                }),
            },
        }
    }
}

#[cfg(test)]
mod tests;
