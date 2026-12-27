//! Lists in which nothing stands twice.

use std::collections::BTreeMap;

use crate::error::Kind;

/// The members `listed` by their names, or the refusal of a name that is
/// written twice, or of the first member that is none.
///
/// Whoever carries a file may write a list as long as the file, so a name is
/// looked up among those before it and not held to each of them.
pub(crate) fn each_once<N: Ord, M>(
    listed: impl Iterator<Item = Result<(N, M), Kind>>,
) -> Result<BTreeMap<N, M>, Kind> {
    let mut members = BTreeMap::new();
    for member in listed {
        let (name, member) = member?;
        if members.insert(name, member).is_some() {
            return Err(Kind::Malformed);
        }
    }
    Ok(members)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::cmp::Ordering;

    use super::*;

    /// A name that counts how often it is held to another.
    #[derive(PartialEq, Eq)]
    struct Counted<'a>(u32, &'a Cell<u32>);

    impl PartialOrd for Counted<'_> {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for Counted<'_> {
        fn cmp(&self, other: &Self) -> Ordering {
            self.1.set(self.1.get().saturating_add(1));
            self.0.cmp(&other.0)
        }
    }

    #[test]
    fn a_long_list_is_not_held_to_itself() {
        let count = Cell::new(0);
        assert!(Counted(0, &count) < Counted(1, &count));
        assert_eq!(count.replace(0), 1);
        let names = (0..4096).map(|name| Ok((Counted(name, &count), ())));
        assert_eq!(each_once(names).map(|names| names.len()), Ok(4096));
        // Each to each would be eight million.
        assert!(count.get() < 4096 * 64, "{}", count.get());
    }

    #[test]
    fn a_name_that_stands_twice_and_a_member_that_is_none_are_refused() {
        let listed = |names: &[&'static str]| {
            each_once(names.iter().map(|name| match *name {
                "" => Err(Kind::KeyId),
                name => Ok((name, name.len())),
            }))
        };
        let both = BTreeMap::from([("a", 1), ("bc", 2)]);
        assert_eq!(listed(&["bc", "a"]), Ok(both));
        assert_eq!(listed(&["a", "bc", "a"]), Err(Kind::Malformed));
        assert_eq!(listed(&["a", "", "a"]), Err(Kind::KeyId));
    }
}
