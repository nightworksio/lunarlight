//! The class names of a style sheet, as an element lists them.

/// The marks that tell a class name from a word: `btn-primary`,
/// `nav__item`, `hover:underline`.
pub(crate) const CLASS_MARKS: &str = "-_:";

/// The marks a class name takes before a digit: `w-1/2`, `mt-0.5`.
const DIGIT_MARKS: &[u8] = b"/.";

/// Whether `text` is class names with white space between them.
///
/// Each word is lower-case letters, digits and marks, from a letter or a
/// hyphen to a letter or a digit. A list of words like that is still a
/// lower-case sentence, so half of them or more hold one of
/// [`CLASS_MARKS`]: `btn btn-primary` is class names and `save changes` is
/// not. One word alone is a class name only with a colon in it,
/// `hover:underline`; without one it is an identifier or a word.
///
/// A lower-case phrase with as many hyphenated words is read as class
/// names too, `sign-in required`: nothing but a dictionary tells them
/// apart.
pub(crate) fn is_css_classes(text: &str) -> bool {
    let (mut words, mut marked) = (0_usize, 0_usize);
    for word in text.split_whitespace() {
        if !is_class(word) {
            return false;
        }
        let marks = word
            .bytes()
            .any(|byte| CLASS_MARKS.as_bytes().contains(&byte));
        words = words.saturating_add(1);
        marked = marked.saturating_add(usize::from(marks));
    }
    match words {
        0 => false,
        1 => text.contains(':'),
        _ => marked.saturating_mul(2) >= words,
    }
}

/// Whether `word` is written as a class name is: lower-case letters,
/// digits and marks, from a letter or a hyphen to a letter or a digit.
///
/// A colon stands before a letter or a hyphen, as the one after a variant
/// does, and a slash or a dot before a digit. That is what keeps the
/// address in `see https://example.com` from being a class name.
fn is_class(word: &str) -> bool {
    let bytes = word.as_bytes();
    let starts = bytes
        .first()
        .is_some_and(|first| first.is_ascii_lowercase() || *first == b'-');
    let ends = bytes
        .last()
        .is_some_and(|last| last.is_ascii_lowercase() || last.is_ascii_digit());
    let fits = bytes.iter().zip(bytes.iter().skip(1)).all(|(byte, next)| {
        if *byte == b':' {
            next.is_ascii_lowercase() || *next == b'-'
        } else if DIGIT_MARKS.contains(byte) {
            next.is_ascii_digit()
        } else {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-' || *byte == b'_'
        }
    });
    starts && ends && fits && bytes.iter().any(u8::is_ascii_lowercase)
}
