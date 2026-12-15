//! What the Markdown written from HTML says to a reader of Markdown: no
//! tag and no link but the HTML's own, and the blocks the HTML shows. Each
//! reads the Markdown back with the parser, so these run with `parse`.

use markdown::mdast::Node;

use super::*;
use crate::{Options, parse, tree};

/// The raw HTML and the link targets a reader of `markdown` finds in it.
/// GitHub's reader also makes a link of an address in text, which shows
/// where it leads; every other link has to be one the HTML had.
pub(super) fn read_back(markdown: &str) -> (Vec<String>, Vec<String>) {
    let document = parse(markdown, &Options::new()).unwrap();
    let mut tags = Vec::new();
    let mut links = Vec::new();
    tree::walk(document.tree(), |node, _| match node {
        Node::Html(html) => tags.push(html.value.clone()),
        Node::Link(link) => links.push(link.url.clone()),
        Node::Image(image) => links.push(image.url.clone()),
        Node::Definition(definition) => links.push(definition.url.clone()),
        _ => {}
    });
    (tags, links)
}

/// Whether a reader of `markdown` finds a heading in it.
fn headed(markdown: &str) -> bool {
    let document = parse(markdown, &Options::new()).unwrap();
    let mut found = false;
    tree::walk(document.tree(), |node, _| {
        found |= matches!(node, Node::Heading(_));
    });
    found
}

/// Backticks in code, the end of a tag the text ends in, a target that
/// breaks a line, items that hold what reads as tags and a carriage return
/// a reference gives: none leaves a tag in the Markdown.
#[test]
fn what_would_read_as_a_tag_is_written_as_none() {
    for html in [
        "<code>a`&lt;b&gt;`</code>",
        "<pre>````\n&lt;b&gt;</pre>",
        "<pre><pre>a<p",
        "\u{e}<script",
        "<a href=\"https://example.org/a\nb<i>\">site</a>",
        FUZZED,
    ]
    .into_iter()
    .chain(RETURNS.iter().map(|&(html, _)| html))
    {
        assert_eq!(read_back(&md(html)).0, Vec::<String>::new(), "{html}");
    }
    assert_eq!(read_back(&md(FUZZED)).1, Vec::<String>::new());
}

/// An item that holds nothing is left out, so the line before the list is
/// a paragraph, and not a heading its marker would underline.
#[test]
fn an_item_that_holds_nothing_underlines_nothing() {
    let document = parse(&md("a<ul><li></li></ul>"), &Options::new()).unwrap();
    assert!(matches!(
        document.tree().children().and_then(|nodes| nodes.first()),
        Some(Node::Paragraph(_))
    ));
}

#[test]
fn a_link_reads_back_as_its_target() {
    assert_eq!(
        read_back(&md(LINKS)).1,
        ["https://example.org/a%20b%29", "mailto:x@example.org"]
    );
    assert_eq!(
        read_back(&md(
            "<a href=\"https://example.org/?q=1&amp;lt;b=2&amp;c=3\">x</a>"
        ))
        .1,
        ["https://example.org/?q=1&lt;b=2&c=3"]
    );
}

#[test]
fn no_tag_and_no_link_but_the_html_s_own_survives() {
    for html in mixes() {
        let converted = md(&html);
        let (tags, links) = read_back(&converted);
        assert_eq!(tags, Vec::<String>::new(), "{html:?} {converted:?}");
        for link in links {
            let own = ["https://e.org/", "https://e.org/%0A%3Ci%3E"];
            assert!(
                own.contains(&link.as_str()),
                "{link:?} in {converted:?} from {html:?}"
            );
        }
    }
}

/// What preformatted text and an item's first block are written as is
/// read, and preformatted text in a fence underlines nothing.
#[test]
fn what_an_item_starts_with_is_read() {
    let written = SPANNED
        .into_iter()
        .chain(ITEM_STARTS.iter().map(|&(html, _)| html))
        .map(md);
    for markdown in written {
        assert!(parse(&markdown, &Options::new()).is_ok(), "{markdown}");
    }
    assert!(!headed(&md(FENCED_ITEM)));
}

