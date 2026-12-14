//! `Lunarlight\JsonLd\Page`, each `Block` of it, where reading it stopped,
//! and each block `Skipped`.

use std::sync::{Arc, OnceLock};

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Node, Options};
use crate::json::{JsonError, Reason};
use crate::number::whole;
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
    /// The crate's `block`, its place told in the bytes of the page
    /// `repaired` reads.
    fn of(block: &lunarlight_jsonld::Block, repaired: &Repaired) -> Self {
        let span = block.span();
        Self {
            start: repaired.fetched(span.start),
            end: repaired.fetched(span.end),
            text: block.text().to_owned(),
        }
    }
}

/// Where reading a page stopped before its end, and why: a page of more
/// bytes than the limits read, elements nested deeper than they read, or a
/// tag the page ends in. Only the extension makes one.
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
    /// deep, or of the tag the page ends in, or, for a page too large, the
    /// first byte past the limit.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.at)
    }

    /// The line of the page `$at` is on, counted from 1.
    #[php(getter)]
    pub fn get_page_line(&self) -> i64 {
        whole(self.line)
    }

    /// Why, in `snake_case`, the same in every language: `too_large`,
    /// `too_deep` or `syntax`.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl Stop {
    /// The crate's `stop`, its place told in the bytes of the page
    /// `repaired` reads.
    fn of(stop: lunarlight_jsonld::Stop, repaired: &Repaired) -> Self {
        Self {
            kind: stop.kind(),
            at: repaired.fetched(stop.at()),
            line: stop.line(),
        }
    }

    /// The stop of `html`, the bytes a page was fetched as, for having more
    /// than `most` of them: at the first byte past the limit, on the line
    /// of the bytes before it.
    fn too_large(html: &[u8], most: usize) -> Self {
        let kind = lunarlight_jsonld::StopKind::TooLarge { limit: most };
        let stop = lunarlight_jsonld::Stop::in_bytes(kind, html, most);
        Self {
            kind: stop.kind(),
            at: stop.at(),
            line: stop.line(),
        }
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

/// Where the bytes of a page that are not UTF-8 stand in its text as it
/// is read, each piece as one U+FFFD, so that a place in that text is told
/// in the bytes the page was fetched as: for each U+FFFD, the byte of the
/// text after it and the byte of the page after the piece it stands for.
#[derive(Default)]
struct Repaired(Vec<(usize, usize)>);

impl Repaired {
    /// `html` read as UTF-8, each piece that is not replaced by U+FFFD as
    /// `String::from_utf8_lossy` replaces it, and where each piece is.
    fn read(html: &[u8]) -> (String, Self) {
        let mut text = String::with_capacity(html.len());
        let mut repaired = Vec::new();
        let mut fetched = 0_usize;
        for chunk in html.utf8_chunks() {
            text.push_str(chunk.valid());
            let invalid = chunk.invalid();
            fetched = fetched
                .saturating_add(chunk.valid().len())
                .saturating_add(invalid.len());
            if !invalid.is_empty() {
                text.push(char::REPLACEMENT_CHARACTER);
                repaired.push((text.len(), fetched));
            }
        }
        (text, Self(repaired))
    }

    /// The byte of the page that `at`, a byte of its text as it is read,
    /// stands at. A place the crate names is at the edge of a character,
    /// so none is inside a U+FFFD.
    fn fetched(&self, at: usize) -> usize {
        let before = self.0.partition_point(|&(text, _)| text <= at);
        let last = before.checked_sub(1).and_then(|last| self.0.get(last));
        last.map_or(at, |&(text, fetched)| {
            fetched.saturating_add(at.saturating_sub(text))
        })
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
    found: lunarlight_jsonld::Page,
    options: lunarlight_jsonld::Options,
    repaired: Repaired,
    stop: Option<Stop>,
    read: OnceLock<Read>,
}

/// A page with nothing on it: what an object PHP makes with no constructor
/// holds, which PHP never makes of a final class of an extension.
impl Default for Page {
    fn default() -> Self {
        let options = lunarlight_jsonld::Options::new();
        let page = lunarlight_jsonld::read("", &options);
        Self::of(page, options, Repaired::default(), None)
    }
}

impl Page {
    /// What the crate `found` on a page, read from a text `repaired` tells
    /// the bytes of, as the caller's `options` asked and stopped at `stop`,
    /// its blocks not yet read as JSON.
    fn of(
        found: lunarlight_jsonld::Page,
        options: lunarlight_jsonld::Options,
        repaired: Repaired,
        stop: Option<Stop>,
    ) -> Self {
        Self {
            found,
            options,
            repaired,
            stop,
            read: OnceLock::new(),
        }
    }

    /// What its blocks say, read the first time it is asked.
    fn data(&self) -> &Read {
        self.read.get_or_init(|| Read::of(&self.found))
    }
}

#[php_impl]
impl Page {
    /// The type of a script that holds JSON-LD.
    const TYPE: &str = "application/ld+json";

    /// The JSON-LD blocks of `html`, the bytes a page was fetched as, found
    /// as a browser finds them, within `options`, or the crate's own. Bytes
    /// that are not UTF-8 are read as U+FFFD, and a block's place and a
    /// stop's are told in the bytes `html` holds. A block ends where a
    /// browser ends it, at its first `</script`, so one with `</script` in
    /// a string is skipped; a script in a comment or in an element whose
    /// text is raw is no block. A page of more bytes than the limits read
    /// is not read: it has no blocks, and stops with `too_large` at the
    /// first byte past them.
    pub fn read(html: BinarySlice<u8>, options: Option<&Options>) -> Self {
        let html: &[u8] = html.into();
        let options = Options::or_own(options);
        let limits = options.read_within();
        let most = limits.most_page_bytes();
        // The bound is held on the bytes the page was fetched as, before any
        // of them is read as text.
        if html.len() > most {
            let page = lunarlight_jsonld::read("", &options);
            let stop = Stop::too_large(html, most);
            return Self::of(page, options, Repaired::default(), Some(stop));
        }
        // The bytes are within the bound, and the text they read as is held
        // to none: a byte that is no UTF-8 reads as the three of U+FFFD.
        let within = options.clone().limits(limits.page_bytes(usize::MAX));
        let (text, repaired) = Repaired::read(html);
        let page = lunarlight_jsonld::read(&text, &within);
        let stop = page.stop().map(|stop| Stop::of(stop, &repaired));
        Self::of(page, options, repaired, stop)
    }

    /// Every block found, in order.
    #[php(getter)]
    pub fn get_blocks(&self) -> Vec<Block> {
        let blocks = self.found.blocks().iter();
        blocks
            .map(|block| Block::of(block, &self.repaired))
            .collect()
    }

    /// Where reading the page stopped before its end, or `null` where the
    /// whole page was read. Every block before the stop is kept.
    #[php(getter)]
    pub fn get_stop(&self) -> Option<Stop> {
        self.stop.clone()
    }

    /// The options it was read with, which its data is read with.
    pub fn options(&self) -> Options {
        Options(self.options.clone())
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
