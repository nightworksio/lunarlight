//! A store's key, written as its parts.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_holds_each_part_in_order() {
        assert_eq!(key(&[]), [] as [String; 0]);
        assert_eq!(key(&["a", "", "b/c"]), ["a", "", "b/c"]);
    }
}
