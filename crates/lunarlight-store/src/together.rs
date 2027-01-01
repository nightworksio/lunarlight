//! Several writes of a key-value store, made together or not at all.
//!
//! An application that keeps one thing over several keys, as a record and
//! the two indexes that find it, writes them in an order a later run can
//! finish where a run stopped between two. A store that can make them in
//! one step spares it that: each write is held to the versionstamp it
//! read, and either every one is made or none is.
//!
//! What was read and is not written is held as well, by a
//! [`Write::Check`]: a batch decided on a value is wrong once that value
//! has moved, whether or not the batch writes it.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_secret::REDACTED;

use crate::error::{FailedKind, StoreError};
use crate::kv::{Kv, Versionstamp, key_held, value_held};

/// One write of a batch that [`Kv::write_together`] makes with the others
/// or not at all, held to the versionstamp it expects as
/// [`Kv::set_if`] and [`Kv::delete_if`] hold one write.
#[derive(Clone, PartialEq, Eq)]
pub enum Write {
    /// Sets `key` to `value` where its versionstamp is `expected`, or where
    /// it is absent when `expected` is `None`.
    Set {
        /// The key.
        key: Vec<String>,
        /// The value it is set to.
        value: Vec<u8>,
        /// The versionstamp it is at, or `None` where it is absent.
        expected: Option<Versionstamp>,
    },
    /// Deletes `key` where its versionstamp is `expected`.
    Delete {
        /// The key.
        key: Vec<String>,
        /// The versionstamp it is at.
        expected: Versionstamp,
    },
    /// Writes nothing at `key`, and holds the batch to it: none of the
    /// others is made where its versionstamp is not `expected`, or where it
    /// is there when `expected` is `None`.
    ///
    /// The key keeps its value and its versionstamp. Of two batches that
    /// each write what the other checks, one is written at most.
    Check {
        /// The key.
        key: Vec<String>,
        /// The versionstamp it is at, or `None` where it is absent.
        expected: Option<Versionstamp>,
    },
}

/// Neither a key nor a value is shown, as a [`Pair`](crate::Pair)'s are
/// not: a key may be a token. The versionstamp is the store's own word.
impl fmt::Debug for Write {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Set { expected, .. } => f
                .debug_struct("Set")
                .field("key", &format_args!("{REDACTED}"))
                .field("value", &format_args!("{REDACTED}"))
                .field("expected", expected)
                .finish(),
            Self::Delete { expected, .. } => f
                .debug_struct("Delete")
                .field("key", &format_args!("{REDACTED}"))
                .field("expected", expected)
                .finish(),
            Self::Check { expected, .. } => f
                .debug_struct("Check")
                .field("key", &format_args!("{REDACTED}"))
                .field("expected", expected)
                .finish(),
        }
    }
}

impl Write {
    /// The key it writes, or checks.
    #[must_use]
    pub fn key(&self) -> &[String] {
        match self {
            Self::Set { key, .. } | Self::Delete { key, .. } | Self::Check { key, .. } => key,
        }
    }

    /// The versionstamp it expects its key at, or `None` where it expects
    /// the key absent.
    #[must_use]
    pub const fn expected(&self) -> Option<&Versionstamp> {
        match self {
            Self::Set { expected, .. } | Self::Check { expected, .. } => expected.as_ref(),
            Self::Delete { expected, .. } => Some(expected),
        }
    }

    /// Whether a store that makes at most `most` writes together takes
    /// `writes`, before anything is asked of it: no more of them than that,
    /// no key of no parts, which no store has an item at, and no key twice.
    ///
    /// Two writes of one key in one batch would each be held to what was
    /// read before either, and a store would answer them as it orders them,
    /// which another store orders otherwise. So a batch names each key once,
    /// on every store alike. A check counts as a write does.
    ///
    /// # Errors
    ///
    /// Refused where it takes them not, with no key quoted.
    pub fn checked(writes: &[Self], most: usize) -> Result<(), StoreError> {
        if writes.len() > most {
            return Err(match most {
                0 => StoreError::refused("the store writes no keys together"),
                _ => StoreError::refused(format!(
                    "the store writes at most {most} keys together, and was given {}",
                    writes.len()
                )),
            });
        }
        if writes.iter().any(|write| write.key().is_empty()) {
            return Err(StoreError::partless());
        }
        let mut seen = BTreeSet::new();
        if writes.iter().all(|write| seen.insert(write.key())) {
            return Ok(());
        }
        Err(StoreError::refused("a batch writes each key once"))
    }

    /// Whether every key `writes` sets is at most `most_key` bytes and every
    /// value at most `most_value`, as [`key_held`] and [`value_held`] hold one
    /// write, before anything is asked of the store. A key that is deleted or
    /// only checked is of any length, so a batch moves a record from a key that
    /// is too long to one that is not.
    ///
    /// # Errors
    ///
    /// Refused as they refuse one, where one is longer.
    pub fn held(writes: &[Self], most_key: usize, most_value: usize) -> Result<(), StoreError> {
        writes.iter().try_for_each(|write| match write {
            Self::Set { key, value, .. } => {
                key_held(key, most_key)?;
                value_held(value, most_value)
            }
            Self::Delete { .. } | Self::Check { .. } => Ok(()),
        })
    }
}

