use super::*;
use crate::edit::tree::{Tree, pieces};

/// The events of `text` from `from` up to `to`.
fn between(text: &str, from: usize, to: usize) -> Vec<Read<'_>> {
    events(text).into_iter().take(to).skip(from).collect()
}

#[test]
fn a_text_says_what_another_does_but_for_what_an_edit_writes() {
    let old = events("a: 1\nb: 2\n");
    let one = |text: &str, range: &Range<usize>, value| {
        but(&old, &events(text), range, |fresh| {
            writes(
                fresh,
                text,
                &[Piece::Scalar(Scalar::Integer(value))],
                Quoting::Core,
            )
        })
    };
    // Of `a`'s value, the fifth event.
    assert!(one("a: 3\nb: 2\n", &(4..5), 3));
    assert!(!one("a: 3\nb: 2\n", &(4..5), 4), "what is written is asked");
    assert!(
        !one("a: 3\nb: 4\n", &(4..5), 3),
        "what comes after is asked"
    );
    assert!(
        !one("x: 3\nb: 2\n", &(4..5), 3),
        "what comes before is asked"
    );
    assert!(!one("a: 3\n", &(4..5), 3), "a text that says less");
    assert!(
        !one("a: 1\nb: 2\n", &(20..20), 1),
        "a range past the events"
    );
    // A text too short for what comes after the range.
    assert!(!but(&old, &events(""), &(4..5), |_| true));
    // One too short for what comes before it.
    assert!(!but(&old, &events("a: 1\n"), &(9..9), |_| true));
    // Nothing written in a range's place.
    assert!(but(&old, &events("a: 1\nb: 2\n"), &(4..4), <[_]>::is_empty));
}

/// Whether the events of `text` from `from` up to `to` are what `value`
/// under the keys of `path` is written as, for the core schema.
fn says(text: &str, from: usize, to: usize, path: &[&str], value: &Tree<'_>) -> bool {
    let pieces = pieces(path, value);
    writes(&between(text, from, to), text, &pieces, Quoting::Core)
}

#[test]
fn a_scalar_written_says_its_value_with_no_anchor_and_no_tag() {
    let x = Tree::from(Scalar::Text("x"));
    let value = |text| says(text, 4, 5, &[], &x);
    assert!(value("a: x\n"));
    assert!(value("a: 'x'\n"));
    assert!(!value("a: y\n"));
    assert!(!value("a: &n x\n"));
    assert!(!value("a: !t x\n"));
    assert!(!value("a: [x]\n"));
    assert!(!says("[x, x]\n", 3, 5, &[], &x), "one more");
    assert!(!says("", 0, 0, &[], &x), "none");
}

#[test]
fn a_tagged_scalar_says_its_text_with_that_tag() {
    let value = Tree::from(Scalar::Tagged {
        tag: "!t",
        text: "x",
    });
    let tagged = |text| says(text, 4, 5, &[], &value);
    assert!(tagged("a: !t x\n"));
    assert!(tagged("a: !t 'x'\n"));
    assert!(!tagged("a: x\n"), "no tag");
    assert!(!tagged("a: !u x\n"), "another tag");
    assert!(!tagged("a: !t y\n"), "another text");
    assert!(!tagged("a: &n !t x\n"), "an anchor");
}

#[test]
fn keys_added_are_each_a_mapping_within_the_one_before() {
    let keys =
        |text, to, path: &[&str], value| says(text, 2, to, path, &Scalar::Integer(value).into());
    assert!(keys("a: 1\n", 6, &["a"], 1));
    assert!(keys("'a': 1\n", 6, &["a"], 1), "however the key is written");
    assert!(!keys("x: 1\n", 6, &["a"], 1));
    assert!(!keys("a: 2\n", 6, &["a"], 1));
    assert!(!keys("a: &n 1\n", 6, &["a"], 1));
    assert!(!keys("&n a: 1\n", 6, &["a"], 1));
    assert!(!keys("a: 1\nb: 2\n", 8, &["a"], 1), "nothing more");
    assert!(!keys("a: 1\n", 5, &["a"], 1), "nothing less");
    let nested = "a:\n  b: 1\n";
    assert!(keys(nested, 9, &["a", "b"], 1));
    assert!(!keys(nested, 8, &["a", "b"], 1), "the mapping closes");
    assert!(!keys(nested, 9, &["a", "c"], 1));
    assert!(!keys("a: !m\n  b: 1\n", 9, &["a", "b"], 1), "no tag");
    assert!(!keys("a: &m\n  b: 1\n", 9, &["a", "b"], 1), "no anchor");
}

#[test]
fn a_sequence_is_told_from_a_mapping_by_where_each_opens_and_closes() {
    let one = || vec![Tree::from(Scalar::Integer(1))];
    let sequence = Tree::Sequence(one());
    let mapping = Tree::Mapping(vec![("1", Scalar::Null.into())]);
    assert!(says("[1]\n", 2, 5, &[], &sequence));
    assert!(says("- 1\n", 2, 5, &[], &sequence));
    assert!(!says("&a [1]\n", 2, 5, &[], &sequence), "an anchor");
    assert!(!says("!t [1]\n", 2, 5, &[], &sequence), "a tag");
    assert!(says("{1: }\n", 2, 6, &[], &mapping));
    assert!(says("{}\n", 2, 4, &[], &Tree::Mapping(vec![])));
    assert!(says("[]\n", 2, 4, &[], &Tree::Sequence(vec![])));
    assert!(!says("[]\n", 2, 4, &[], &Tree::Mapping(vec![])));
    assert!(!says("{}\n", 2, 4, &[], &Tree::Sequence(vec![])));
    // Only where each closes tells these apart.
    let text = "[]\n";
    let closed = [Piece::Close { mapping: true }];
    assert!(!writes(&between(text, 3, 4), text, &closed, Quoting::Core));
    let closed = [Piece::Close { mapping: false }];
    assert!(writes(&between(text, 3, 4), text, &closed, Quoting::Core));
}
