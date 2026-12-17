//! `Lunarlight\JsonLd\Node`, a thing a page's blocks describe.

use std::sync::Arc;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_json::Step;

use crate::number::whole;
use crate::thrown::made_by_factories;

/// One step of the path to a node: a key, or an index.
#[derive(Clone)]
enum Taken {
    Key(String),
    Index(usize),
}

/// A thing a block describes: an object of its JSON, the block it is in
/// and how deep. Its JSON, its path and its types are methods, and no
/// properties, so that a node that is dumped shows where it is and not
/// what it says. Its JSON is its span of its block's text, which every
/// node of the block shares, so a node holds no copy of what it nests.
/// Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Node")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Node {
    block: usize,
    depth: usize,
    start: usize,
    end: usize,
    pointer: String,
    path: Vec<Taken>,
    text: Arc<str>,
    types: Vec<String>,
    options: Arc<lunarlight_jsonld::Options>,
}

#[php_impl]
impl Node {
    /// The index of its block among the page's blocks, counted from 0.
    #[php(getter)]
    pub fn get_block(&self) -> i64 {
        whole(self.block)
    }

    /// How many members below its block's own value it is, the items of
    /// arrays and the nodes of `@graph` not counted: 0 for what a block
    /// states at its top.
    #[php(getter)]
    pub fn get_depth(&self) -> i64 {
        whole(self.depth)
    }

    /// Where its object starts, in bytes of its block's text.
    #[php(getter)]
    pub fn get_start(&self) -> i64 {
        whole(self.start)
    }

    /// Where its object ends, in bytes of its block's text.
    #[php(getter)]
    pub fn get_end(&self) -> i64 {
        whole(self.end)
    }

    /// The JSON text of its object, as its block writes it.
    pub fn json(&self) -> String {
        self.text
            .get(self.start..self.end)
            .unwrap_or_default()
            .to_owned()
    }

    /// The JSON pointer to its object from its block's own value, as RFC
    /// 6901 writes one: empty for the value itself.
    pub fn pointer(&self) -> String {
        self.pointer.clone()
    }

    /// The path to its object from its block's own value: each key a
    /// string, and each index of an array an integer.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn path(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut path = ZendHashTable::new();
        for step in &self.path {
            match step {
                Taken::Key(key) => path.push(key.as_str())?,
                Taken::Index(index) => path.push(whole(*index))?,
            }
        }
        Ok(path)
    }

    /// The types its `@type` names, in order: the string it is, or each
    /// string of the array it is, and none for anything else. A type named
    /// by a full IRI in one of the options' vocabularies is its name.
    pub fn types(&self) -> Vec<String> {
        self.types.clone()
    }

    /// Whether one of its types is `name`, written as its name or as its
    /// full IRI in one of the options' vocabularies. Case counts, as it
    /// does in JSON-LD.
    pub fn is(&self, name: &str) -> bool {
        let wanted = self.options.term(name);
        self.types.iter().any(|named| named == wanted)
    }
}

impl Node {
    /// The crate's `node`, of a block whose text is `text`, read with
    /// `options`.
    pub(super) fn of(
        node: &lunarlight_jsonld::Node<'_>,
        text: Arc<str>,
        options: &Arc<lunarlight_jsonld::Options>,
    ) -> Self {
        let json = node.json();
        let span = json.span();
        let path = json.path().into_iter().map(|step| match step {
            Step::Key(key) => Taken::Key(key.to_owned()),
            Step::Index(index) => Taken::Index(index),
        });
        Self {
            block: node.block(),
            depth: node.depth(),
            start: span.start,
            end: span.end,
            pointer: json.pointer().to_string(),
            path: path.collect(),
            text,
            types: node.types().into_iter().map(str::to_owned).collect(),
            options: Arc::clone(options),
        }
    }
}
