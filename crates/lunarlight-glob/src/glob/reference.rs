//! The slow matcher: whether a path matches a glob of `*`, `?` and `**`
//! alone, worked out from the definition. The tests and the fuzz harness
//! hold the matcher to it where both are small enough to ask.

/// Whether `path` matches `glob`, worked out from the definition one
/// segment at a time and by trying every split: slow, and plainly right.
pub(crate) fn reference(glob: &str, path: &str, deep: bool) -> bool {
    fn segment(glob: &[char], text: &[char]) -> bool {
        match glob.split_first() {
            None => text.is_empty(),
            Some(('*', rest)) => (0..=text.len()).any(|at| segment(rest, &text[at..])),
            Some(('?', rest)) => !text.is_empty() && segment(rest, &text[1..]),
            Some((wanted, rest)) => text.first() == Some(wanted) && segment(rest, &text[1..]),
        }
    }
    fn walk(globs: &[&str], paths: &[&str], deep: bool) -> bool {
        match globs.split_first() {
            None => paths.is_empty(),
            Some((&"**", [])) if deep => !paths.is_empty(),
            Some((&"**", rest)) if deep => {
                (0..=paths.len()).any(|at| walk(rest, &paths[at..], deep))
            }
            Some((first, rest)) => paths.split_first().is_some_and(|(path, after)| {
                let glob: Vec<char> = first.chars().collect();
                let text: Vec<char> = path.chars().collect();
                segment(&glob, &text) && walk(rest, after, deep)
            }),
        }
    }
    let globs: Vec<&str> = glob.split('/').collect();
    let paths: Vec<&str> = path.split('/').collect();
    walk(&globs, &paths, deep)
}
