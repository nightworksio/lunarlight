use markdown::{ParseOptions, to_mdast};

use super::*;

fn tree(text: &str) -> Node {
    to_mdast(text, &ParseOptions::default()).expect("Markdown is never refused")
}

#[test]
fn a_walk_meets_every_node_in_the_order_they_are_written() {
    let root = tree("# a *b*\n\nc\n");
    let mut met = Vec::new();
    walk(&root, |node, depth| met.push((depth, span(node))));
    assert_eq!(
        met,
        [
            (1, Some(0..11)),
            (2, Some(0..7)),
            (3, Some(2..4)),
            (3, Some(4..7)),
            (4, Some(5..6)),
            (2, Some(9..10)),
            (3, Some(9..10)),
        ]
    );
}

#[test]
fn a_node_without_a_place_has_no_span() {
    let node = Node::Text(markdown::mdast::Text {
        value: String::new(),
        position: None,
    });
    assert_eq!(span(&node), None);
}

#[test]
fn a_tree_within_the_depth_is_kept_and_a_deeper_one_is_refused_at_its_first_deeper_node() {
    let text = "a *b*\n\n*c **d***\n";
    assert_eq!(bounded(tree(text), text, 5), Ok(tree(text)));
    let error = bounded(tree(text), text, 4).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::TooDeep { limit: 4 });
    assert_eq!(error.at(), 12);
    assert_eq!(error.line(), 3);
    let error = bounded(tree(text), text, 0).expect_err("it is refused");
    assert_eq!(error.at(), 0);
    // A node deeper than the depth with no place is refused at the start.
    let lost = Node::Root(markdown::mdast::Root {
        children: vec![Node::Text(markdown::mdast::Text {
            value: String::new(),
            position: None,
        })],
        position: None,
    });
    assert_eq!(bounded(lost, text, 1).map_err(|error| error.at()), Err(0));
}

#[test]
fn a_tree_as_deep_as_its_text_is_let_go_of_on_a_small_stack() {
    let mut node = Node::Text(markdown::mdast::Text {
        value: String::new(),
        position: None,
    });
    for _ in 0..100_000 {
        node = Node::Emphasis(markdown::mdast::Emphasis {
            children: vec![node],
            position: None,
        });
    }
    let walked = std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(move || {
            let mut deepest = 0;
            walk(&node, |_, depth| deepest = deepest.max(depth));
            release(node);
            deepest
        })
        .expect("a thread starts")
        .join()
        .expect("it does not overflow its stack");
    assert_eq!(walked, 100_001);
}
