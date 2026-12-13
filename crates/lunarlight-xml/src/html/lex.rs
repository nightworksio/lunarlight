//! HTML's tokens, found as WHATWG's tokenizer finds them, with the bytes
//! of each.
//!
//! Each function here reads one token at a byte of the text and says where
//! it ends, so that the tokens lie end to end and cover every byte. What
//! state the tokenizer is in, raw text or markup, is the tree's to say: it
//! is the element just opened that decides it.

use std::ops::Range;

use crate::decode::html;
use crate::error::{Error, Kind};
use crate::html::names::Raw;
use crate::node::{Attribute, Markup, Quote, Written};

/// A start tag, read whole.
#[derive(Debug)]
pub(super) struct Tag<'t> {
    pub(super) outer: Range<usize>,
    pub(super) name: &'t str,
    pub(super) attributes: Vec<Attribute<'t>>,
    /// Whether it ends in `/>`. Only an element of SVG or `MathML` is closed
    /// by that; on any other the slash is passed over.
    pub(super) slash: bool,
}

/// One token.
#[derive(Debug)]
pub(super) enum Token<'t> {
    /// Text, to the next byte that starts markup.
    Text(Range<usize>),
    Start(Tag<'t>),
    End {
        outer: Range<usize>,
        name: &'t str,
    },
    /// A comment, or what a browser reads as one: `<?…>`, `<!…>` and `</…>`
    /// where no name follows `</`.
    Comment(Markup<'t>),
    Doctype(Markup<'t>),
    /// A CDATA section, read only in SVG and `MathML`: its outer bytes and
    /// what it holds.
    CData(Range<usize>, Range<usize>),
    /// `</>`, which a browser passes over.
    Stray(Range<usize>),
    Eof,
}

/// Whether `byte` is space as HTML counts it: the ASCII whitespace of the
/// WHATWG Infra standard, which HTML's tokenizer reads. A form feed is
/// space; a carriage return is, because a browser reads every one as a line
/// feed. XML's space (`name::is_space`) looks alike and follows XML 1.0,
/// which has no form feed, so the two are kept apart.
pub(super) const fn is_space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | b'\x0c' | b'\r' | b' ')
}

fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while bytes.get(at).is_some_and(|byte| is_space(*byte)) {
        at = at.saturating_add(1);
    }
    at
}

/// Whether the `<` at `at` starts markup. One before anything else, a space
/// or a digit among them, is text, as it is at the end of the text.
fn opens(bytes: &[u8], at: usize) -> bool {
    match bytes.get(at.saturating_add(1)) {
        Some(byte) if byte.is_ascii_alphabetic() => true,
        Some(b'!' | b'?') => true,
        Some(b'/') => bytes.get(at.saturating_add(2)).is_some(),
        _ => false,
    }
}

/// The token at `at`. A CDATA section is read where `cdata` says the
/// element open allows one; elsewhere `<![CDATA[` starts a comment.
///
/// # Errors
///
/// [`Kind::Syntax`] for a tag the text ends in. A browser drops such a tag,
/// and with it every byte from its `<`, so it is refused rather than read
/// as something it is not.
pub(super) fn token(text: &str, at: usize, cdata: bool) -> Result<Token<'_>, Error> {
    let bytes = text.as_bytes();
    match bytes.get(at) {
        None => Ok(Token::Eof),
        Some(b'<') if opens(bytes, at) => markup(text, at, cdata),
        Some(_) => {
            let mut end = at.saturating_add(1);
            while let Some(found) = bytes.get(end..).and_then(|rest| find(rest, b'<')) {
                end = end.saturating_add(found);
                if opens(bytes, end) {
                    return Ok(Token::Text(at..end));
                }
                end = end.saturating_add(1);
            }
            Ok(Token::Text(at..text.len()))
        }
    }
}

fn find(bytes: &[u8], byte: u8) -> Option<usize> {
    bytes.iter().position(|found| *found == byte)
}

fn starts(bytes: &[u8], at: usize, prefix: &[u8]) -> bool {
    bytes
        .get(at..at.saturating_add(prefix.len()))
        .is_some_and(|written| written.eq_ignore_ascii_case(prefix))
}

