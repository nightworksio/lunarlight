//! Markdown read into the steps every writer of a target's markup takes,
//! with what no target may be handed taken out on the way.
//!
//! A link that leads anywhere but the web or mail, or that a target reads
//! as a mention, is read as its text. An image is read as a link to it,
//! with its description as its text. A link inside a link is its text, so
//! no step opens a link while one is open. Raw HTML is read as text. A
//! definition shows nothing. Every target the steps keep is
//! percent-encoded past what could end it.

use std::collections::BTreeMap;

use markdown::mdast::Node;
use markdown::{Constructs, ParseOptions};

use super::escape::{language, linkable};
use super::profile::{Links, Profile};
use crate::escape::safe_url;
use crate::parse::parse_as;
use crate::{Error, Options, tree};

/// An element a step opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Tag {
    Paragraph,
    /// A heading of this level, 1 to 6.
    Heading(u8),
    Quote,
    /// A list, numbered from `start` where it is numbered, with blank lines
    /// between its items where it is `loose`.
    List {
        start: Option<u64>,
        loose: bool,
    },
    /// A list item, a task where it is done or to do.
    Item(Option<bool>),
    /// A code block, with the name of its language or nothing.
    Code(String),
    Emphasis,
    Strong,
    Strike,
    /// A link to this target, encoded.
    Link(String),
}

/// An element a step closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Paragraph,
    Heading,
    Quote,
    List,
    Item,
    Code,
    Emphasis,
    Strong,
    Strike,
    Link,
}

impl Tag {
    /// The step that closes it.
    pub(crate) const fn end(&self) -> End {
        match self {
            Self::Paragraph => End::Paragraph,
            Self::Heading(_) => End::Heading,
            Self::Quote => End::Quote,
            Self::List { .. } => End::List,
            Self::Item(_) => End::Item,
            Self::Code(_) => End::Code,
            Self::Emphasis => End::Emphasis,
            Self::Strong => End::Strong,
            Self::Strike => End::Strike,
            Self::Link(_) => End::Link,
        }
    }
}

/// One step through a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    Start(Tag),
    End(End),
    /// Text, as the reader reads it: a code block's included.
    Text(String),
    /// Inline code.
    Code(String),
    /// A hard line break.
    Break,
    /// A thematic break.
    Rule,
}

impl Event {
    /// Whether it shows something of its own, rather than open or close an
    /// element.
    pub(crate) const fn is_leaf(&self) -> bool {
        !matches!(self, Self::Start(_) | Self::End(_))
    }
}

/// The steps of one block at the top of a document, and where it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) events: Vec<Event>,
    pub(crate) at: usize,
}

/// The parser's options a chat's Markdown is read with: `CommonMark`, with
/// the two of GitHub's additions a chat shows, struck text and task lists.
/// GitHub's links written as bare addresses are read for `links` written
/// [`Piped`](Links::Piped) alone, whose reader may be told to find no
/// address in the text it is sent, and which shows a link of no text but
/// its target once. For any other a bare address is shown as the text it
/// is. No addition opens a container, so the guards of `CommonMark` hold
/// for them.
pub(crate) fn parser(links: Links) -> ParseOptions {
    ParseOptions {
        constructs: Constructs {
            gfm_autolink_literal: links == Links::Piped,
            gfm_strikethrough: true,
            gfm_task_list_item: true,
            ..Constructs::default()
        },
        ..ParseOptions::default()
    }
}

/// `markdown` as the steps of each block at its top, read as `profile`
/// reads it. A block that shows nothing, a definition, has none.
pub(crate) fn read(markdown: &str, profile: &Profile) -> Result<Vec<Block>, Error> {
    let options = Options::new().limits(profile.limits);
    let document = parse_as(markdown, &options, &|| parser(profile.links))?;
    let root = document.into_tree();
    let mut blocks = Vec::new();
    {
        let definitions = definitions(&root);
        for child in root.children().into_iter().flatten() {
            let events = steps(child, &definitions, profile);
            if !events.is_empty() {
                let at = tree::span(child).map_or(0, |span| span.start);
                blocks.push(Block { events, at });
            }
        }
    }
    tree::release(root);
    Ok(blocks)
}

/// The target of every definition, by its identifier: the first one where
/// two define the same, as Markdown reads them.
fn definitions(root: &Node) -> BTreeMap<&str, &str> {
    let mut definitions = BTreeMap::new();
    tree::walk(root, |node, _| {
        if let Node::Definition(definition) = node {
            definitions
                .entry(definition.identifier.as_str())
                .or_insert(definition.url.as_str());
        }
    });
    definitions
}

/// What is left to do of a walk.
enum Step<'n> {
    /// Read a node, which is a block where `flow`.
    Enter(&'n Node, bool),
    /// Close an element.
    Exit(End),
    /// Close a link, after which another may open.
    Leave,
}