/// What an item holds after its first block, and what a break keeps, is
/// read as the blocks the HTML shows.
#[test]
fn held_blocks_and_breaks_read_back_as_the_html_shows_them() {
    for &(html, _) in HELD.iter().chain(BREAKS) {
        let markdown = md(html);
        assert_eq!(
            normal(found(&markdown)),
            normal(shown(&dom(html))),
            "{html}"
        );
    }
}

/// A block as Markdown and HTML both have it: what the structural check
/// compares, without the text.
#[derive(Debug, Clone, PartialEq)]
enum Block {
    List {
        ordered: bool,
        items: Vec<Vec<Block>>,
    },
    Quote(Vec<Block>),
    Rule,
    Code,
    Heading,
    Paragraph,
    Other(String),
}

/// An HTML element, as the reader closes it, or text, which shows
/// something where it holds more than white space.
enum Dom {
    Element(String, Vec<Dom>),
    Text(bool),
}

/// `html` as the reader reads it, with the ends it implies.
fn dom(html: &str) -> Vec<Dom> {
    let mut reader = Reader::new(html, lunarlight_xml::Options::new(128).html());
    let mut stack = vec![(String::new(), Vec::new())];
    let close = |stack: &mut Vec<(String, Vec<Dom>)>| {
        let (name, children) = stack.pop().unwrap();
        stack
            .last_mut()
            .unwrap()
            .1
            .push(Dom::Element(name, children));
    };
    loop {
        match reader.read() {
            Ok(Event::Start(element)) => {
                stack.push((element.name().to_ascii_lowercase(), Vec::new()));
            }
            Ok(Event::End(_)) => close(&mut stack),
            Ok(Event::Text(text)) => {
                let shows = !text.as_str().trim_ascii().is_empty();
                stack.last_mut().unwrap().1.push(Dom::Text(shows));
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    while stack.len() > 1 {
        close(&mut stack);
    }
    stack.pop().unwrap().1
}

/// The blocks the HTML `nodes` show, as Markdown can hold them. Text and
/// what is inline with it is a paragraph; preformatted text is one block,
/// whatever it holds. A heading's line is its text up to the first block
/// in it, and what follows that block is blocks of its own, as Markdown's
/// heading is one line. What a list holds outside its items is in the item
/// before it that holds something, as an item that holds nothing is left
/// out, or before the list where no such item is. A list item outside its
/// list's items is in a list of its own, of the kind of the list around
/// it, or of bullets where another item or a quote is between them.
fn shown(nodes: &[Dom]) -> Vec<Block> {
    let mut blocks = Vec::new();
    shown_into(nodes, &mut blocks, &mut false, None);
    blocks
}

fn shown_into(nodes: &[Dom], blocks: &mut Vec<Block>, paragraph: &mut bool, kind: Option<bool>) {
    for node in nodes {
        let Dom::Element(name, children) = node else {
            if matches!(node, Dom::Text(true)) && !*paragraph {
                blocks.push(Block::Paragraph);
                *paragraph = true;
            }
            continue;
        };
        match name.as_str() {
            "br" | "b" | "i" | "code" | "span" | "a" => {
                shown_into(children, blocks, paragraph, kind);
                continue;
            }
            "hr" => blocks.push(Block::Rule),
            "pre" => blocks.push(Block::Code),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                blocks.push(Block::Heading);
                shown_into(children, blocks, &mut true, kind);
            }
            "blockquote" => blocks.push(Block::Quote(shown(children))),
            "li" => blocks.push(Block::List {
                ordered: kind.unwrap_or(false),
                items: vec![shown(children)],
            }),
            "ul" | "ol" => {
                let ordered = name == "ol";
                let mut items: Vec<Vec<Block>> = Vec::new();
                let mut open = false;
                for child in children {
                    if let Dom::Element(name, inner) = child
                        && name == "li"
                    {
                        items.push(shown(inner));
                        open = false;
                        continue;
                    }
                    let into = match items
                        .iter_mut()
                        .rfind(|item| !normal((*item).clone()).is_empty())
                    {
                        Some(item) => item,
                        None => &mut *blocks,
                    };
                    shown_into(std::slice::from_ref(child), into, &mut open, Some(ordered));
                }
                blocks.push(Block::List { ordered, items });
            }
            _ => shown_into(children, blocks, &mut false, kind),
        }
        *paragraph = false;
    }
}

/// The blocks a reader of `markdown` finds in it.
fn found(markdown: &str) -> Vec<Block> {
    fn blocks(nodes: &[Node]) -> Vec<Block> {
        nodes
            .iter()
            .map(|node| match node {
                Node::List(list) => Block::List {
                    ordered: list.ordered,
                    items: list
                        .children
                        .iter()
                        .map(|item| blocks(item.children().map_or(&[][..], Vec::as_slice)))
                        .collect(),
                },
                Node::Blockquote(quote) => Block::Quote(blocks(&quote.children)),
                Node::ThematicBreak(_) => Block::Rule,
                Node::Code(_) => Block::Code,
                Node::Heading(_) => Block::Heading,
                Node::Paragraph(_) => Block::Paragraph,
                other => Block::Other(format!("{other:?}")),
            })
            .collect()
    }
    let document = parse(markdown, &Options::new()).unwrap();
    blocks(document.tree().children().map_or(&[][..], Vec::as_slice))
}

/// `blocks` with what Markdown cannot hold apart taken as one: an item, a
/// list or a quote that holds nothing is left out, as the Markdown leaves
/// it out, and two lists of one kind side by side are one list, as
/// Markdown reads them.
fn normal(blocks: Vec<Block>) -> Vec<Block> {
    let mut kept: Vec<Block> = Vec::new();
    for block in blocks {
        let block = match block {
            Block::List { ordered, items } => {
                let items: Vec<Vec<Block>> = items
                    .into_iter()
                    .map(normal)
                    .filter(|item| !item.is_empty())
                    .collect();
                if items.is_empty() {
                    continue;
                }
                Block::List { ordered, items }
            }
            Block::Quote(inner) => {
                let inner = normal(inner);
                if inner.is_empty() {
                    continue;
                }
                Block::Quote(inner)
            }
            other => other,
        };
        match (kept.last_mut(), block) {
            (
                Some(Block::List { ordered, items }),
                Block::List {
                    ordered: next,
                    items: more,
                },
            ) if *ordered == next => items.extend(more),
            (_, block) => kept.push(block),
        }
    }
    kept
}

/// Every HTML of up to five of these pieces is read into Markdown that
/// reads back into the blocks the HTML shows: its lists, their items and
/// how they nest, its quotes, rules, headings, preformatted text and
/// paragraphs. An end tag with nothing of its name open before it is left
/// out by the reader, so the HTML it is in is read as a shorter one
/// already tried, and is skipped.
#[test]
fn markdown_reads_back_into_the_blocks_the_html_shows() {
    const PIECES: [&str; 16] = [
        "a",
        "1234567890. ",
        "<ul>",
        "</ul>",
        "<ol>",
        "</ol>",
        "<li>",
        "</li>",
        "<blockquote>",
        "</blockquote>",
        "<hr>",
        "<pre>",
        "<p>",
        "<br>",
        "<h2>",
        "</h2>",
    ];
    let mut read = std::collections::HashMap::new();
    let mut wrong = Vec::new();
    let mut picks = vec![0_usize; 0];
    loop {
        let pieces: Vec<&str> = picks.iter().map(|&pick| PIECES[pick]).collect();
        let stray = pieces.iter().enumerate().any(|(at, piece)| {
            piece
                .strip_prefix("</")
                .is_some_and(|name| !pieces[..at].contains(&format!("<{name}").as_str()))
        });
        if !stray {
            let html = pieces.concat();
            let markdown = md(&html);
            let back = read
                .entry(markdown.clone())
                .or_insert_with(|| normal(found(&markdown)));
            let shows = normal(shown(&dom(&html)));
            if *back != shows {
                wrong.push(format!(
                    "{html:?} -> {markdown:?}\n  shows {shows:?}\n  reads {back:?}"
                ));
            }
        }
        // The next pick of pieces, counting in base sixteen, one longer
        // once every pick of this length is done.
        match picks.iter().rposition(|&pick| pick + 1 < PIECES.len()) {
            Some(at) => {
                picks[at] += 1;
                picks[at + 1..].fill(0);
            }
            None if picks.len() < 5 => picks = vec![0; picks.len() + 1],
            None => break,
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong of {}:\n{}",
        wrong.len(),
        read.len(),
        wrong.join("\n")
    );
}
