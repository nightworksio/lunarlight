//! What the xml targets choose from their first byte, and what every part
//! and every refusal they meet promises. It is no target itself: `xml_parse`
//! and `xml_read` each take it in.

use std::ops::Range;

use lunarlight_xml::{
    Attribute, Doctype, Element, Entities, Error, Kind, Markup, Node, Options, Quote, Text, Written,
};

/// The options a byte chose, with the limits they hold a document to.
pub struct Chosen {
    pub options: Options,
    pub depth: usize,
    pub text: usize,
    pub html: bool,
    pub flat: bool,
}

/// The options `choice` names: a depth of one, two, eight or 128, a bound
/// on an element's text or none, a document type passed over or refused,
/// each way to read an entity XML does not define, XML or HTML, and
/// whether what nests past the depth is read beside the deepest.
pub fn chosen(choice: u8) -> Chosen {
    let depth = [1, 2, 8, 128][usize::from(choice & 3)];
    let mut options = Options::new(depth);
    let mut text = usize::MAX;
    if choice & 4 != 0 {
        text = 8;
        options = options.text(text);
    }
    if choice & 8 != 0 {
        options = options.doctype(Doctype::Named);
    }
    options = options.entities(match (choice >> 4) & 3 {
        1 => Entities::Kept,
        2 => Entities::Html,
        _ => Entities::Refused,
    });
    let html = choice & 64 != 0;
    if html {
        options = options.html();
    }
    let flat = choice & 128 != 0;
    if flat {
        options = options.flat();
    }
    Chosen {
        options,
        depth,
        text,
        html,
        flat,
    }
}

/// A refusal says what it is in the same words everywhere, where it is,
/// and on which line, and passes a limit only by the one that was set.
/// HTML refuses only a tag the text ends in, and what passes a limit or
/// stands at the top of a document beside the one element `parse` takes.
pub fn refused(text: &str, error: &Error, chosen: &Chosen) {
    assert_eq!(error.kind(), error.reason().name(), "{error:?}");
    assert!(text.is_char_boundary(error.at()), "{error:?}");
    let before = &text.as_bytes()[..error.at()];
    let lines = before.iter().filter(|byte| **byte == b'\n').count();
    assert_eq!(error.line(), lines + 1, "{error:?}");
    assert_eq!(
        error.to_string(),
        format!("line {}: {}", error.line(), error.reason())
    );
    match error.reason() {
        Kind::TooDeep { limit } => {
            assert_eq!(limit, chosen.depth);
            assert!(!(chosen.html && chosen.flat), "flat HTML refuses no depth");
        }
        Kind::TooLong { limit } => assert_eq!(limit, chosen.text),
        reason => assert!(
            !chosen.html || matches!(reason, Kind::Syntax | Kind::NoRoot | Kind::SecondRoot),
            "HTML refuses no {reason:?}"
        ),
    }
}

/// Where `range` is, within `within` and on character boundaries of `text`.
pub fn inside(text: &str, range: &Range<usize>, within: &Range<usize>) {
    assert!(text.get(range.clone()).is_some(), "{range:?}");
    assert!(
        within.start <= range.start && range.end <= within.end,
        "{range:?} is outside {within:?}"
    );
}

/// A text is written where it says, and each of its characters is read
/// from bytes of it that follow the ones before.
pub fn text_part(text: &str, part: &Text<'_>) {
    inside(text, &part.inner(), &part.outer());
    assert_eq!(&text[part.inner()], part.raw());
    let mut said = String::new();
    let mut next = part.inner().start;
    for (bytes, char) in part.chars() {
        assert_eq!(bytes.start, next, "{bytes:?}");
        inside(text, &bytes, &part.inner());
        next = bytes.end;
        said.push(char);
    }
    assert_eq!(next, part.inner().end);
    assert_eq!(said, part.as_str());
}

