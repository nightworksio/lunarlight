//! `Lunarlight\JsonLd\Page`, each `Block` of it, where reading it stopped,
//! and each block `Skipped`.

use std::sync::{Arc, OnceLock};

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Node, Options};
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

/// What a page's blocks say, read as JSON once, when it is first asked:
/// the nodes, each sharing its block's text, and the blocks skipped with
/// `json`'s refusal of each.
struct Read {
    nodes: Vec<Node>,
    skipped: Vec<(usize, lunarlight_json::Error)>,
}

impl Read {
    /// The blocks of `page`, read with its options.
    fn of(page: &lunarlight_jsonld::Page) -> Self {
        let options = Arc::new(page.options().clone());
        let texts: Vec<Arc<str>> = page
            .blocks()
            .iter()
            .map(|block| Arc::from(block.text()))
            .collect();
        let data = page.data();
        let found = data.nodes();
        let nodes = found.iter().map(|node| {
            // Every node is of one of the page's blocks.
            let text = texts.get(node.block()).cloned().unwrap_or_default();
            Node::of(node, text, &options)
        });
        Self {
            nodes: nodes.collect(),
            skipped: data.skipped().collect(),
        }
    }
}

/// A page's JSON-LD blocks, in the order they are written, and where
/// reading it stopped. Only `Page::read()` makes one. Its blocks are read
/// as JSON once, the first time its nodes or the blocks skipped are asked
/// for.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Page")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Page {
    page: lunarlight_jsonld::Page,
    read: OnceLock<Read>,
}

/// A page with nothing on it: what an object PHP makes with no constructor
/// holds, which PHP never makes of a final class of an extension.
impl Default for Page {
    fn default() -> Self {
        Self::of(lunarlight_jsonld::read("", &lunarlight_jsonld::Options::new()))
    }
}

impl Page {
    /// The crate's `page`, its blocks not yet read as JSON.
    fn of(page: lunarlight_jsonld::Page) -> Self {
        Self {
            page,
            read: OnceLock::new(),
        }
    }

    /// What its blocks say, read the first time it is asked.
    fn data(&self) -> &Read {
        self.read.get_or_init(|| Read::of(&self.page))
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
        Self::of(lunarlight_jsonld::read(&html, &Options::or_own(options)))
    }

    /// Every block found, in order.
    #[php(getter)]
    pub fn get_blocks(&self) -> Vec<Block> {
        self.page.blocks().iter().map(Block::of).collect()
    }

    /// Where reading the page stopped before its end, or `null` where the
    /// whole page was read. Every block before the stop is kept.
    #[php(getter)]
    pub fn get_stop(&self) -> Option<Stop> {
        self.page.stop().map(|stop| Stop {
            kind: stop.kind(),
            at: stop.at(),
            line: stop.line(),
        })
    }

    /// The options it was read with, which its data is read with.
    pub fn options(&self) -> Options {
        Options(self.page.options().clone())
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
        let skipped = self.data().skipped.iter().map(|(block, error)| {
            JsonError::read(error).map(|refusal| Skipped {
                block: *block,
                refusal,
            })
        });
        skipped.collect()
    }

    /// The things the blocks describe, in the order they are written: every
    /// object reached from a block's own value through arrays and
    /// `@graph`, at the same depth, and through any other member's value, a
    /// step deeper, to the options' depth. What `@context` holds is no
    /// node, and a member a later one of its key hides is passed over.
    pub fn nodes(&self) -> Vec<Node> {
        self.data().nodes.clone()
    }
}
