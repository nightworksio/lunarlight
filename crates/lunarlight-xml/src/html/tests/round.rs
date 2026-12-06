//! Writing the events back gives the text byte for byte, for HTML made up
//! of every kind of part, written well and badly. The helpers hold every
//! event to starting where the one before it ended, so a text that is read
//! is a text that is written back.

use super::*;

/// Numbers that are the same in every run, by `SplitMix64`.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, most: usize) -> usize {
        let most = u64::try_from(most).unwrap();
        usize::try_from(self.next().checked_rem(most).unwrap()).unwrap()
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

const NAMES: &[&str] = &[
    "p",
    "P",
    "div",
    "li",
    "ul",
    "ol",
    "dd",
    "dt",
    "dl",
    "td",
    "TD",
    "th",
    "tr",
    "tbody",
    "thead",
    "tfoot",
    "table",
    "caption",
    "colgroup",
    "col",
    "option",
    "optgroup",
    "select",
    "datalist",
    "br",
    "img",
    "input",
    "hr",
    "meta",
    "link",
    "script",
    "style",
    "textarea",
    "title",
    "xmp",
    "svg",
    "math",
    "path",
    "foreignObject",
    "desc",
    "mi",
    "mglyph",
    "annotation-xml",
    "b",
    "i",
    "a",
    "font",
    "span",
    "head",
    "body",
    "html",
    "form",
    "button",
    "ruby",
    "rb",
    "rt",
    "rtc",
    "rp",
    "h1",
    "h2",
    "template",
    "o:p",
    "x-y",
    "noscript",
    "iframe",
    "nobr",
    "pre",
    "section",
];

const ATTRIBUTES: &[&str] = &[
    " a=b",
    " a=\"b c\"",
    " a='b'",
    " a",
    " A=&amp;",
    " href=\"{{ $url }}\"",
    " {{",
    " $x",
    " }}",
    "/",
    " encoding=text/html",
    " color=red",
    " a=\"&copy=1&copy\"",
    " a = 1",
    "=x",
];

const TEXTS: &[&str] = &[
    "a",
    " ",
    "\n",
    "\r\n",
    "\r",
    "&amp;",
    "&nbsp;",
    "&copy",
    "&notit;",
    "&#169;",
    "&#x;",
    "&",
    "&#128;",
    "&NotEqualTilde;",
    "< b",
    "<1",
    "{{ $x }}",
    "@lang('x')",
    "{% if a %}",
    "\u{e9}",
    "\u{65e5}\u{672c}",
    "]]>",
    "--",
    ">",
    "\"",
    "'",
    "=",
    "\t",
    "\u{0}",
    "\u{feff}",
];

const MARKUP: &[&str] = &[
    "<!-- c -->",
    "<!---->",
    "<!-->",
    "<!--->",
    "<!--x--!>",
    "<?php x ?>",
    "<!x>",
    "</ x>",
    "</>",
    "<!DOCTYPE html>",
    "<!doctype html public \"-//w3c//dtd html 4.0 transitional//en\">",
    "<![CDATA[a<b]]>",
    "<!--<script>",
    "</script>",
    "-->",
    "<!--[if mso]>",
    "<![endif]-->",
];

fn document(draw: &mut Draw) -> String {
    let mut text = String::new();
    for _ in 0..draw.below(48) {
        match draw.below(4) {
            0 => {
                text.push('<');
                text.push_str(draw.pick(NAMES));
                for _ in 0..draw.below(4) {
                    text.push_str(draw.pick(ATTRIBUTES));
                }
                text.push_str(if draw.below(4) == 0 { "/>" } else { ">" });
            }
            1 => {
                text.push_str("</");
                text.push_str(draw.pick(NAMES));
                text.push_str(if draw.below(4) == 0 { " >" } else { ">" });
            }
            2 => text.push_str(draw.pick(TEXTS)),
            _ => text.push_str(draw.pick(MARKUP)),
        }
    }
    text
}

/// Whether `text` is read whole, or refused only for a tag it ends in.
fn read_back(text: &str) {
    match events_within(text, Options::new(512).html()) {
        Ok(_) => trees(text),
        Err(error) => {
            assert_eq!(error.reason(), Kind::Syntax, "{text:?}");
            assert_eq!(text.as_bytes()[error.at()], b'<', "{text:?}");
        }
    }
}

/// Each element read whole holds its children, in order, between its tags.
fn trees(text: &str) {
    let mut reader = Reader::new(text, Options::new(512).html());
    loop {
        match reader.read().expect("it was read") {
            Event::Start(element) => {
                let whole = reader.complete(element).expect("it was read");
                nested(text, &whole);
            }
            Event::Eof => return,
            _ => {}
        }
    }
}

fn nested(text: &str, element: &Element<'_>) {
    let (outer, inner) = (element.outer(), element.inner());
    assert!(
        outer.start <= inner.start && inner.end <= outer.end,
        "{text:?}"
    );
    let mut at = inner.start;
    for node in element.content() {
        let range = node.outer();
        assert!(
            at <= range.start && range.end <= inner.end,
            "{text:?}: {node:?}"
        );
        at = range.end;
        if let crate::Node::Element(child) = node {
            nested(text, child);
        }
    }
}

#[test]
fn generated_html_is_written_back_byte_for_byte() {
    let mut draw = Draw(0x00c0_ffee);
    for _ in 0..4000 {
        read_back(&document(&mut draw));
    }
}

#[test]
fn a_soup_of_markup_characters_is_written_back_or_refused_at_a_tag() {
    const SOUP: &[&str] = &[
        "<", ">", "/", "!", "-", "?", "=", "\"", "'", " ", "a", "b", "p", "&", "#", ";", "x", "\n",
        "[", "]", "CDATA", "svg", "script", "td", "table", "li", "\u{e9}",
    ];
    let mut draw = Draw(7);
    for _ in 0..6000 {
        let text: String = (0..draw.below(60)).map(|_| draw.pick(SOUP)).collect();
        read_back(&text);
    }
}