/// The markup whose `<` is at `at`.
fn markup(text: &str, at: usize, cdata: bool) -> Result<Token<'_>, Error> {
    let bytes = text.as_bytes();
    match bytes.get(at.saturating_add(1)) {
        Some(b'!') if bytes.get(at.saturating_add(2)..at.saturating_add(4)) == Some(b"--") => {
            Ok(comment(text, at))
        }
        Some(b'!') if starts(bytes, at.saturating_add(2), b"doctype") => Ok(doctype(text, at)),
        Some(b'!')
            if cdata
                && bytes.get(at.saturating_add(2)..at.saturating_add(9)) == Some(b"[CDATA[") =>
        {
            let inner = at.saturating_add(9);
            let (close, end) = bytes
                .get(inner..)
                .and_then(|rest| rest.windows(3).position(|three| three == b"]]>"))
                .map_or((text.len(), text.len()), |found| {
                    (
                        inner.saturating_add(found),
                        inner.saturating_add(found).saturating_add(3),
                    )
                });
            Ok(Token::CData(at..end, inner..close))
        }
        Some(b'!') => Ok(bogus(text, at, at.saturating_add(2))),
        Some(b'?') => Ok(bogus(text, at, at.saturating_add(1))),
        Some(b'/') => match bytes.get(at.saturating_add(2)) {
            Some(b'>') => Ok(Token::Stray(at..at.saturating_add(3))),
            Some(byte) if byte.is_ascii_alphabetic() => {
                let tag = tag(text, at.saturating_add(2), at)?;
                Ok(Token::End {
                    outer: tag.outer,
                    name: tag.name,
                })
            }
            _ => Ok(bogus(text, at, at.saturating_add(2))),
        },
        _ => Ok(Token::Start(tag(text, at.saturating_add(1), at)?)),
    }
}

/// A comment from `<!--`, to the first `-->` or `--!>`, or to the end of
/// the text. `<!-->` and `<!--->` are comments that hold nothing.
fn comment(text: &str, at: usize) -> Token<'_> {
    let bytes = text.as_bytes();
    let open = at.saturating_add(4);
    let rest = bytes.get(open..).unwrap_or_default();
    let (inner, end) = if rest.starts_with(b">") {
        (open..open, open.saturating_add(1))
    } else if rest.starts_with(b"->") {
        (open..open, open.saturating_add(2))
    } else {
        let closing = (0..rest.len()).find_map(|from| {
            let tail = rest.get(from..).unwrap_or_default();
            if tail.starts_with(b"-->") {
                Some((from, 3))
            } else if tail.starts_with(b"--!>") {
                Some((from, 4))
            } else {
                None
            }
        });
        if let Some((from, length)) = closing {
            (
                open..open.saturating_add(from),
                open.saturating_add(from).saturating_add(length),
            )
        } else {
            // The dashes the text ends in had begun to close it, so a browser
            // leaves them out of what it holds.
            let kept = ["--!", "--", "-"]
                .iter()
                .find_map(|tail| rest.strip_suffix(tail.as_bytes()))
                .map_or(rest.len(), <[u8]>::len);
            (open..open.saturating_add(kept), text.len())
        }
    };
    Token::Comment(Markup {
        outer: at..end,
        at: inner.start,
        raw: text.get(inner).unwrap_or_default(),
    })
}

/// What a browser reads as a comment that holds the text from `inner` to
/// the first `>`, or to the end of the text.
fn bogus(text: &str, at: usize, inner: usize) -> Token<'_> {
    let bytes = text.as_bytes();
    let (close, end) = bytes.get(inner..).and_then(|rest| find(rest, b'>')).map_or(
        (text.len(), text.len()),
        |found| {
            (
                inner.saturating_add(found),
                inner.saturating_add(found).saturating_add(1),
            )
        },
    );
    Token::Comment(Markup {
        outer: at..end,
        at: inner,
        raw: text.get(inner..close).unwrap_or_default(),
    })
}

/// A document type, from `<!DOCTYPE` to the first `>`, which ends it even
/// inside a quoted identifier, or to the end of the text. What it holds
/// starts after the space that follows `<!DOCTYPE`.
fn doctype(text: &str, at: usize) -> Token<'_> {
    let bytes = text.as_bytes();
    let inner = skip_space(bytes, at.saturating_add(9));
    let (close, end) = bytes.get(inner..).and_then(|rest| find(rest, b'>')).map_or(
        (text.len(), text.len()),
        |found| {
            (
                inner.saturating_add(found),
                inner.saturating_add(found).saturating_add(1),
            )
        },
    );
    Token::Doctype(Markup {
        outer: at..end,
        at: inner,
        raw: text.get(inner..close).unwrap_or_default(),
    })
}

/// The tag whose name starts at `name` and whose `<` is at `at`. An end
/// tag is read the same way: a browser reads its attributes, and drops
/// them.
fn tag(text: &str, name: usize, at: usize) -> Result<Tag<'_>, Error> {
    let bytes = text.as_bytes();
    let unended = || Error::new(Kind::Syntax, text, at);
    let mut next = name;
    while bytes
        .get(next)
        .is_some_and(|byte| !is_space(*byte) && !matches!(byte, b'/' | b'>'))
    {
        next = next.saturating_add(1);
    }
    let tag_name = text.get(name..next).unwrap_or_default();
    let mut attributes = Vec::new();
    loop {
        next = skip_space(bytes, next);
        match bytes.get(next) {
            None => return Err(unended()),
            Some(b'>') => {
                return Ok(finished(
                    at,
                    next.saturating_add(1),
                    tag_name,
                    attributes,
                    false,
                ));
            }
            Some(b'/') => match bytes.get(next.saturating_add(1)) {
                Some(b'>') => {
                    return Ok(finished(
                        at,
                        next.saturating_add(2),
                        tag_name,
                        attributes,
                        true,
                    ));
                }
                // A slash that does not end the tag is passed over.
                Some(_) => next = next.saturating_add(1),
                None => return Err(unended()),
            },
            Some(_) => {
                let (attribute, after) = attribute(text, next).ok_or_else(unended)?;
                attributes.push(attribute);
                next = after;
            }
        }
    }
}

