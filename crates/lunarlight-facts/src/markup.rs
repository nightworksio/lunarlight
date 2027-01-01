//! The tags of HTML, as a template writes them: a Vue component's, and
//! those of the HTML a PHP file holds outside its PHP.

use std::ops::Range;

use crate::location::next;

/// The elements whose inside is no text to a person, up to their own
/// closing tag.
#[cfg(feature = "php")]
const RAW: [&str; 2] = ["script", "style"];

/// An opening tag.
pub(crate) struct Tag<'source> {
    pub(crate) name: &'source str,
    pub(crate) attributes: Vec<Attribute>,
    /// The byte after it.
    pub(crate) end: usize,
    /// Whether nothing is in it: `<br />`. A PHP file's HTML is read as a
    /// browser reads it, where `/>` closes no element.
    #[cfg(feature = "script")]
    pub(crate) empty: bool,
    /// Whether it ends before the source does.
    pub(crate) closed: bool,
}

/// An attribute, by where its parts are.
pub(crate) struct Attribute {
    /// Where its name starts and ends. The PHP that may be in one is no
    /// part of the name, so whoever reads a name takes it from the source.
    pub(crate) named: Range<usize>,
    /// Its value with its quotes, where it has one.
    pub(crate) value: Option<Range<usize>>,
}

#[cfg(feature = "script")]
impl Attribute {
    /// Its name as `source`, the text it was read from, writes it. A Vue
    /// component holds no PHP, so the name is whole there.
    pub(crate) fn name<'source>(&self, source: &'source str) -> &'source str {
        source.get(self.named.clone()).unwrap_or_default()
    }
}

/// Whether `byte` is blank space between attributes.
pub(crate) fn blank(byte: u8) -> bool {
    byte.is_ascii_whitespace()
}

/// The first byte from `at` for which `stop` answers yes, or the end.
pub(crate) fn until(source: &str, at: usize, stop: impl Fn(u8) -> bool) -> usize {
    let rest = source.as_bytes().get(at..).unwrap_or_default();
    at.saturating_add(
        rest.iter()
            .position(|byte| stop(*byte))
            .unwrap_or(rest.len()),
    )
}

/// The opening tag at `open` of `source`, if one is there.
pub(crate) fn opening(source: &str, open: usize) -> Option<Tag<'_>> {
    let start = open.saturating_add(1);
    let first = source.as_bytes().get(start)?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut at = until(source, start, |byte| {
        blank(byte) || matches!(byte, b'/' | b'>')
    });
    let name = source.get(start..at)?;
    let mut attributes = Vec::new();
    let mut closed = true;
    loop {
        at = until(source, at, |byte| !blank(byte) && byte != b'/');
        match source.as_bytes().get(at) {
            None => {
                closed = false;
                break;
            }
            Some(b'>') => {
                at = at.saturating_add(1);
                break;
            }
            Some(_) => {}
        }
        let ends = |byte| blank(byte) || matches!(byte, b'/' | b'>' | b'=');
        let named = at..until(source, at.saturating_add(1), ends);
        let equals = until(source, named.end, |byte| !blank(byte));
        at = named.end;
        let mut value = None;
        if source.as_bytes().get(equals) == Some(&b'=') {
            let start = until(source, equals.saturating_add(1), |byte| !blank(byte));
            at = match source.as_bytes().get(start) {
                Some(quote @ (b'"' | b'\'')) => {
                    let end = until(source, start.saturating_add(1), |byte| byte == *quote);
                    source.len().min(end.saturating_add(1))
                }
                _ => until(source, start, |byte| blank(byte) || byte == b'>'),
            };
            value = Some(start..at);
        }
        attributes.push(Attribute { named, value });
    }
    Some(Tag {
        name,
        attributes,
        end: at,
        #[cfg(feature = "script")]
        empty: source.get(..at)?.ends_with("/>"),
        closed,
    })
}

/// The byte after the comment that is at `open` of `source`, where it is
/// closed. `<!-->` is one already.
pub(crate) fn comment_end(source: &str, open: usize) -> Option<usize> {
    let close = next(source, open.saturating_add(2), "-->")?;
    Some(close.saturating_add(3))
}

/// What a `<` of HTML starts.
#[cfg(feature = "php")]
pub(crate) enum Starts<'source> {
    Comment,
    Element(Tag<'source>),
    /// A closing tag, `<!DOCTYPE …>` or another declaration.
    Nothing,
}

/// What is at `open` of `source`, as a browser reads it, and the byte after
/// it where it is closed: after the closing tag of a script or a style sheet,
/// whose inside is no text. Nothing where the `<` there is text.
#[cfg(feature = "php")]
pub(crate) fn starting(source: &str, open: usize) -> Option<(Starts<'_>, Option<usize>)> {
    let rest = source.get(open..)?;
    if rest.starts_with("<!--") {
        return Some((Starts::Comment, comment_end(source, open)));
    }
    if rest.starts_with("<!") || opens(rest, "</") {
        let end = next(source, open, ">");
        return Some((Starts::Nothing, end.map(|end| end.saturating_add(1))));
    }
    let tag = opening(source, open)?;
    let end = tag.end;
    let end = tag
        .closed
        .then(|| raw(source, tag.name, end).unwrap_or(end));
    Some((Starts::Element(tag), end))
}

/// Whether `rest` starts with `prefix` and a letter: a tag.
#[cfg(feature = "php")]
pub(crate) fn opens(rest: &str, prefix: &str) -> bool {
    let named = rest
        .strip_prefix(prefix)
        .and_then(|name| name.bytes().next());
    named.is_some_and(|first| first.is_ascii_alphabetic())
}

/// Where the closing tag of a script or a style sheet named `name` is in
/// `source`, from `end`, where its opening tag ends: what is between them
/// is no text. Nothing for an element of another name; the end of the
/// source for one never closed.
#[cfg(feature = "php")]
pub(crate) fn raw(source: &str, name: &str, end: usize) -> Option<usize> {
    if !RAW.iter().any(|raw| raw.eq_ignore_ascii_case(name)) {
        return None;
    }
    let mut at = end;
    Some(loop {
        let Some(open) = next(source, at, "</") else {
            break source.len();
        };
        let start = open.saturating_add(2);
        let after = start.saturating_add(name.len());
        let named = source.get(start..after);
        // `</scripts>` closes no script.
        let ended = !source
            .as_bytes()
            .get(after)
            .is_some_and(u8::is_ascii_alphanumeric);
        if ended && named.is_some_and(|named| named.eq_ignore_ascii_case(name)) {
            break open;
        }
        at = start;
    })
}