/// What a batch of writes answered.
#[derive(Clone, PartialEq, Eq)]
pub enum Together {
    /// Every write was made: the versionstamp each set gave its key, in the
    /// order of the writes, and `None` in the place of each delete and each
    /// check.
    Written(Vec<Option<Versionstamp>>),
    /// None was made, as the key of the write at `place`, counted from 0,
    /// was not at the versionstamp it expected.
    ///
    /// Where several were not, it is one of them, the first a store found.
    Moved {
        /// The place of the write in its batch.
        place: usize,
        /// Its key.
        key: Vec<String>,
    },
}

/// The key is not shown, as a write's is not.
impl fmt::Debug for Together {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Written(versionstamps) => f.debug_tuple("Written").field(versionstamps).finish(),
            Self::Moved { place, .. } => f
                .debug_struct("Moved")
                .field("place", place)
                .field("key", &format_args!("{REDACTED}"))
                .finish(),
        }
    }
}

impl Together {
    /// That the write at `place` of `writes` was not at what it expected,
    /// where there is one at `place`.
    #[must_use]
    pub fn moved(writes: &[Write], place: usize) -> Option<Self> {
        let write = writes.get(place)?;
        Some(Self::Moved {
            place,
            key: write.key().to_vec(),
        })
    }

    /// Makes `writes` together where `kv` makes as many: `Some` of whether
    /// they were made, `false` where a key was not at what was expected of
    /// it, and `None` where the store refuses the batch, as one does that
    /// makes no writes together, or fewer.
    ///
    /// It is for a caller that has an order to write them in, one after
    /// another, where they cannot be made together: `None` sends it there,
    /// and a batch refused for what it holds is refused there again.
    ///
    /// # Errors
    ///
    /// As [`Kv::write_together`], but for what is refused. A store that became
    /// unreachable may have kept every write all the same.
    pub async fn made<K: Kv + ?Sized>(
        kv: &K,
        writes: Vec<Write>,
    ) -> Result<Option<bool>, StoreError> {
        match kv.write_together(writes).await {
            Ok(written) => Ok(Some(matches!(written, Self::Written(_)))),
            Err(error) if error.failed() == FailedKind::Refused => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// That the first of `writes` whose key `kv` reads at another
    /// versionstamp than it expects was not at it, or `None` where each is
    /// at what it expects by now.
    ///
    /// It is for a store whose host refused a batch and did not say which
    /// write it refused it for: each key is read after, so another writer
    /// may have moved it in between, and the one named may be another than
    /// the one the host refused. A key at a versionstamp never comes back
    /// to it, as none is given out again, so where every key reads as
    /// expected the one refused was absent and was made and deleted again.
    ///
    /// # Errors
    ///
    /// As [`Kv::get`] is refused.
    pub async fn found<K: Kv + ?Sized>(
        kv: &K,
        writes: &[Write],
    ) -> Result<Option<Self>, StoreError> {
        for (place, write) in writes.iter().enumerate() {
            let held = kv.get(write.key()).await?;
            if held.as_ref().map(|held| &held.versionstamp) != write.expected() {
                return Ok(Self::moved(writes, place));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::MemoryKv;
    use crate::testing::{a_credential, now};

    fn set(name: &str, expected: Option<&str>) -> Write {
        Write::Set {
            key: vec!["n".to_owned(), name.to_owned()],
            value: name.as_bytes().to_vec(),
            expected: expected.map(|stamp| Versionstamp(stamp.to_owned())),
        }
    }

    fn delete(name: &str, expected: &str) -> Write {
        Write::Delete {
            key: vec!["n".to_owned(), name.to_owned()],
            expected: Versionstamp(expected.to_owned()),
        }
    }

    fn check(name: &str, expected: Option<&str>) -> Write {
        Write::Check {
            key: vec!["n".to_owned(), name.to_owned()],
            expected: expected.map(|stamp| Versionstamp(stamp.to_owned())),
        }
    }

    #[test]
    fn a_write_names_its_key_and_what_it_expects() {
        let made = set("a", None);
        assert_eq!(made.key(), ["n", "a"]);
        assert_eq!(made.expected(), None);
        let replaced = set("a", Some("4"));
        assert_eq!(replaced.expected(), Some(&Versionstamp("4".to_owned())));
        let deleted = delete("b", "7");
        assert_eq!(deleted.key(), ["n", "b"]);
        assert_eq!(deleted.expected(), Some(&Versionstamp("7".to_owned())));
        let checked = check("c", Some("8"));
        assert_eq!(checked.key(), ["n", "c"]);
        assert_eq!(checked.expected(), Some(&Versionstamp("8".to_owned())));
        assert_eq!(check("c", None).expected(), None);
    }

    #[test]
    fn a_batch_is_taken_up_to_what_a_store_writes_together_and_with_each_key_once() {
        let three = [set("a", None), delete("b", "1"), set("c", Some("2"))];
        assert_eq!(Write::checked(&three, 3), Ok(()));
        assert_eq!(Write::checked(&[], 0), Ok(()));
        let none = Write::checked(&three[..1], 0).unwrap_err();
        assert_eq!(none.failed(), FailedKind::Refused);
        assert_eq!(none.reason(), "the store writes no keys together");
        let more = Write::checked(&three, 2).unwrap_err();
        assert_eq!(
            more.reason(),
            "the store writes at most 2 keys together, and was given 3"
        );
        let twice = [set("a", None), delete("b", "1"), delete("a", "2")];
        let twice = Write::checked(&twice, 3).unwrap_err();
        assert_eq!(twice.failed(), FailedKind::Refused);
        assert_eq!(twice.reason(), "a batch writes each key once");
        // A check is one of the batch, and of its keys.
        let checked = [set("a", None), check("b", None)];
        assert_eq!(Write::checked(&checked, 2), Ok(()));
        assert!(Write::checked(&checked, 1).is_err());
        let checked = [set("a", None), check("a", None)];
        assert!(Write::checked(&checked, 2).is_err());
        let partless = Write::Set {
            key: Vec::new(),
            value: Vec::new(),
            expected: None,
        };
        let refused = Write::checked(&[set("a", None), partless], 3).unwrap_err();
        assert_eq!(refused, StoreError::partless());
    }

    #[test]
    fn what_a_batch_sets_is_held_to_the_longest_key_and_the_largest_value_of_its_store() {
        // Each key is two parts of a byte, and so four bytes, and each value
        // is one.
        let both = [set("a", None), delete("b", "1")];
        assert_eq!(Write::held(&both, 4, 1), Ok(()));
        assert_eq!(Write::held(&both[1..], 4, 0), Ok(()));
        // A key that is deleted or only checked is of any length.
        assert_eq!(Write::held(&both[1..], 0, 0), Ok(()));
        let checked = [check("c", None)];
        assert_eq!(Write::held(&checked, 0, 0), Ok(()));
        for (writes, most_key, most_value, why) in [
            (&both[..1], 3, 1, "the key is longer than the 3 bytes"),
            (&both[..], 3, 1, "the key is longer than the 3 bytes"),
            (&both[..], 4, 0, "the value is larger than the 0 bytes"),
        ] {
            let refused = Write::held(writes, most_key, most_value).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused);
            assert!(refused.reason().starts_with(why), "{refused}");
        }
    }

    #[test]
    fn the_write_found_moved_is_the_first_whose_key_is_not_at_what_it_expects() {
        let kv = MemoryKv::new();
        let at = |name: &str| vec!["n".to_owned(), name.to_owned()];
        let a = now(kv.set_if(&at("a"), b"a".to_vec(), None))
            .unwrap()
            .unwrap();
        let b = now(kv.set_if(&at("b"), b"b".to_vec(), None))
            .unwrap()
            .unwrap();
        let held = [
            set("a", Some(a.0.as_str())),
            delete("b", &b.0),
            set("c", None),
        ];
        assert_eq!(now(Together::found(&kv, &held)), Ok(None));
        let moved = [
            set("a", Some(a.0.as_str())),
            set("b", None),
            delete("c", "9"),
        ];
        let found = now(Together::found(&kv, &moved)).unwrap();
        assert_eq!(found, Together::moved(&moved, 1));
        assert_eq!(
            found,
            Some(Together::Moved {
                place: 1,
                key: at("b")
            })
        );
        assert_eq!(Together::moved(&moved, 3), None);
        let checked = [check("a", Some(a.0.as_str())), check("c", None)];
        assert_eq!(now(Together::found(&kv, &checked)), Ok(None));
        let absent = [check("a", None)];
        let found = now(Together::found(&kv, &absent)).unwrap();
        assert_eq!(found, Together::moved(&absent, 0));
    }

    #[test]
    fn neither_a_key_nor_a_value_of_a_batch_is_printed() {
        let credential = a_credential();
        let key = vec!["sessions".to_owned(), credential.clone()];
        let write = Write::Set {
            key: key.clone(),
            value: credential.clone().into_bytes(),
            expected: Some(Versionstamp("3".to_owned())),
        };
        assert_eq!(
            format!("{write:?}"),
            r#"Set { key: [REDACTED], value: [REDACTED], expected: Some(Versionstamp("3")) }"#
        );
        let deleted = Write::Delete {
            key: key.clone(),
            expected: Versionstamp("3".to_owned()),
        };
        assert_eq!(
            format!("{deleted:?}"),
            r#"Delete { key: [REDACTED], expected: Versionstamp("3") }"#
        );
        let checked = Write::Check {
            key: key.clone(),
            expected: None,
        };
        assert_eq!(
            format!("{checked:?}"),
            "Check { key: [REDACTED], expected: None }"
        );
        let moved = Together::Moved { place: 2, key };
        assert_eq!(format!("{moved:?}"), "Moved { place: 2, key: [REDACTED] }");
        let written = Together::Written(vec![Some(Versionstamp("4".to_owned())), None]);
        assert_eq!(
            format!("{written:?}"),
            r#"Written([Some(Versionstamp("4")), None])"#
        );
    }
}