fn finished<'t>(
    at: usize,
    end: usize,
    name: &'t str,
    attributes: Vec<Attribute<'t>>,
    slash: bool,
) -> Tag<'t> {
    Tag {
        outer: at..end,
        name,
        attributes,
        slash,
    }
}

/// The attribute whose name starts at `at`, and where the tag goes on after
/// it; `None` where the text ends in it. A name runs to a space, `/`, `>`
/// or `=`, but its first character may be `=`. A value may be quoted,
/// unquoted, or not there at all.
fn attribute(text: &str, at: usize) -> Option<(Attribute<'_>, usize)> {
    let bytes = text.as_bytes();
    let mut next = at.saturating_add(1);
    while bytes
        .get(next)
        .is_some_and(|byte| !is_space(*byte) && !matches!(byte, b'/' | b'>' | b'='))
    {
        next = next.saturating_add(1);
    }
    let name = text.get(at..next).unwrap_or_default();
    let equals = skip_space(bytes, next);
    if bytes.get(equals) != Some(&b'=') {
        let attribute = Attribute::html(name, at, next..next, Written::NameOnly, "".into());
        return Some((attribute, next));
    }
    let opening = skip_space(bytes, equals.saturating_add(1));
    let (value, written, after) = match *bytes.get(opening)? {
        quote @ (b'"' | b'\'') => {
            let close = opening
                .saturating_add(1)
                .saturating_add(find(bytes.get(opening.saturating_add(1)..)?, quote)?);
            let quote = if quote == b'"' {
                Quote::Double
            } else {
                Quote::Single
            };
            (
                opening.saturating_add(1)..close,
                Written::Quoted(quote),
                close.saturating_add(1),
            )
        }
        // `a=>` has an empty value, and the `>` ends the tag.
        b'>' => (opening..opening, Written::Unquoted, opening),
        _ => {
            let mut end = opening;
            while bytes
                .get(end)
                .is_some_and(|byte| !is_space(*byte) && *byte != b'>')
            {
                end = end.saturating_add(1);
            }
            bytes.get(end)?;
            (opening..end, Written::Unquoted, end)
        }
    };
    let said = html(text.get(value.clone()).unwrap_or_default(), true);
    Some((Attribute::html(name, at, value, written, said), after))
}

/// Where the raw text of an element named `name`, starting at `at`, ends:
/// at its end tag, or at the end of the text. `name` is folded.
pub(super) fn raw_end(text: &str, at: usize, raw: Raw, name: &str) -> usize {
    let bytes = text.as_bytes();
    let closes = |from: usize| {
        bytes.get(from..from.saturating_add(2)) == Some(b"</")
            && starts(bytes, from.saturating_add(2), name.as_bytes())
            && ends_name(bytes, from.saturating_add(2).saturating_add(name.len()))
    };
    match raw {
        Raw::Plain => text.len(),
        Raw::Text | Raw::Escapable => (at..text.len())
            .find(|from| closes(*from))
            .unwrap_or(text.len()),
        Raw::Script => script_end(bytes, at, closes),
    }
}

/// Whether a name that ends at `at` is followed by what ends a tag's name.
fn ends_name(bytes: &[u8], at: usize) -> bool {
    bytes
        .get(at)
        .is_some_and(|byte| is_space(*byte) || matches!(byte, b'/' | b'>'))
}

/// Where a script that starts at `at` ends. Inside `<!--`, a `<script>`
/// starts a stretch in which `</script>` closes the stretch rather than
/// the script, as a browser reads it; `-->` ends both.
fn script_end(bytes: &[u8], at: usize, closes: impl Fn(usize) -> bool) -> usize {
    #[derive(PartialEq)]
    enum State {
        Data,
        Escaped,
        Doubled,
    }
    let mut state = State::Data;
    let mut from = at;
    while from < bytes.len() {
        let dashed =
            from >= at.saturating_add(2) && bytes.get(from.saturating_sub(2)..from) == Some(b"--");
        match state {
            State::Data if closes(from) => return from,
            State::Data if bytes.get(from..from.saturating_add(4)) == Some(b"<!--") => {
                state = State::Escaped;
                from = from.saturating_add(4);
                continue;
            }
            State::Escaped | State::Doubled if dashed && bytes.get(from) == Some(&b'>') => {
                state = State::Data;
            }
            State::Escaped if closes(from) => return from,
            State::Escaped
                if starts(bytes, from, b"<script") && ends_name(bytes, from.saturating_add(7)) =>
            {
                state = State::Doubled;
            }
            State::Doubled if closes(from) => state = State::Escaped,
            _ => {}
        }
        from = from.saturating_add(1);
    }
    bytes.len()
}

#[cfg(test)]
mod tests;
