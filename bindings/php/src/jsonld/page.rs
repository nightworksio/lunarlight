//! `Lunarlight\JsonLd\Page`, each `Block` of it, where reading it stopped,
//! each block `Skipped`, and each `Node` its blocks describe.

use std::sync::Arc;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_json::Step;

use super::Options;
use crate::json::{JsonError, Reason};
use crate::php::whole;
use crate::thrown::made_by_factories;

/// One JSON-LD block of a page: where its raw text is, and the text its
/// JSON is read from. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Block")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Block {
    start: usize,
    end: usize,
    text: String,
}

#[php_impl]
impl Block {
    /// Where its raw text starts, in bytes of the page.
    #[php(getter)]
    pub fn get_start(&self) -> i64 {
        whole(self.start)
    }

    /// Where its raw text ends, in bytes of the page: where the element
    /// ends, or the page does.
    #[php(getter)]
    pub fn get_end(&self) -> i64 {
        whole(self.end)
    }

    /// Its raw text with HTML's references read, and each carriage return,
    /// line feed or tab written as it is inside one of its strings taken as
    /// its escape. It is a method, and no property, so that a block that is
    /// dumped shows where it is and not what it says.
    pub fn text(&self) -> String {
        self.text.clone()
    }
}

impl Block {
    /// The crate's `block`.
    fn of(block: &lunarlight_jsonld::Block) -> Self {
        let span = block.span();
        Self {
            start: span.start,
            end: span.end,
            text: block.text().to_owned(),
        }
    }
}

/// Where reading a page stopped before its end, and why: elements nested
/// deeper than the options read, or a tag the page ends in. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Stop")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Stop {
    kind: &'static str,
    at: usize,
    line: usize,
}

#[php_impl]
impl Stop {
    /// Where it stopped, in bytes of the page: the start of the tag too
    /// deep, or of the tag the page ends in.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.at)
    }

    /// The line of the page `$at` is on, counted from 1.
    #[php(getter)]
    pub fn get_page_line(&self) -> i64 {
        whole(self.line)
    }

    /// Why, in `snake_case`, the same in every language: `too_deep` or
    /// `syntax`.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

/// A block that is not JSON, or is past the options' limits, and why: its
/// index among the page's blocks and `json`'s refusal of it, read as a
/// `JsonError` reads it, which holds nothing of the block. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Skipped")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Skipped {
    block: usize,
    refusal: JsonError,
}

#[php_impl]
impl Skipped {
    /// The index of the block among the page's blocks, counted from 0.
    #[php(getter)]
    pub fn get_block(&self) -> i64 {
        whole(self.block)
    }

    /// Why its JSON is refused.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.refusal.reason()
    }

    /// Where its JSON is refused, in bytes of the block's text.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        self.refusal.get_at()
    }

    /// The line of the block's text `$at` is on, counted from 1.
    #[php(getter)]
    pub fn get_text_line(&self) -> i64 {
        self.refusal.get_text_line()
    }

    /// The limit passed: for `Reason::TooLarge` and `Reason::TooDeep`
    /// alone.
    #[php(getter)]
    pub fn get_limit(&self) -> Option<i64> {
        self.refusal.get_limit()
    }

    /// Why its JSON is refused.
    pub fn reason(&self) -> Reason {
        self.refusal.reason()
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.refusal.kind()
    }
}

/// One step of the path to a node: a key, or an index.
#[derive(Clone)]
enum Taken {
    Key(String),
    Index(usize),
}

/// A thing a block describes: an object of its JSON, the block it is in
/// and how deep. Its JSON, its path and its types are methods, and no
/// properties, so that a node that is dumped shows where it is and not
/// what it says. Only the extension makes one.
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
    json: String,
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
        self.json.clone()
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
    pub fn path(&self) -> PhpResult<ZBox<ZendHashTable>> {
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
    /// The crate's `node`, read with `options`.
    fn of(
        node: &lunarlight_jsonld::Node<'_>,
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
            json: json.raw().to_owned(),
            types: node.types().into_iter().map(str::to_owned).collect(),
            options: Arc::clone(options),
        }
    }
}

/// A page's JSON-LD blocks, in the order they are written, and where
/// reading it stopped. Only `Page::read()` makes one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Page")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Page(lunarlight_jsonld::Page);

/// A page with nothing on it: what an object PHP makes with no constructor
/// holds, which PHP never makes of a final class of an extension.
impl Default for Page {
    fn default() -> Self {
        Self(lunarlight_jsonld::read("", &lunarlight_jsonld::Options::new()))
    }
}

#[php_impl]
impl Page {
    /// The type of a script that holds JSON-LD.
    const TYPE: &str = "application/ld+json";

    /// The JSON-LD blocks of `html`, the bytes a page was fetched as, found
    /// as a browser finds them, within `options`, or the crate's own. Bytes
    /// that are not UTF-8 are read as U+FFFD, and every byte a block's
    /// place counts is of the page as it is read. A block ends where a
    /// browser ends it, at its first `</script`, so one with `</script` in
    /// a string is skipped; a script in a comment or in an element whose
    /// text is raw is no block.
    pub fn read(html: BinarySlice<u8>, options: Option<&Options>) -> Self {
        let html = String::from_utf8_lossy(html.into());
        Self(lunarlight_jsonld::read(&html, &Options::or_own(options)))
    }

    /// Every block found, in order.
    #[php(getter)]
    pub fn get_blocks(&self) -> Vec<Block> {
        self.0.blocks().iter().map(Block::of).collect()
    }

    /// Where reading the page stopped before its end, or `null` where the
    /// whole page was read. Every block before the stop is kept.
    #[php(getter)]
    pub fn get_stop(&self) -> Option<Stop> {
        self.0.stop().map(|stop| Stop {
            kind: stop.kind(),
            at: stop.at(),
            line: stop.line(),
        })
    }

    /// The options it was read with, which its data is read with.
    pub fn options(&self) -> Options {
        Options(self.0.options().clone())
    }

    /// Each block that is not JSON, or is past the options' limits, in
    /// order.
    ///
    /// # Errors
    ///
    /// An `Error` where `json` refuses a block for a reason PHP has no case
    /// for, as `JsonError` makes one, which no build of the extension's own
    /// crate does.
    pub fn skipped(&self) -> PhpResult<Vec<Skipped>> {
        let data = self.0.data();
        let skipped = data.skipped().map(|(block, error)| {
            JsonError::read(&error).map(|refusal| Skipped { block, refusal })
        });
        skipped.collect()
    }

    /// The things the blocks describe, in the order they are written: every
    /// object reached from a block's own value through arrays and
    /// `@graph`, at the same depth, and through any other member's value, a
    /// step deeper, to the options' depth. What `@context` holds is no
    /// node, and a member a later one of its key hides is passed over.
    pub fn nodes(&self) -> Vec<Node> {
        let options = Arc::new(self.0.options().clone());
        let data = self.0.data();
        let nodes = data.nodes();
        nodes.iter().map(|node| Node::of(node, &options)).collect()
    }
}
