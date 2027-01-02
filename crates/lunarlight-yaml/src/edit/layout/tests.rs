use super::*;
use crate::edit::events::events;
use crate::edit::tree::{Tree, pieces};
use crate::{Options, Scalar};

fn of(text: &str) -> (usize, usize) {
    let layout = Layout::of(text, &events(text));
    (layout.step, layout.dash)
}

#[test]
fn the_first_of_each_says_how_a_text_is_laid_out() {
    for (text, step, dash) in [
        ("", 2, 2),
        ("a: 1\n", 2, 2),
        ("a:\n    b: 1\n", 4, 4),
        ("a:\n    b: 1\nc:\n  d: 1\n", 4, 4),
        ("a:\n- b\n", 2, 0),
        ("a:\n    - b\n", 2, 4),
        ("a:\n    - b\nc:\n- d\n", 2, 4),
        ("a:\n   b:\n    - c\n", 3, 1),
        ("a:\n  - b:\n       c: 1\n", 3, 2),
        // What is in brackets, and what an item holds, says nothing.
        ("a: {b:\n      {c: [d]}}\n", 2, 2),
        ("-   a: 1\n", 2, 2),
        ("- - a\n", 2, 2),
        // An anchor stands between the key and the sequence's first item,
        // so the next sequence says it.
        ("a: &x\n    - b\nc:\n- d\n", 2, 0),
    ] {
        assert_eq!(of(text), (step, dash), "{text:?}");
    }
}

#[test]
fn a_block_stops_once_it_is_longer_than_its_room() {
    let one = || Tree::from(Scalar::Integer(1));
    let value = Tree::Sequence(vec![one(), one(), one()]);
    let pieces = pieces(&[], &value);
    let layout = Layout { step: 2, dash: 2 };
    let block = |room| layout.block(&pieces, 1, room, "\n", Quoting::Core);
    assert_eq!(block(2), "- 1");
    assert_eq!(block(3), "- 1\n - 1");
    assert_eq!(block(8), "- 1\n - 1\n - 1");
}

#[test]
fn a_value_under_a_wide_margin_is_refused_for_its_bytes() {
    // Each item added is as wide as the half of the text, so what is written
    // stops past the bytes, and is refused for them.
    let text = format!("a:\n{}- 1\n", " ".repeat(500_000));
    let items = vec![Tree::Sequence(vec![Scalar::Null.into(); 4]); 1000];
    let mut yaml = crate::Yaml::read(&text, &Options::new()).unwrap();
    let refused = yaml.push(&["a"], Tree::Sequence(items)).unwrap_err();
    let limit = 1_048_576;
    assert_eq!(refused.reason(), crate::Kind::TooLarge { most: limit });
    assert_eq!(refused.at(), limit);
}

#[test]
fn an_item_of_an_item_is_two_columns_in_however_far_the_text_indents() {
    let one = || Tree::from(Scalar::Integer(1));
    let value = Tree::Sequence(vec![Tree::Sequence(vec![one(), one()])]);
    let pieces = pieces(&[], &value);
    let layout = Layout { step: 4, dash: 3 };
    let block = layout.block(&pieces, 0, 99, "\n", Quoting::Core);
    assert_eq!(block, "- - 1\n  - 1");
}
