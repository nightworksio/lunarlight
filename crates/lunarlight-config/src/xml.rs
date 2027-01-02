//! A value at a path of an XML file: the text of an element, or the value
//! of an attribute, read by `lunarlight-xml` and set with every other byte
//! as it was.
//!
//! A document has one root element, which has a name, so a path starts with
//! it: `config.server.port` is the `<port>` in the `<server>` in the
//! `<config>` the document is. A name is the one the file writes, its
//! prefix with it, `s:Body`, so nothing is guessed about a namespace. Where
//! an element holds several of one name, the first is meant, and an index
//! after the name picks another: `config.server.1.port`. A last step that
//! starts with `@` is an attribute of the element before it,
//! `config.server.@name`. No name of XML starts with a digit or `@`.

use std::ops::Range;

use lunarlight_said::Message;
use lunarlight_xml::{
    Attribute, Document, Element, Escape, LineEnd, Node, Options, Quote, is_space, parse,
};

use crate::lined::{line_end, lines};
use crate::messages;
use crate::path::index;
use crate::{Error, Kind, Limits};

/// How deep the elements of a file may be nested.
pub const MOST_DEPTH: usize = 128;

/// How far an element is indented past the one it is in, in a file that
/// shows no indentation of its own.
const UNIT: &str = "  ";

/// Why an XML file is not read, or a value not written into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The file has a document type, which is never read: what one
    /// declares could make a small file large, or name another to fetch.
    Doctype,
    /// A reference to an entity that is not one of the five XML defines.
    Entity,
    /// The file has no element.
    NoRoot,
    /// The file is not XML.
    Malformed,
    /// The value holds a character no spelling makes XML, such as a control
    /// character.
    Unwritable,
}

impl Reason {
    /// The reason's name, in `snake_case`, the same in every language:
    /// `xml_` and what is wrong, as a PHP file's reasons are named `php_`
    /// and theirs, and `xml` alone for a file that is not XML.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Doctype => "xml_doctype",
            Self::Entity => "xml_entity",
            Self::NoRoot => "xml_no_root",
            Self::Malformed => "xml",
            Self::Unwritable => "xml_unwritable",
        }
    }
}

/// What the XML reader's `kind` is to this crate: elements nested past
/// the depth are its own [`Kind::TooDeep`], as a file of any format nested
/// past its bound is. The reader's bounds on an element's text and on a
/// document's nodes are not set here, so neither is ever answered: a file
/// is held to [`Limits`]' bytes and lines, which bound both.
const fn kind(kind: lunarlight_xml::Kind) -> Kind {
    match kind {
        lunarlight_xml::Kind::Doctype => Kind::Xml(Reason::Doctype),
        lunarlight_xml::Kind::Entity => Kind::Xml(Reason::Entity),
        lunarlight_xml::Kind::TooDeep { most: limit } => Kind::TooDeep { most: limit },
        lunarlight_xml::Kind::NoRoot => Kind::Xml(Reason::NoRoot),
        _ => Kind::Xml(Reason::Malformed),
    }
}

impl Reason {
    pub(crate) const fn message(self) -> Message<'static> {
        match self {
            Self::Doctype => messages::xml_doctype(),
            Self::Entity => messages::xml_entity(),
            Self::NoRoot => messages::xml_no_root(),
            Self::Malformed => messages::xml_malformed(),
            Self::Unwritable => messages::xml_unwritable(),
        }
    }
}

lunarlight_said::says!(Reason);

/// The value at `path` as text: an attribute's value, or the text of an
/// element, nothing for one that holds elements.
pub(crate) fn get(text: &str, path: &[&str], limits: Limits) -> Result<Option<String>, Error> {
    let (steps, attribute) = asked(path)?;
    let root = read(text, limits)?;
    let (element, left) = followed(&root, steps);
    Ok(element
        .filter(|_| left.is_empty())
        .and_then(|element| said(element, attribute)))
}

