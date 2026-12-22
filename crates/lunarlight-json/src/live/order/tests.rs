use super::super::node::{Holder, Space, Span};
use super::*;

/// The value every other is in.
const TOP: usize = 0;

/// A value of `bytes` bytes, or an array where there are none, in nothing.
fn node(bytes: usize) -> Node {
    let what = if bytes == 0 {
        What::Holder(Box::new(Holder {
            object: false,
            open: 0,
            close: 0,
            end: Vec::new(),
            room: Extent::NONE,
            top: None,
            names: std::collections::BTreeMap::new(),
            falls: 0,
        }))
    } else {
        What::Word(Span {
            start: 0,
            end: bytes,
        })
    };
    let mut node = Node {
        links: Links::NONE,
        first: true,
        gap: Space::NONE,
        key: None,
        what: What::Word(Span::NONE),
        opening: Extent::NONE,
        after: Span::NONE,
        comma: None,
        tail: Extent::NONE,
    };
    node.become_value(what);
    node
}

/// An array and `count` values that are in nothing yet, the one at each
/// place as many bytes as that.
fn nodes(count: usize) -> Nodes {
    let mut nodes = Nodes::default();
    for bytes in 0..=count {
        nodes.push(node(bytes));
    }
    nodes
}

/// The values of the array, from the first by each one's neighbour.
fn order(nodes: &Nodes) -> Vec<usize> {
    let next = |at: &usize| nodes.beside(*at, Side::After);
    std::iter::successors(nodes.first(TOP), next).collect()
}

#[test]
fn a_value_hangs_on_a_side_of_the_one_above_it() {
    let mut nodes = nodes(2);
    assert_eq!(nodes.down(1, Side::Before), None);
    nodes.hang(1, Side::Before, Some(2));
    assert_eq!(nodes.down(1, Side::Before), Some(2));
    assert_eq!(nodes.down(1, Side::After), None);
    assert_eq!(nodes.get(2).links.up, Some(1));
    nodes.hang(1, Side::Before, None);
    assert_eq!(nodes.down(1, Side::Before), None);
}

#[test]
fn a_value_takes_the_place_of_another() {
    let mut nodes = nodes(4);
    assert_eq!(nodes.top(TOP), None);
    assert_eq!(nodes.top(1), None);
    nodes.with(TOP, |node| node.hold(|holder| holder.top = Some(1)));
    nodes.with(1, |node| node.links.holder = Some(TOP));
    nodes.hang(1, Side::After, Some(2));
    nodes.replace(2, Some(3));
    assert_eq!(nodes.down(1, Side::After), Some(3));
    assert_eq!(nodes.down(1, Side::Before), None);
    nodes.replace(1, Some(4));
    assert_eq!(nodes.top(TOP), Some(4));
    assert_eq!(nodes.get(4).links.up, None);
    nodes.replace(4, None);
    assert_eq!(
        nodes.top(TOP),
        Some(4),
        "what is in nothing is replaced in nothing"
    );
}

/// The one lifted goes above, on the other side of it the one that was, and
/// what was between the two stays between them.
#[test]
fn a_value_is_lifted_above_the_one_it_hangs_below() {
    for (side, between) in [(Side::Before, Side::After), (Side::After, Side::Before)] {
        assert_eq!((side.other(), between.other()), (between, side));
        let mut nodes = nodes(3);
        nodes.with(TOP, |node| node.hold(|holder| holder.top = Some(1)));
        for at in 1..=3 {
            nodes.with(at, |node| node.links.holder = Some(TOP));
        }
        nodes.hang(1, side, Some(2));
        nodes.hang(2, between, Some(3));
        nodes.lift(2, 1);
        assert_eq!(nodes.top(TOP), Some(2));
        assert_eq!(nodes.down(2, between), Some(1));
        assert_eq!(nodes.down(2, side), None);
        assert_eq!(nodes.down(1, side), Some(3));
        assert_eq!(nodes.get(1).links.up, Some(2));
        assert_eq!(nodes.get(2).links.up, None);
    }
}

/// Values put in and taken out at places all over are where a list would
/// have them, and none is heavier than the one above it.
#[test]
fn values_are_in_the_order_they_are_put_in() {
    let count = 200;
    let mut nodes = nodes(count);
    let mut list: Vec<usize> = Vec::new();
    let held = |nodes: &Nodes, list: &[usize]| {
        assert_eq!(order(nodes), list);
        let within = nodes.within(TOP);
        assert_eq!(within.count, list.len());
        assert_eq!(within.extent.bytes, list.iter().sum::<usize>());
        let mut ahead = 1;
        for (index, at) in list.iter().enumerate() {
            assert_eq!(nodes.nth(TOP, index), Some(*at));
            assert_eq!(nodes.ahead(*at).bytes, ahead);
            ahead = ahead.saturating_add(*at);
            assert_eq!(nodes.holder(*at), Some(TOP));
            let before = index.checked_sub(1).and_then(|index| list.get(index));
            assert_eq!(nodes.beside(*at, Side::Before), before.copied());
            for side in [Side::Before, Side::After] {
                let down = nodes.down(*at, side);
                assert!(down.is_none_or(|down| weight(down) <= weight(*at)));
            }
        }
        assert_eq!(nodes.nth(TOP, list.len()), None);
    };
    for at in 1..=count {
        let index = at.saturating_mul(7919).checked_rem(at).unwrap_or_default();
        let index = index.max(list.len() / 3);
        let previous = index.checked_sub(1).and_then(|index| list.get(index));
        nodes.insert(TOP, previous.copied(), at);
        list.insert(index, at);
        held(&nodes, &list);
    }
    while !list.is_empty() {
        let at = list.remove(list.len() / 2);
        nodes.remove(at);
        held(&nodes, &list);
    }
    assert_eq!(nodes.first(TOP), None);
    assert_eq!(nodes.top(TOP), None);
}

#[test]
fn a_place_no_value_has_is_a_null_in_no_bytes() {
    let mut nodes = nodes(0);
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes.get(9).opened(), 0);
    nodes.with(9, |_| unreachable!("there is none to change"));
    assert_eq!(nodes.whole(9).extent, Extent::NONE);
}
