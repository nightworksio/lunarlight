//! Each block read as JSON, and the things the blocks describe.

use std::fmt;

use lunarlight_json::{Document, Options as JsonOptions, Step, Value, parse};

use crate::options::Options;
use crate::page::Page;

/// The member that lists the nodes of a graph, each as much at the top as
/// the object that holds it.
const GRAPH: &str = "@graph";

/// The member that says how the other members' names map to IRIs: no data
/// of the page, and walked into by nothing here.
const CONTEXT: &str = "@context";

/// The member that names a node's types.
const TYPE: &str = "@type";

/// Each block of a page read as JSON, within the limits of the options it
/// was read with.
pub struct Data<'p> {
    read: Vec<Result<Document<'p>, lunarlight_json::Error>>,
    options: &'p Options,
}

impl<'p> Data<'p> {
    pub(crate) fn new(page: &'p Page) -> Self {
        let options = JsonOptions::new().limits(page.options().read_within().json_limits());
        Self {
            read: page
                .blocks()
                .iter()
                .map(|block| parse(block.text(), &options))
                .collect(),
            options: page.options(),
        }
    }

    /// The document of the block at `index` of the page's blocks, where its
    /// text is JSON.
    #[must_use]
    pub fn document(&self, index: usize) -> Option<&Document<'p>> {
        self.read.get(index)?.as_ref().ok()
    }

    /// Each block that is not JSON, or is past the limits, by its index
    /// among the page's blocks, with why it is refused: where in its text,
    /// and never what the text says.
    pub fn skipped(&self) -> impl Iterator<Item = (usize, lunarlight_json::Error)> + '_ {
        self.read
            .iter()
            .enumerate()
            .filter_map(|(index, read)| read.as_ref().err().map(|error| (index, *error)))
    }

    /// The things the blocks describe, block by block, each in the order it
    /// starts in its block's text: every object reached from a block's own
    /// value through the items of arrays, the nodes of `@graph`, and the
    /// values of other members, to the depth the options allow.
    ///
    /// An array and `@graph` are flattened: what they hold is as deep as
    /// what holds them. The value of any other member is a step deeper, so
    /// a recipe under a web page's `mainEntity` is at depth 1, and its
    /// offers' sellers at depth 3. What `@context` holds is passed over, and
    /// so is a member that a later member of its object hides by its key,
    /// as every reader that keeps one of the two hides it. The walk keeps a
    /// list of its own, so no block is too deep for it.
    #[must_use]
    pub fn nodes(&self) -> Vec<Node<'_>> {
        let mut nodes = Vec::new();
        let most = self.options.read_within().most_depth();
        for (block, read) in self.read.iter().enumerate() {
            let Ok(document) = read else {
                continue;
            };
            let mut waiting = vec![(document.root(), 0_usize)];
            while let Some((value, depth)) = waiting.pop() {
                let deeper = match value.value() {
                    Value::Object(_) => {
                        nodes.push(Node {
                            block,
                            depth,
                            json: value,
                            options: self.options,
                        });
                        true
                    }
                    Value::Array(_) => false,
                    _ => continue,
                };
                // The children wait in reverse, so the first is taken first
                // and the order is the order they are written in.
                let mut children: Vec<_> = value
                    .children()
                    .filter(|child| !child.is_shadowed())
                    .filter_map(|child| {
                        let below = match child.key() {
                            Some(key) if key.name() == CONTEXT => return None,
                            Some(key) if deeper && key.name() != GRAPH => depth.saturating_add(1),
                            _ => depth,
                        };
                        (below <= most).then_some((child, below))
                    })
                    .collect();
                children.reverse();
                waiting.extend(children);
            }
        }
        nodes
    }
}

impl fmt::Debug for Data<'_> {
    /// How many blocks it read and which it skipped, and not what any says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Data")
            .field("blocks", &self.read.len())
            .field("skipped", &self.skipped().collect::<Vec<_>>())
            .finish()
    }
}

/// An object a block describes: where it is, and what types it says it is
/// of.
#[derive(Clone, Copy)]
pub struct Node<'d> {
    block: usize,
    depth: usize,
    json: lunarlight_json::Node<'d>,
    options: &'d Options,
}

impl<'d> Node<'d> {
    /// The index among the page's blocks of the block it is in.
    #[must_use]
    pub const fn block(&self) -> usize {
        self.block
    }

    /// How many members below its block's own value it is, the items of
    /// arrays and the nodes of `@graph` not counted.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.depth
    }

    /// The object itself, in its block's document, which its members are
    /// read from.
    #[must_use]
    pub const fn json(&self) -> lunarlight_json::Node<'d> {
        self.json
    }

    /// The types its `@type` names, in the order it names them: the string
    /// it is, or each string of the array it is, and none where it is
    /// neither or there is none. A type named by a full IRI in one of the
    /// vocabularies of the options is named by its name alone:
    /// `https://schema.org/Recipe` is `Recipe`. Any other IRI is as it is
    /// written.
    #[must_use]
    pub fn types(&self) -> Vec<&'d str> {
        let Some(written) = self.json.get(Step::Key(TYPE)) else {
            return Vec::new();
        };
        let names: Vec<&'d str> = match written.value() {
            Value::String(name) => vec![name],
            Value::Array(items) => items.items().filter_map(|item| item.as_str()).collect(),
            _ => Vec::new(),
        };
        names
            .into_iter()
            .map(|name| self.options.term(name))
            .collect()
    }

    /// Whether one of its types is `name`, which may be a name alone or a
    /// full IRI in one of the vocabularies: `is("Recipe")` and
    /// `is("http://schema.org/Recipe")` both hold for a node whose `@type`
    /// is `["https://schema.org/Recipe"]`. Names are compared as they are
    /// written, case and all, as schema.org names them.
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        let wanted = self.options.term(name);
        self.types().into_iter().any(|named| named == wanted)
    }
}

impl fmt::Debug for Node<'_> {
    /// Where it is, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("block", &self.block)
            .field("depth", &self.depth)
            .field("span", &self.json.span())
            .finish()
    }
}

#[cfg(test)]
mod tests;