/// `text` with the value at `path` set to `value`, the elements on the way
/// and the attribute added where the file lacks them.
pub(crate) fn set(text: &str, path: &[&str], value: &str, limits: Limits) -> Result<String, Error> {
    let (steps, attribute) = asked(path)?;
    let root = read(text, limits)?;
    // A path of more names than elements may be deep makes a file that is
    // refused when it is read back, and the elements it adds are built a
    // level at a time, each over all those within it: so it is refused
    // before they are built, at no place, as the path is the reason.
    if steps.iter().filter(|step| index(step).is_none()).count() > MOST_DEPTH {
        return Err(Error::asked(Kind::TooDeep { most: MOST_DEPTH }).about(path));
    }
    let (found, left) = followed(&root, steps);
    let refused =
        |kind, element: &Element<'_>| Error::new(kind, text, element.outer().start).about(path);
    let element = found.ok_or_else(|| refused(Kind::NoPath, &root))?;
    if left.is_empty() && said(element, attribute).as_deref() == Some(value) {
        return Ok(text.to_owned());
    }
    let (at, new) = match (left.split_last(), attribute) {
        (None, Some(name)) => {
            let old = element.attribute(name);
            let quote = old.map_or(Quote::Double, Attribute::quote);
            let value = escaped(text, path, value, Some(quote))?;
            old.map_or_else(
                || {
                    let end = opened(element).start;
                    (end..end, format!(" {name}=\"{value}\""))
                },
                |old| (old.value_span(), value.clone()),
            )
        }
        (None, None) => {
            let texts = |node: &Node<'_>| matches!(node, Node::Text(_) | Node::CData(_));
            if !element.content().iter().all(texts) {
                return Err(refused(Kind::NotScalar, element));
            }
            let value = escaped(text, path, value, None)?;
            if element.is_self_closing() {
                (opened(element), format!(">{value}</{}>", element.name()))
            } else {
                (element.inner(), value)
            }
        }
        (Some((name, outer)), _) => {
            if left.iter().any(|step| index(step).is_some()) {
                return Err(refused(Kind::NoPath, element));
            }
            // Beside words, an element is a part of what they say.
            if element.own_text().contains(|char| !is_space(char)) {
                return Err(refused(Kind::Mismatch, element));
            }
            let value = escaped(text, path, value, attribute.map(|_| Quote::Double))?;
            let new = attribute.map_or_else(
                || format!("<{name}>{value}</{name}>"),
                |attribute| format!("<{name} {attribute}=\"{value}\"/>"),
            );
            added(text, &root, element, outer, &new, limits.most_bytes())
        }
    };
    let before = text.get(..at.start).unwrap_or_default();
    let after = text.get(at.end..).unwrap_or_default();
    let written = format!("{before}{new}{after}");
    // A step that is no name of XML would be read as anything else, so what
    // is written is read back, and is handed out where it says what was
    // asked. A name that is found again is one, so nothing else changed.
    match get(&written, path, limits) {
        Err(error) if error.reason().is_bound() => Err(error),
        said => said
            .ok()
            .flatten()
            .filter(|said| said == value)
            .map(|_| written)
            .ok_or_else(|| Error::asked(Kind::Key).about(path)),
    }
}

/// The names of the elements `path` goes through, with the indexes among
/// them, and the name of the attribute it ends at, where it ends at one.
fn asked<'p>(path: &'p [&'p str]) -> Result<(&'p [&'p str], Option<&'p str>), Error> {
    let ended = path
        .split_last()
        .and_then(|(last, steps)| Some((steps, last.strip_prefix('@')?)));
    let (steps, attribute) = ended.map_or((path, None), |(steps, name)| (steps, Some(name)));
    let nameless = attribute == Some("") || steps.iter().any(|step| step.starts_with('@'));
    if steps.is_empty() || nameless {
        return Err(Error::asked(Kind::Path));
    }
    Ok((steps, attribute))
}

/// The root element of `text`, whole.
fn read(text: &str, limits: Limits) -> Result<Element<'_>, Error> {
    lines(text, limits)?;
    parse(text, Options::new(MOST_DEPTH))
        .map(Document::into_root)
        .map_err(|error| Error::new(kind(error.reason()), text, error.at()))
}

/// The element the longest start of `steps` leads to from the document that
/// holds `root`, and the steps that are left.
fn followed<'e, 't, 'p>(
    root: &'e Element<'t>,
    steps: &'p [&'p str],
) -> (Option<&'e Element<'t>>, &'p [&'p str]) {
    let mut element: Option<&'e Element<'t>> = None;
    // The elements beside the one reached that have its name, for an index
    // to pick from: none after an index.
    let mut same: Vec<&'e Element<'t>> = Vec::new();
    let mut left = steps;
    while let [step, rest @ ..] = left {
        let next = if let Some(index) = index(step) {
            let picked = same.get(index).copied();
            same.clear();
            picked
        } else {
            same = element.map_or_else(|| vec![root], |held| held.children().collect());
            same.retain(|one| one.name() == *step);
            same.first().copied()
        };
        if next.is_none() {
            break;
        }
        element = next;
        left = rest;
    }
    (element, left)
}

