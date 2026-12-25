//! A store's key, written as its parts, and pairs of a name and a value,
//! each owned or the name alone.

/// The key of a store whose parts are `parts`, each owned: what a test
/// hands a store, written as the texts it reads as.
///
/// ```
/// use lunarlight_testkit::key;
///
/// assert_eq!(key(&["notes", "1"]), ["notes".to_owned(), "1".to_owned()]);
/// ```
#[must_use]
pub fn key(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|&part| part.to_owned()).collect()
}

/// Each of `pairs`, its name and its value owned: what a test hands
/// whatever keeps its own, such as the headers of a request or the
/// variables of an environment, written as the texts they are.
///
/// ```
/// use lunarlight_testkit::pairs;
///
/// assert_eq!(pairs(&[("a", "1")]), [("a".to_owned(), "1".to_owned())]);
/// ```
#[must_use]
pub fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

/// Each of `pairs`, its name owned and its value as it is: what a test
/// expects of whatever answers names of its own beside what it counted or
/// found, written as the texts the names are.
///
/// ```
/// use lunarlight_testkit::named;
///
/// assert_eq!(named(&[("a", 1)]), [("a".to_owned(), 1)]);
/// ```
#[must_use]
pub fn named<T: Clone>(pairs: &[(&str, T)]) -> Vec<(String, T)> {
    let owned = |(name, value): &(&str, T)| ((*name).to_owned(), value.clone());
    pairs.iter().map(owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_values_hold_each_name_and_value_in_order() {
        let owned = named(&[("b", 2_u64), ("", 0), ("b", 1)]);
        let shown: Vec<(&str, u64)> = owned
            .iter()
            .map(|(name, value)| (&**name, *value))
            .collect();
        assert_eq!(shown, [("b", 2), ("", 0), ("b", 1)]);
        assert_eq!(named::<bool>(&[]), Vec::<(String, bool)>::new());
    }

    #[test]
    fn pairs_hold_each_name_and_value_in_order() {
        let given = [("x-tag", "one"), ("x-tag", ""), ("", "two")];
        let owned = pairs(&given);
        let shown: Vec<(&str, &str)> = owned
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(shown, given);
    }

    #[test]
    fn a_key_holds_each_part_in_order() {
        assert_eq!(key(&[]), [] as [String; 0]);
        assert_eq!(key(&["a", "", "b/c"]), ["a", "", "b/c"]);
    }
}