/// The steps of `block`, in a walk that keeps its own list, so that a deep
/// block takes no more stack than a shallow one.
fn steps(block: &Node, definitions: &BTreeMap<&str, &str>, profile: &Profile) -> Vec<Event> {
    let mut events = Vec::new();
    let mut pending = vec![Step::Enter(block, true)];
    let mut linked = false;
    while let Some(step) = pending.pop() {
        let node = match step {
            Step::Enter(node, flow) => (node, flow),
            Step::Exit(end) => {
                events.push(Event::End(end));
                continue;
            }
            Step::Leave => {
                events.push(Event::End(End::Link));
                linked = false;
                continue;
            }
        };
        let (opened, flow) = match node {
            (Node::Paragraph(_), _) => (Some(Tag::Paragraph), false),
            (Node::Heading(heading), _) => (Some(Tag::Heading(heading.depth)), false),
            (Node::Blockquote(_), _) => (Some(Tag::Quote), true),
            (Node::List(list), _) => {
                let start = list.ordered.then(|| u64::from(list.start.unwrap_or(1)));
                let loose = list.spread;
                (Some(Tag::List { start, loose }), true)
            }
            (Node::ListItem(item), _) => (Some(Tag::Item(item.checked)), true),
            (Node::Emphasis(_), _) => (Some(Tag::Emphasis), false),
            (Node::Strong(_), _) => (Some(Tag::Strong), false),
            (Node::Delete(_), _) => (Some(Tag::Strike), false),
            (Node::Code(code), _) => {
                let label = language(code.lang.as_deref().unwrap_or_default());
                events.push(Event::Start(Tag::Code(label)));
                events.push(Event::Text(code.value.clone()));
                events.push(Event::End(End::Code));
                continue;
            }
            (Node::Html(html), true) => {
                events.push(Event::Start(Tag::Paragraph));
                events.push(Event::Text(html.value.clone()));
                events.push(Event::End(End::Paragraph));
                continue;
            }
            (Node::Html(html), false) => {
                events.push(Event::Text(html.value.clone()));
                continue;
            }
            (Node::Text(text), _) => {
                events.push(Event::Text(text.value.clone()));
                continue;
            }
            (Node::InlineCode(code), _) => {
                events.push(Event::Code(code.value.clone()));
                continue;
            }
            (Node::Break(_), _) => {
                events.push(Event::Break);
                continue;
            }
            (Node::ThematicBreak(_), _) => {
                events.push(Event::Rule);
                continue;
            }
            (Node::Link(link), _) => {
                linked = open(&link.url, linked, profile, &mut events, &mut pending);
                (None, false)
            }
            (Node::LinkReference(reference), _) => {
                let url = definitions.get(reference.identifier.as_str());
                let url = url.copied().unwrap_or_default();
                linked = open(url, linked, profile, &mut events, &mut pending);
                (None, false)
            }
            (Node::Image(image), _) => {
                image_link(&image.url, &image.alt, linked, profile, &mut events);
                continue;
            }
            (Node::ImageReference(image), _) => {
                let url = definitions.get(image.identifier.as_str());
                let url = url.copied().unwrap_or_default();
                image_link(url, &image.alt, linked, profile, &mut events);
                continue;
            }
            // A definition, which shows nothing. The chat's constructs read
            // no other node than those above.
            _ => continue,
        };
        if let Some(tag) = opened {
            pending.push(Step::Exit(tag.end()));
            events.push(Event::Start(tag));
        }
        let children = node.0.children().into_iter().flatten();
        pending.extend(children.rev().map(|child| Step::Enter(child, flow)));
    }
    events
}

/// Opens a link to `url` where none is open and the target keeps it, and
/// says whether one is open after.
fn open(
    url: &str,
    linked: bool,
    profile: &Profile,
    events: &mut Vec<Event>,
    pending: &mut Vec<Step<'_>>,
) -> bool {
    if linked || !linkable(url, profile) {
        return linked;
    }
    events.push(Event::Start(Tag::Link(safe_url(url))));
    pending.push(Step::Leave);
    true
}

/// An image, as a link to it with its description as its text, or as its
/// description alone where no link can be.
fn image_link(url: &str, alt: &str, linked: bool, profile: &Profile, events: &mut Vec<Event>) {
    let link = (!linked && linkable(url, profile)).then(|| Tag::Link(safe_url(url)));
    let end = link.as_ref().map(Tag::end);
    events.extend(link.map(Event::Start));
    if !alt.is_empty() {
        events.push(Event::Text(alt.to_owned()));
    }
    events.extend(end.map(Event::End));
}

#[cfg(test)]
mod tests;
