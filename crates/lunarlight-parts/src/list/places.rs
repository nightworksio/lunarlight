//! Where the row of each key is.

use std::collections::HashMap;
use std::collections::hash_map::{Entry, RandomState};
use std::hash::BuildHasher;

/// The place of each key of a list, found by the key's hash.
///
/// It holds no key of its own, as a list of a million rows would then hold
/// each twice: every question is asked beside the keys it was made of.
#[derive(Debug, Clone)]
pub(super) struct Places<S = RandomState> {
    hasher: S,
    /// The place of the first key of each hash.
    first: HashMap<u64, usize>,
    /// The places of the keys whose hash another has before them, which is
    /// next to none of them.
    others: Vec<usize>,
}

impl<S: BuildHasher> Places<S> {
    /// The place of each of `keys`, or the place of the first that is there
    /// before it.
    pub(super) fn new(keys: &[String], hasher: S) -> Result<Self, usize> {
        let mut places = Self {
            hasher,
            first: HashMap::with_capacity(keys.len()),
            others: Vec::new(),
        };
        for (at, key) in keys.iter().enumerate() {
            let hash = places.hasher.hash_one(key.as_str());
            if places.hashed(keys, key, hash).is_some() {
                return Err(at);
            }
            match places.first.entry(hash) {
                Entry::Vacant(free) => {
                    free.insert(at);
                }
                Entry::Occupied(_) => places.others.push(at),
            }
        }
        Ok(places)
    }

    /// The place of `key` among `keys`, those the places were made of.
    pub(super) fn of(&self, keys: &[String], key: &str) -> Option<usize> {
        self.hashed(keys, key, self.hasher.hash_one(key))
    }

    /// The place of `key`, whose hash is `hash`.
    fn hashed(&self, keys: &[String], key: &str, hash: u64) -> Option<usize> {
        let first = self.first.get(&hash)?;
        let mut places = std::iter::once(first).chain(&self.others).copied();
        places.find(|at| keys.get(*at).is_some_and(|one| one == key))
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasherDefault, Hasher};

    use super::*;

    /// A hasher by which every key has one hash.
    #[derive(Default)]
    struct Same;

    impl Hasher for Same {
        fn finish(&self) -> u64 {
            0
        }

        fn write(&mut self, _: &[u8]) {}
    }

    fn keys(text: &str) -> Vec<String> {
        text.chars().map(String::from).collect()
    }

    /// Holds the places `hasher` makes to the keys they are of.
    fn finds(hasher: impl BuildHasher + Clone + std::fmt::Debug) {
        let abc = keys("abc");
        let places = Places::new(&abc, hasher.clone()).unwrap();
        let of = |key| places.of(&abc, key);
        assert_eq!([of("a"), of("b"), of("c")], [Some(0), Some(1), Some(2)]);
        assert_eq!(of("d"), None);
        assert_eq!(Places::new(&keys("abcb"), hasher.clone()).unwrap_err(), 3);
        assert_eq!(Places::new(&keys("aa"), hasher).unwrap_err(), 1);
    }

    #[test]
    fn a_key_is_found_by_its_hash() {
        finds(RandomState::new());
    }

    #[test]
    fn keys_of_one_hash_are_told_apart() {
        finds(BuildHasherDefault::<Same>::default());
    }
}
