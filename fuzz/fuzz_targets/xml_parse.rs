//! `lunarlight_xml::parse` never stops the process, with any of its
//! options, in XML and in HTML, and what it reads reads back.
//!
//! The first byte of the input chooses the options, as `xml_check` says;
//! the second chooses a text and an attribute to write again, and how
//! `Escape` writes: with `\r\n` for a line's end, and `>` always escaped.
//! The rest is the text.
//!
//! A document read has every part where it says, and in XML every byte of
//! the text is in one of them. A text or an attribute's value written again
//! through `Escape`, in the place of its bytes, reads as what it said, and
//! every other part of the document as it was. Any text at all, escaped as
//! an element's text and as a value between either quote, reads back as
//! itself in XML and in HTML, or is refused at the first character no
//! spelling makes XML. A refusal is held to `xml_check::refused`.

#![no_main]

#[path = "xml_check.rs"]
mod check;

use std::borrow::Cow;
use std::ops::Range;

use libfuzzer_sys::fuzz_target;
use lunarlight_xml::{
    Document, Element, Escape, LineEnd, Node, Options, Quote, Unwritable, Written, is_char, parse,
};

fuzz_target!(|data: &[u8]| {
    let [choice, pick, rest @ ..] = data else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let escape = escape(*pick);
    escapes(text, escape);
    let chosen = check::chosen(*choice);
    let document = match parse(text, chosen.options) {
        Ok(document) => document,
        Err(error) => return check::refused(text, &error, &chosen),
    };
    whole(text, &document, chosen.html);
    let parts = parts(&document, chosen.html);
    if !parts.texts.is_empty() {
        let (outer, said) = &parts.texts[usize::from(*pick) % parts.texts.len()];
        match escape.text(said) {
            Ok(written) => {
                edited(text, outer.clone(), &written, &document, chosen.options);
            }
            // XML refuses such a character however it is written, so only
            // HTML says one.
            Err(unwritable) => {
                assert!(chosen.html, "{unwritable:?}");
                refused(said, &unwritable);
            }
        }
    }
    if !parts.values.is_empty() {
        let (value, written, said) = &parts.values[usize::from(*pick) % parts.values.len()];
        match escape.attribute(said, Quote::Double) {
            Ok(escaped) => {
                let new = match written {
                    Written::Quoted(quote) => escape
                        .attribute(said, *quote)
                        .expect("what is written between one quote is between the other"),
                    Written::Unquoted => Cow::Owned(format!("\"{escaped}\"")),
                    Written::NameOnly => Cow::Owned(format!("=\"{escaped}\"")),
                };
                edited(text, value.clone(), &new, &document, chosen.options);
            }
            Err(unwritable) => {
                assert!(chosen.html, "{unwritable:?}");
                refused(said, &unwritable);
            }
        }
    }
});

/// How `pick` has text escaped.
fn escape(pick: u8) -> Escape {
    let line = if pick & 64 != 0 {
        LineEnd::CrLf
    } else {
        LineEnd::Lf
    };
    Escape::new().line(line).greater(pick & 128 != 0)
}

/// `text` escaped as an element's text and as a value between each quote
/// reads back as itself, or is refused at its first character XML cannot
/// hold, and escaped keeping no markup it is the same as escaped.
fn escapes(text: &str, escape: Escape) {
    let kept = escape.text_keeping(text, |_| false);
    let all = escape.text_keeping(text, |_| true);
    match escape.text(text) {
        Ok(written) => {
            assert_eq!(kept.as_deref(), Ok(&*written));
            assert!(all.is_ok());
            for options in [Options::new(1), Options::new(1).html()] {
                let element = format!("<a>{written}</a>");
                let document = parse(&element, options).expect("escaped text reads");
                assert_eq!(document.root().own_text(), text, "{element:?}");
            }
        }
        Err(unwritable) => {
            refused(text, &unwritable);
            assert_eq!(kept, Err(unwritable));
            assert_eq!(all, Err(unwritable));
        }
    }
    for quote in [Quote::Double, Quote::Single] {
        match escape.attribute(text, quote) {
            Ok(written) => {
                for options in [Options::new(1), Options::new(1).html()] {
                    let element = format!("<a b={q}{written}{q}></a>", q = quote.char());
                    let document = parse(&element, options).expect("an escaped value reads");
                    assert_eq!(document.root().value("b"), Some(text), "{element:?}");
                }
            }
            Err(unwritable) => refused(text, &unwritable),
        }
    }
}

/// An escape refuses the first character no spelling makes XML, and says
/// so in the words every language uses.
fn refused(text: &str, unwritable: &Unwritable) {
    assert_eq!(unwritable.kind(), "unwritable");
    assert!(!is_char(unwritable.char()));
    assert_eq!(
        text[unwritable.at()..].chars().next(),
        Some(unwritable.char())
    );
    assert!(text[..unwritable.at()].chars().all(is_char));
    assert!(!unwritable.to_string().is_empty());
}

