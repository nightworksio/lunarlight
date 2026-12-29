//! A page's JSON-LD blocks, found where a browser finds them.

use std::fmt;
use std::ops::Range;

use lunarlight_json::{Kind, Limits as JsonLimits, Options as JsonOptions, parse};
use lunarlight_xml::{Element, Event, Reader, Text, html};

use crate::data::Data;
use crate::options::Options;
use crate::repair::repaired;
use crate::stop::{Stop, StopKind, from_html};

/// The type a script element's `type` names for it to hold JSON-LD, as
/// browsers and search engines read it: whatever its case, with the space
/// around it passed over, and with nothing after it.
pub const TYPE: &str = "application/ld+json";

/// The JSON-LD blocks of a page, in the order they are written, and where
/// reading the page stopped short of its end, if it did.
#[derive(Clone, PartialEq, Eq)]
pub struct Page {
    blocks: Vec<Block>,
    stop: Option<Stop>,
    options: Options,
}

impl Page {
    /// Every block found, in the order it is written: a block that is not
    /// JSON among them, which [`data`](Self::data) names.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Why reading the page stopped before its end, and at which byte: a
    /// page past the bytes of the limits (`too_large`), which is not read at
    /// all, an element past their depth (`too_deep`), or a tag the page ends
    /// inside (`syntax`), as a page cut off on its way often does. `None`
    /// where the whole page was read. Every block before the stop is kept,
    /// and one it stops inside ends there.
    #[must_use]
    pub const fn stop(&self) -> Option<Stop> {
        self.stop
    }

    /// The options it was read with, which its data is read and walked by.
    #[must_use]
    pub const fn options(&self) -> &Options {
        &self.options
    }

    /// Each block read as JSON, and the things the blocks describe.
    #[must_use]
    pub fn data(&self) -> Data<'_> {
        Data::new(self)
    }
}

impl fmt::Debug for Page {
    /// Its blocks and where it stopped, and not what the blocks say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page")
            .field("blocks", &self.blocks)
            .field("stop", &self.stop)
            .finish_non_exhaustive()
    }
}

/// One script element that holds JSON-LD: where its text is in the page,
/// and the text its JSON is read from.
#[derive(Clone, PartialEq, Eq)]
pub struct Block {
    span: Range<usize>,
    text: String,
}

impl Block {
    /// Where its text is in the page, in bytes: from the end of its start
    /// tag to the start of its end tag, or to where the page stops. Empty,
    /// at the end of its start tag, for a block with no text.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// What its JSON is read from: its text as a browser reads it, each
    /// line's end made `\n`, and a carriage return, a line feed or a tab
    /// inside a string written as its escape. Only where that is not JSON
    /// and holds a `&` are the references HTML writes read in it, as they
    /// are between tags, for the writers that escape JSON-LD as HTML. Every
    /// offset of a node or a refusal of its JSON is into this.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Debug for Block {
    /// Where it is and how long its text is, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Block")
            .field("span", &self.span)
            .field("length", &self.text.len())
            .finish()
    }
}

/// The JSON-LD blocks of `html`, found through `xml`'s HTML reader within
/// the limits of `options`.
///
/// A page of more bytes than the limits read is not read: it has no
/// blocks, and stops with [`StopKind::TooLarge`] at the first byte past
/// them. Any other is read as deep as the limits allow.
///
/// A block is a `script` element whose `type` is [`TYPE`]. Its text is the
/// raw text up to where a browser ends the element: the first `</script`,
/// but inside a `<!--` that holds a `<script`, where a browser reads that
/// one as the end of the inner script. A `</script` written inside a
/// string of the JSON so ends the block early, and leaves JSON that no
/// reader takes, as it leaves a browser none: a reader that looked past it
/// to where the JSON ends would read a block no browser reads, and the
/// rest of the page as JSON. A script in SVG or `MathML` is read as a
/// browser reads it there, as markup: its block is the text before the
/// first tag or comment in it. A script in a comment, a `textarea`, a
/// `title`, a `style` or any other element whose text is raw is text and
/// no block.
#[must_use]
pub fn read(html: &str, options: &Options) -> Page {
    let limits = options.read_within();
    let most = limits.most_page_bytes();
    if html.len() > most {
        return Page {
            blocks: Vec::new(),
            stop: Some(Stop::new(StopKind::TooLarge { limit: most }, html, most)),
            options: options.clone(),
        };
    }
    let mut reader = Reader::new(
        html,
        lunarlight_xml::Options::new(limits.most_html_depth()).html(),
    );
    let mut blocks = Vec::new();
    // The block whose start tag was just read, waiting for its text.
    let mut opened: Option<usize> = None;
    let stop = loop {
        let event = match reader.read() {
            Ok(Event::Eof) => break None,
            Ok(event) => event,
            Err(error) => break Some(from_html(error, html)),
        };
        if let Some(at) = opened.take() {
            if let Event::Text(text) = &event {
                blocks.push(Block {
                    span: text.inner(),
                    text: block_text(text, limits.json_limits()),
                });
                continue;
            }
            blocks.push(empty(at));
        }
        if let Event::Start(element) = &event
            && holds_json_ld(element)
        {
            opened = Some(element.start_tag().end);
        }
    };
    // A page that stops, or ends, straight after a block's start tag
    // leaves that block with no text.
    blocks.extend(opened.map(empty));
    Page {
        blocks,
        stop,
        options: options.clone(),
    }
}

/// What a block's JSON is read from: its text as a browser reads it, and,
/// where that holds a `&` and is not JSON, its text with the references
/// HTML writes read.
///
/// A browser reads no reference in a script, so a page whose JSON is
/// right is read as it is written: a string that holds `&quot;` keeps it,
/// and cannot end itself and start members of its own. Only a text that
/// is not JSON as written is read again with its references read. A text
/// past the limits as written is refused as written, as reading it again
/// shorter could make it JSON that says something else.
fn block_text(text: &Text<'_>, limits: JsonLimits) -> String {
    let written = repaired(text.as_str());
    if text.as_str().contains('&')
        && parse(&written, &JsonOptions::new().limits(limits)).is_err_and(|error| {
            !matches!(error.reason(), Kind::TooLarge { .. } | Kind::TooDeep { .. })
        })
    {
        return repaired(&html::unescape(text.raw())).into_owned();
    }
    written.into_owned()
}

/// A block with no text, whose start tag ends at `at`.
const fn empty(at: usize) -> Block {
    Block {
        span: at..at,
        text: String::new(),
    }
}

/// Whether `element` is a script whose type is [`TYPE`].
fn holds_json_ld(element: &Element<'_>) -> bool {
    element.name().eq_ignore_ascii_case("script")
        && element.value("type").is_some_and(|written| {
            written
                .trim_matches(|char| matches!(char, '\t' | '\n' | '\x0c' | '\r' | ' '))
                .eq_ignore_ascii_case(TYPE)
        })
}

#[cfg(test)]
mod tests;