/// A comment, instruction or document type holds what is written in it.
pub fn markup(text: &str, part: &Markup<'_>) {
    inside(text, &part.inner(), &part.outer());
    assert_eq!(&text[part.inner()], part.as_str());
}

/// Its name and each attribute are written where they say, in its start
/// tag and in order, and an attribute is found by its name.
pub fn element(text: &str, element: &Element<'_>) {
    let start = element.start_tag();
    inside(text, &start, &element.outer());
    inside(text, &element.inner(), &element.outer());
    let tag = &text[start.clone()];
    assert!(tag.starts_with('<') && tag.ends_with('>'), "{tag:?}");
    if element.is_self_closing() {
        assert!(tag.ends_with("/>"), "{tag:?}");
    }
    assert!(!element.name().is_empty());
    assert_eq!(&text[element.name_span()], element.name());
    match element.prefix() {
        Some(prefix) => assert_eq!(element.name(), format!("{prefix}:{}", element.local())),
        None => assert_eq!(element.name(), element.local()),
    }
    if let Some(end) = element.end_tag() {
        inside(text, &end, &element.outer());
        assert!(end.is_empty() || text[end].starts_with("</"));
    }
    let mut after = element.name_span().end;
    for attribute in element.attributes() {
        written(text, attribute, &start);
        assert!(attribute.outer().start >= after, "{:?}", attribute.outer());
        after = attribute.outer().end;
        let first = element
            .attribute(attribute.name())
            .expect("an attribute is found by its name");
        assert!(first.outer().start <= attribute.outer().start);
        assert_eq!(element.value(attribute.name()), Some(first.value()));
    }
}

/// An attribute's name and value are where it says, between their quotes.
fn written(text: &str, attribute: &Attribute<'_>, tag: &Range<usize>) {
    let outer = attribute.outer();
    inside(text, &outer, tag);
    inside(text, &attribute.name_span(), &outer);
    inside(text, &attribute.value_span(), &outer);
    assert_eq!(attribute.name_span().start, outer.start);
    assert_eq!(&text[attribute.name_span()], attribute.name());
    let value = attribute.value_span();
    match attribute.written() {
        Written::Quoted(quote) => {
            let quote = quote.char().to_string();
            assert_eq!(&text[value.start - 1..value.start], quote);
            assert_eq!(&text[value.end..outer.end], quote);
            assert_eq!(attribute.quote().char().to_string(), quote);
        }
        Written::Unquoted => {
            assert_eq!(value.end, outer.end);
            assert_eq!(attribute.quote(), Quote::Double);
        }
        Written::NameOnly => {
            assert_eq!(value, attribute.name_span().end..attribute.name_span().end);
            assert_eq!(attribute.value(), "");
        }
    }
}

/// Every part of `root`, and of every element in it, is where it says, and
/// what an element holds stands in order between its tags. In XML it fills
/// them: every byte between them is in one part.
pub fn tree(text: &str, root: &Element<'_>, html: bool) {
    // A walk of its own, so a deep tree does not overflow the stack here.
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        element(text, parent);
        if !parent.is_self_closing() && !parent.is_void() {
            assert!(parent.end_tag().is_some(), "{parent:?} has no end");
        }
        let inner = parent.inner();
        let mut at = inner.start;
        for node in parent.content() {
            let outer = node.outer();
            inside(text, &outer, &inner);
            if html {
                assert!(outer.start >= at, "{outer:?} before {at}");
            } else {
                assert_eq!(outer.start, at, "{outer:?} does not follow {at}");
            }
            at = outer.end;
            match node {
                Node::Element(child) => pending.push(child),
                Node::Text(part) | Node::CData(part) => text_part(text, part),
                Node::Comment(part) | Node::Instruction(part) | Node::Doctype(part) => {
                    markup(text, part);
                }
            }
        }
        if !html {
            assert_eq!(at, inner.end, "{parent:?} is not filled");
        }
    }
}
