//! How an allow-list is read, whatever it lists.
//!
//! [`Hosts`](crate::Hosts) and [`Origins`](crate::Origins) are each a set of
//! entries in the form they are matched in. Both refuse the same two
//! mistakes the same way, so the rule is here once: an entry that is not
//! what the list holds is refused by its place, and so is a `*`.

use std::collections::BTreeSet;

/// The entries of `listed`, each in the form `form` gives it, or the place
/// of the first that has none, the first being 1.
///
/// An entry is refused by where it stands and not by what it says: one that
/// is not what the list holds may be a whole URL, and a URL may carry a
/// credential.
pub(crate) fn read<S: AsRef<str>>(
    listed: impl IntoIterator<Item = S>,
    form: impl Fn(&str) -> Option<String>,
) -> Result<BTreeSet<String>, usize> {
    listed
        .into_iter()
        .enumerate()
        .map(|(at, given)| entry(given.as_ref(), &form).ok_or(at.saturating_add(1)))
        .collect()
}

/// `given` in the form `form` gives it, where it is an entry of a list.
///
/// A `*` is refused before it is read: a URL's host may hold one, so an
/// entry written as a wildcard would be read as that one odd name, and sit
/// in the list matching nothing while its owner believes it matches many.
pub(crate) fn entry(given: &str, form: impl Fn(&str) -> Option<String>) -> Option<String> {
    if given.contains('*') {
        return None;
    }
    form(given)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upper(given: &str) -> Option<String> {
        (!given.is_empty()).then(|| given.to_uppercase())
    }

    #[test]
    fn each_entry_is_read_into_its_form_once() {
        let listed = read(["b", "a", "B"], upper).unwrap();
        assert_eq!(listed.into_iter().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(read(Vec::<String>::new(), upper), Ok(BTreeSet::new()));
    }

    #[test]
    fn the_first_entry_that_is_none_is_refused_by_its_place() {
        assert_eq!(read(["", "a"], upper), Err(1));
        assert_eq!(read(["a", "b", "", ""], upper), Err(3));
        assert_eq!(read(["a", "*.b"], upper), Err(2));
    }

    #[test]
    fn a_star_is_no_entry_wherever_it_stands() {
        assert_eq!(entry("a", upper).as_deref(), Some("A"));
        for starred in ["*", "*.a", "a.*", "a*b"] {
            assert_eq!(entry(starred, upper), None, "{starred}");
        }
        assert_eq!(entry("", upper), None);
    }
}
