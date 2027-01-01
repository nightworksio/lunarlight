//! The lines of a key's body, held until one that is no line of it.

use super::*;

#[test]
fn the_lines_of_a_body_are_held_until_one_that_is_not() {
    let redactor = Redactor::builder().build().unwrap();
    let full = format!("{}\n", "QUJD".repeat(16));
    let mut stream = redactor.stream();
    assert_eq!(stream.push(b"a b\n"), b"a b\n");
    for _ in 0..RUN {
        assert_eq!(stream.push(full.as_bytes()), b"");
    }
    assert_eq!(stream.push(full.as_bytes()), full.as_bytes());
    assert_eq!(stream.held.len(), RUN * full.len());
    // Any line that ends in a word may be the short last line of a body.
    assert_eq!(stream.push(b"the log goes on\n").len(), full.len());
    assert_eq!(
        stream.push(b"and on.\n").len(),
        (RUN - 1) * full.len() + 16 + 8
    );
    let mut stream = redactor.stream();
    assert_eq!(stream.push(full.as_bytes()), b"");
    let end = joined("-----END PRIV<>ATE KEY-----\n");
    assert_eq!(stream.push(end.as_bytes()), b"[REDACTED]\n");
}

#[test]
fn the_lines_of_a_body_are_read_back_once_for_each_line() {
    let redactor = Redactor::builder().build().unwrap();
    let work = |length: usize| {
        let text = format!(
            "{}{}",
            format!("{}\n", "QUJD".repeat(16)).repeat(64),
            "a ".repeat(length)
        );
        looks(|| drop(streamed(redactor.stream(), text.as_bytes().chunks(1))))
    };
    let (once, twice) = (work(2_000), work(4_000));
    assert!(twice < once * 5 / 2, "{once} {twice}");
}

/// A body of many lines, one to each piece, is looked through about as often
/// as the whole text is, and not again for each line held while it arrives:
/// neither for the known values in it, nor for what each line is to a body,
/// nor for the lines too long to be read. Each of those, looked for again in
/// the lines held, is over a hundred lines for each one.
#[test]
fn a_body_of_many_lines_is_looked_through_once_however_it_arrives() {
    let redactor = Redactor::builder().build().unwrap();
    let text = format!("{}\n", "QUJD".repeat(16)).repeat(10_000);
    let mut whole_text = (String::new(), Report::default());
    let once = looks(|| whole_text = whole(&redactor, &text));
    let lines = text.as_bytes().split_inclusive(|byte| *byte == b'\n');
    let mut pieces = (String::new(), Report::default());
    let work = looks(|| pieces = streamed(redactor.stream(), lines));
    assert_eq!(pieces, whole_text);
    assert!(work < once * 12, "{once} {work}");
}
