//! What the tests of each table read a file by, apart from the code that
//! ships: every run of a line, the characters at and beside each run's
//! ends, and whether a run holds a character, found by walking them all.

/// The runs of each line of `file` that begins with `head`, each word
/// `first-last` or one code point alone, with anything after a `=` left
/// out.
pub(crate) fn runs(file: &str, head: &str) -> Vec<(u32, u32)> {
    let number = |word: &str| u32::from_str_radix(word, 16).unwrap();
    file.lines()
        .filter_map(|line| line.strip_prefix(head))
        .flat_map(|line| line.split(' '))
        .map(|word| word.split('=').next().unwrap())
        .map(|word| match word.split_once('-') {
            Some((first, last)) => (number(first), number(last)),
            None => (number(word), number(word)),
        })
        .collect()
}

/// The characters at each end of each run and one beyond each end, where
/// there is a character there.
pub(crate) fn edges(runs: &[(u32, u32)]) -> Vec<char> {
    runs.iter()
        .flat_map(|(first, last)| {
            [
                first.checked_sub(1),
                Some(*first),
                Some(*last),
                last.checked_add(1),
            ]
        })
        .flatten()
        .filter_map(char::from_u32)
        .collect()
}

/// Whether a run of `runs` holds `character`, each run asked in turn.
pub(crate) fn within(runs: &[(u32, u32)], character: char) -> bool {
    runs.iter()
        .any(|(first, last)| (*first..=*last).contains(&u32::from(character)))
}

/// The first line of `file`, which names what it holds and its version.
pub(crate) fn head(file: &str) -> &str {
    file.lines().next().unwrap()
}