/// Every part of the document is where it says; in XML, every byte of the
/// text after a byte order mark is in one of them.
fn whole(text: &str, document: &Document<'_>, html: bool) {
    let root = Node::Element(document.root().clone());
    let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
    for node in document
        .before()
        .iter()
        .chain([&root])
        .chain(document.after())
    {
        let outer = node.outer();
        check::inside(text, &outer, &(0..text.len()));
        if html {
            assert!(outer.start >= at, "{outer:?} before {at}");
        } else {
            assert_eq!(outer.start, at, "{outer:?} does not follow {at}");
        }
        at = outer.end;
        match node {
            Node::Element(root) => check::tree(text, root, html),
            Node::Text(part) | Node::CData(part) => check::text_part(text, part),
            Node::Comment(part) | Node::Instruction(part) | Node::Doctype(part) => {
                check::markup(text, part);
            }
        }
    }
    if !html {
        assert_eq!(at, text.len());
    }
}

/// The texts of a document that `Escape` writes, and its attributes'
/// values, each with where it is and what it says.
#[derive(Default)]
struct Parts {
    texts: Vec<(Range<usize>, String)>,
    values: Vec<(Range<usize>, Written, String)>,
}

/// The elements of HTML whose text reads no references, which `Escape`
/// does not write.
const RAW: [&str; 8] = [
    "script",
    "style",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
];

/// Every text `Escape` writes and every attribute's value, in a walk of its
/// own, so a deep tree does not overflow the stack here.
fn parts(document: &Document<'_>, html: bool) -> Parts {
    let mut parts = Parts::default();
    texts(document.before(), &mut parts);
    texts(document.after(), &mut parts);
    let mut pending: Vec<&Element<'_>> = vec![document.root()];
    while let Some(element) = pending.pop() {
        for attribute in element.attributes() {
            parts.values.push((
                attribute.value_span(),
                attribute.written(),
                attribute.value().to_owned(),
            ));
        }
        let raw = html
            && RAW
                .iter()
                .any(|name| element.name().eq_ignore_ascii_case(name));
        if !raw {
            texts(element.content(), &mut parts);
        }
        pending.extend(element.children());
    }
    parts
}

/// Each text of `nodes`, with where it is and what it says. A CDATA
/// section is left as it is: written as text beside a text of HTML that
/// ends in `<` or `&`, it would make one tag or reference of the two.
fn texts(nodes: &[Node<'_>], parts: &mut Parts) {
    for node in nodes {
        if let Node::Text(text) = node {
            parts.texts.push((text.outer(), text.as_str().to_owned()));
        }
    }
}

/// The document with `range` written as `new` reads, and says what it said.
fn edited(text: &str, range: Range<usize>, new: &str, document: &Document<'_>, options: Options) {
    let changed = format!("{}{new}{}", &text[..range.start], &text[range.end..]);
    let again = parse(&changed, options).expect("the document written again reads");
    assert_eq!(shape(&again), shape(document), "{changed:?}");
}

/// What a document says, without where: each element's name, attributes
/// and end, each run of text as one, and the markup.
fn shape(document: &Document<'_>) -> Vec<String> {
    enum Step<'a, 't> {
        Node(&'a Node<'t>),
        End,
    }
    let root = Node::Element(document.root().clone());
    let mut said = Vec::new();
    let mut run = String::new();
    let mut pending: Vec<Step<'_, '_>> = document
        .after()
        .iter()
        .rev()
        .chain([&root])
        .chain(document.before().iter().rev())
        .map(Step::Node)
        .collect();
    while let Some(step) = pending.pop() {
        if let Step::Node(Node::Text(text) | Node::CData(text)) = step {
            run.push_str(text.as_str());
            continue;
        }
        if !run.is_empty() {
            said.push(format!("t{}", std::mem::take(&mut run)));
        }
        match step {
            Step::Node(Node::Element(element)) => {
                said.push(format!("<{}", element.name()));
                for attribute in element.attributes() {
                    said.push(format!("@{}={}", attribute.name(), attribute.value()));
                }
                pending.push(Step::End);
                pending.extend(element.content().iter().rev().map(Step::Node));
            }
            Step::Node(Node::Comment(markup)) => said.push(format!("!{}", markup.as_str())),
            Step::Node(Node::Instruction(markup)) => said.push(format!("?{}", markup.as_str())),
            Step::Node(Node::Doctype(markup)) => said.push(format!("d{}", markup.as_str())),
            Step::Node(Node::Text(_) | Node::CData(_)) => {}
            Step::End => said.push(">".to_owned()),
        }
    }
    if !run.is_empty() {
        said.push(format!("t{run}"));
    }
    said
}
