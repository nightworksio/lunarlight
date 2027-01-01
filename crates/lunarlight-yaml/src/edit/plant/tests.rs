use crate::{Options, Scalar, Tree, Yaml};

/// `text` with the scalar at `path`, steps split at `.`, set to a sequence
/// of `x`, and to a mapping of `k` to `x`.
fn both(text: &str, path: &str) -> [String; 2] {
    let steps: Vec<&str> = path.split('.').filter(|step| !step.is_empty()).collect();
    let x = || Tree::from(Scalar::Text("x"));
    [
        Tree::Sequence(vec![x(), x()]),
        Tree::Mapping(vec![("k", x()), ("l", x())]),
    ]
    .map(|value| {
        let mut yaml = Yaml::read(text, &Options::new()).unwrap();
        match yaml.set(&steps, value) {
            Ok(()) => yaml.text().to_owned(),
            Err(error) => error.kind().to_owned(),
        }
    })
}

#[test]
fn a_block_goes_below_its_key_and_the_comment_stays_beside_it() {
    assert_eq!(
        both("a: 1   # c\nb: 2\n", "a"),
        [
            "a:   # c\n  - x\n  - x\nb: 2\n",
            "a:   # c\n  k: x\n  l: x\nb: 2\n"
        ]
    );
    // Without a line end after it the text ends as it did.
    assert_eq!(
        both("a: 1", "a"),
        ["a:\n  - x\n  - x", "a:\n  k: x\n  l: x"]
    );
    assert_eq!(
        both("a: 1  \r\n", "a"),
        ["a:\r\n  - x\r\n  - x\r\n", "a:\r\n  k: x\r\n  l: x\r\n"]
    );
    // Below a key of a mapping in an item, past that key's own column.
    assert_eq!(
        both("- a: 1\n", "0.a"),
        ["- a:\n    - x\n    - x\n", "- a:\n    k: x\n    l: x\n"]
    );
}

#[test]
fn a_block_over_a_block_scalar_leaves_the_comment_after_its_mark() {
    assert_eq!(
        both("a: |- # c\n  y\n\nb: 2\n", "a"),
        [
            "a: # c\n  - x\n  - x\n\nb: 2\n",
            "a: # c\n  k: x\n  l: x\n\nb: 2\n"
        ]
    );
    assert_eq!(
        both("a: | # c\nb: 2\n", "a"),
        [
            "a: # c\n  - x\n  - x\nb: 2\n",
            "a: # c\n  k: x\n  l: x\nb: 2\n"
        ]
    );
}

#[test]
fn a_scalar_on_a_line_of_its_own_gives_the_block_its_column() {
    assert_eq!(
        both("a:\n     1 # c\n", "a"),
        [
            "a:\n     - x\n     - x # c\n",
            "a:\n     k: x\n     l: x # c\n"
        ]
    );
    assert_eq!(both("\u{feff}1\n", "")[0], "\u{feff}- x\n- x\n");
}

#[test]
fn an_item_s_block_starts_after_its_dash_unless_a_comment_does() {
    assert_eq!(
        both("-  1\n- 2\n", "0"),
        ["-  - x\n   - x\n- 2\n", "-  k: x\n   l: x\n- 2\n"]
    );
    assert_eq!(
        both("s:\n  - 1 # c\n", "s.0"),
        [
            "s:\n  - # c\n    - x\n    - x\n",
            "s:\n  - # c\n    k: x\n    l: x\n"
        ]
    );
    assert_eq!(both("-\n- 2\n", "0")[1], "- k: x\n  l: x\n- 2\n");
    assert_eq!(both("- # c\n- 2\n", "0")[1], "- # c\n  k: x\n  l: x\n- 2\n");
}

#[test]
fn the_document_s_own_value_goes_below_its_marker() {
    assert_eq!(
        both("--- 1 # c\n", ""),
        ["--- # c\n- x\n- x\n", "--- # c\nk: x\nl: x\n"]
    );
}