/// What `element` says, or its attribute of that name: nothing where it
/// has no such attribute, and for an element that holds elements.
fn said(element: &Element<'_>, attribute: Option<&str>) -> Option<String> {
    match attribute {
        Some(name) => element.value(name).map(str::to_owned),
        None if element.children().next().is_some() => None,
        None => Some(element.own_text()),
    }
}

/// `value`, which goes to `path`, as it is written between `quote`s, or as
/// an element's text with the line end of `text`.
fn escaped(text: &str, path: &[&str], value: &str, quote: Option<Quote>) -> Result<String, Error> {
    let line = if line_end(text) == "\r\n" {
        LineEnd::CrLf
    } else {
        LineEnd::Lf
    };
    let escape = Escape::new().line(line);
    quote
        .map_or_else(
            || escape.text(value),
            |quote| escape.attribute(value, quote),
        )
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| Error::asked(Kind::Xml(Reason::Unwritable)).about(path))
}

/// From past the name and the attributes of `element`'s start tag to its
/// end: where an attribute goes, and what is written over to open an
/// element written `<a/>`.
fn opened(element: &Element<'_>) -> Range<usize> {
    let named = element.name_span().end;
    let last = element.attributes().last();
    last.map_or(named, |last| last.outer().end)..element.start_tag().end
}

/// Where `new` goes as the last element in `element`, within an element of
/// each name in `outer`, and what is written there: on lines of its own
/// where the elements beside it, or `element` itself, have one, and on the
/// line of `element` otherwise.
///
/// Each element is indented a step deeper than the one it is in, by as
/// much as the file indents, so the elements stop once what is written
/// passes `most` bytes: the file is refused for its bytes once it is read
/// back, at the same byte, as what comes before that byte is written all
/// the same.
fn added(
    text: &str,
    root: &Element<'_>,
    element: &Element<'_>,
    outer: &[&str],
    new: &str,
    most: usize,
) -> (Range<usize>, String) {
    let end = line_end(text);
    let own = margin(text, element);
    let unit = root
        .children()
        .next()
        .and_then(|child| margin(text, child))
        .filter(|margin| !margin.is_empty())
        .unwrap_or(UNIT);
    let last = element.children().last();
    let beside = last.map_or_else(
        || own.map(|own| format!("{own}{unit}")),
        |last| margin(text, last).map(str::to_owned),
    );
    // What each element starts after: a line end and its indentation, or
    // nothing.
    let (mut line, unit) =
        beside.map_or_else(|| (String::new(), ""), |own| (format!("{end}{own}"), unit));
    let mut opens = line.clone();
    let mut closes = Vec::with_capacity(outer.len());
    for name in outer {
        if opens.len() > most {
            break;
        }
        closes.push(format!("{line}</{name}>"));
        line.push_str(unit);
        opens.push('<');
        opens.push_str(name);
        opens.push('>');
        opens.push_str(&line);
    }
    let closes: String = closes.iter().rev().map(String::as_str).collect();
    let new = format!("{opens}{new}{closes}");
    // The end tag of an element that held none goes on a line of its own.
    let closing = own.map(|own| format!("{end}{own}")).unwrap_or_default();
    if element.is_self_closing() {
        let name = element.name();
        return (opened(element), format!(">{new}{closing}</{name}>"));
    }
    let inner = element.inner();
    let held = text.get(inner.clone()).unwrap_or_default();
    let tail = inner
        .start
        .saturating_add(held.trim_end_matches(is_space).len());
    let rest = text.get(tail..inner.end).unwrap_or_default();
    if last.is_some() || closing.is_empty() || rest.contains(['\n', '\r']) {
        (tail..tail, new)
    } else {
        (tail..inner.end, format!("{new}{closing}"))
    }
}

/// What stands before `element` on its line, where it is white space alone.
fn margin<'t>(text: &'t str, element: &Element<'_>) -> Option<&'t str> {
    let before = text.get(..element.outer().start)?;
    let line = before.rsplit(['\n', '\r']).next()?;
    let line = line.strip_prefix('\u{feff}').unwrap_or(line);
    line.chars().all(is_space).then_some(line)
}

#[cfg(test)]
mod tests;
