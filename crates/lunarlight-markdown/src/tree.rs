//! Walking a tree, measuring it, and letting go of it, a node at a time.
//!
//! A tree read from a stranger's document may nest as deep as the text is
//! long. Walking it by recursion, or dropping it as Rust does, takes a call
//! for each level, and a deep enough one overflows the stack, which no
//! caller can catch. So every walk here keeps its own list of what is left.

use std::ops::Range;

use markdown::mdast::Node;

use crate::{Error, Kind};

/// Where a node is written, in bytes.
pub(crate) fn span(node: &Node) -> Option<Range<usize>> {
    node.position()
        .map(|position| position.start.offset..position.end.offset)
}

/// Calls `each` with every node of `root` in the order they are written,
/// each with its depth, the root's being one.
pub(crate) fn walk<'t>(root: &'t Node, mut each: impl FnMut(&'t Node, usize)) {
    let mut pending = vec![(root, 1)];
    while let Some((node, depth)) = pending.pop() {
        each(node, depth);
        if let Some(children) = node.children() {
            pending.extend(
                children
                    .iter()
                    .rev()
                    .map(|child| (child, depth.saturating_add(1))),
            );
        }
    }
}

/// Lets go of `root` a node at a time, so that no drop recurses deeper than
/// one level.
pub(crate) fn release(root: Node) {
    let mut pending = vec![root];
    while let Some(mut node) = pending.pop() {
        if let Some(children) = node.children_mut() {
            pending.append(children);
        }
    }
}

/// `root`, if it nests at most `depth` deep, or an error at the first node
/// that is deeper. A tree that is refused is let go of a node at a time.
pub(crate) fn bounded(root: Node, text: &str, depth: usize) -> Result<Node, Error> {
    let mut deeper = None;
    walk(&root, |node, level| {
        if level > depth && deeper.is_none() {
            deeper = Some(span(node).map_or(0, |span| span.start));
        }
    });
    match deeper {
        None => Ok(root),
        Some(at) => {
            release(root);
            Err(Error::new(Kind::TooDeep { limit: depth }, text, at))
        }
    }
}

#[cfg(test)]
mod tests;
