//! A config file's text read into its settings, a character at a time as
//! git's own reader reads it.
//!
//! Every character that means something to the format is ASCII, so the
//! text is read a byte at a time, and the bytes of a character outside
//! ASCII are kept as they come: what is taken out or put in is ASCII, so
//! what is kept is UTF-8 still.

use lunarlight_lines::Place;

use crate::config::{Header, Setting};
use crate::{Error, Kind, Limits};

/// The bytes of a text and where the reading is in them.
struct Cursor<'a> {
    bytes: &'a [u8],
    /// The bytes of the given text before `bytes`, a byte order mark's,
    /// which a refusal's place counts as the caller gave the text.
    skipped: usize,
    at: usize,
    /// Where the last byte read starts, which a refusal names.
    last: usize,
    /// The line the next byte is on.
    line: usize,
    /// The line the last byte read was on, which a refusal names.
    here: usize,
}

impl Cursor<'_> {
    /// The next byte, a `\r\n` read as one `\n` as git reads it, or `None`
    /// at the end, which ends a line as a `\n` does.
    fn next(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.last = self.at;
        self.at = self.at.saturating_add(1);
        self.here = self.line;
        let byte = if byte == b'\r' && self.bytes.get(self.at) == Some(&b'\n') {
            self.at = self.at.saturating_add(1);
            b'\n'
        } else {
            byte
        };
        if byte == b'\n' {
            self.line = self.line.saturating_add(1);
        }
        Some(byte)
    }

    /// A refusal for `kind` at the last byte read, on its line.
    const fn refused(&self, kind: Kind) -> Error {
        Error::on(
            kind,
            Place::at(self.skipped.saturating_add(self.last), self.here),
        )
    }
}

/// Whether `byte` is white space as C's `isspace` says, as git asks it.
const fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `bytes`, which hold whole characters of UTF-8 with ASCII taken out or
/// put in, as text.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The headers `text` writes settings under, and its settings in order,
/// each naming its header there.
///
/// A header is kept once, and only once a setting is under it, so what is
/// read holds no more headers than settings and no more of a header's
/// bytes than the text does.
pub(crate) fn settings(text: &str, limits: Limits) -> Result<(Vec<Header>, Vec<Setting>), Error> {
    let most = limits.most_bytes();
    if text.len() > most {
        return Err(Error::new(Kind::TooLarge { most }, text, most));
    }
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut cursor = Cursor {
        bytes: body.as_bytes(),
        skipped: text.len().saturating_sub(body.len()),
        at: 0,
        last: 0,
        line: 1,
        here: 1,
    };
    let mut headers = Vec::new();
    // The header read last, until a setting is under it, and where the one
    // settings are under is in `headers`.
    let mut pending: Option<Header> = None;
    let mut under = None;
    let mut entries = Vec::new();
    let mut comment = false;
    while let Some(byte) = cursor.next() {
        if byte == b'\n' {
            comment = false;
        } else if comment || space(byte) {
            // A comment's text and white space between settings say nothing.
        } else if byte == b'#' || byte == b';' {
            comment = true;
        } else if byte == b'[' {
            pending = Some(header(&mut cursor)?);
        } else if byte.is_ascii_alphabetic() {
            let line = cursor.here;
            let (key, value) = setting(&mut cursor, byte)?;
            if let Some(header) = pending.take() {
                under = Some(headers.len());
                headers.push(header);
            }
            entries.push(Setting {
                header: under,
                key,
                value,
                line,
            });
        } else {
            return Err(cursor.refused(Kind::Key));
        }
    }
    Ok((headers, entries))
}

/// The section and the subsection a header names, read after its `[`.
///
/// `[remote "origin"]` keeps the subsection as written, with `\` before
/// any character taken as that character; `[remote.origin]`, the older
/// form, holds a subsection in lower case. A section's name is in lower
/// case either way, since git reads it in any.
fn header(cursor: &mut Cursor<'_>) -> Result<Header, Error> {
    let mut name = Vec::new();
    let mut subsection = None;
    loop {
        let byte = cursor.next().ok_or(cursor.refused(Kind::Header))?;
        if byte == b']' {
            break;
        }
        if space(byte) {
            subsection = Some(quoted(cursor, byte)?);
            break;
        }
        // A section's name is ASCII letters, digits, `-` and `.`, the dot
        // parting it from a subsection in the older form.
        if !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.')) {
            return Err(cursor.refused(Kind::Header));
        }
        name.push(byte.to_ascii_lowercase());
    }
    if name.is_empty() {
        return Err(cursor.refused(Kind::Header));
    }
    // A dot in the name parts the section from a subsection, as git joins
    // and parts them again: `[a.b "c"]` is the section `a` and `b.c`.
    let name = text(&name);
    let (section, subsection) = match (name.split_once('.'), subsection) {
        (Some((section, dotted)), None) => (section.to_owned(), Some(dotted.to_owned())),
        (Some((section, dotted)), Some(quoted)) => {
            (section.to_owned(), Some(format!("{dotted}.{quoted}")))
        }
        (None, subsection) => (name, subsection),
    };
    Ok(Header {
        section,
        subsection,
    })
}

/// A header's quoted subsection and its closing `]`, read from the white
/// space after the section's name, `first` the first of it.
fn quoted(cursor: &mut Cursor<'_>, first: u8) -> Result<String, Error> {
    let mut byte = first;
    while space(byte) {
        if byte == b'\n' {
            return Err(cursor.refused(Kind::Header));
        }
        byte = cursor.next().ok_or(cursor.refused(Kind::Header))?;
    }
    if byte != b'"' {
        return Err(cursor.refused(Kind::Header));
    }
    let mut subsection = Vec::new();
    loop {
        let byte = match cursor.next() {
            None | Some(b'\n') => return Err(cursor.refused(Kind::Header)),
            Some(b'"') => break,
            Some(b'\\') => match cursor.next() {
                None | Some(b'\n') => return Err(cursor.refused(Kind::Header)),
                Some(escaped) => escaped,
            },
            Some(byte) => byte,
        };
        subsection.push(byte);
    }
    if cursor.next() != Some(b']') {
        return Err(cursor.refused(Kind::Header));
    }
    Ok(text(&subsection))
}

/// A setting's name, in lower case, and its value, read from the name's
/// `first` letter to the end of its last line. A name with no `=` after it
/// has no value, which git reads as true.
fn setting(cursor: &mut Cursor<'_>, first: u8) -> Result<(String, Option<String>), Error> {
    let mut key = vec![first.to_ascii_lowercase()];
    let mut next = cursor.next();
    // The rest of a name is ASCII letters, digits and `-`.
    while let Some(byte) = next.filter(|byte| byte.is_ascii_alphanumeric() || *byte == b'-') {
        key.push(byte.to_ascii_lowercase());
        next = cursor.next();
    }
    while matches!(next, Some(b' ' | b'\t')) {
        next = cursor.next();
    }
    let value = match next {
        None | Some(b'\n') => None,
        Some(b'=') => Some(value(cursor)?),
        Some(_) => return Err(cursor.refused(Kind::Key)),
    };
    Ok((text(&key), value))
}

/// A value, read after its `=` to the end of its last line.
///
/// White space before it and after it is left out, and kept inside it, and
/// kept inside quotes wherever it is; a `"` opens and closes a quote and is
/// not kept; a `#` or a `;` outside quotes starts a comment; a `\` before a
/// line end carries the value on to the next line, and before `t`, `b`,
/// `n`, `\` or `"` is that character, a tab, a backspace or a line end.
fn value(cursor: &mut Cursor<'_>) -> Result<String, Error> {
    let mut value = Vec::new();
    let mut quote = false;
    let mut comment = false;
    // Where white space outside quotes started at the end of the value so
    // far, which is left out if nothing but more follows it.
    let mut trailing: Option<usize> = None;
    loop {
        let byte = match cursor.next() {
            None | Some(b'\n') if quote => return Err(cursor.refused(Kind::Unclosed)),
            None | Some(b'\n') => {
                if let Some(end) = trailing {
                    value.truncate(end);
                }
                return Ok(text(&value));
            }
            Some(byte) => byte,
        };
        if comment {
            continue;
        }
        if space(byte) && !quote {
            if !value.is_empty() {
                trailing = trailing.or(Some(value.len()));
                value.push(byte);
            }
            continue;
        }
        if !quote && (byte == b'#' || byte == b';') {
            comment = true;
            continue;
        }
        trailing = None;
        match byte {
            b'\\' => match cursor.next() {
                None | Some(b'\n') => {}
                Some(b't') => value.push(b'\t'),
                Some(b'b') => value.push(0x08),
                Some(b'n') => value.push(b'\n'),
                Some(escaped @ (b'\\' | b'"')) => value.push(escaped),
                Some(_) => return Err(cursor.refused(Kind::Escape)),
            },
            b'"' => quote = !quote,
            other => value.push(other),
        }
    }
}

#[cfg(test)]
mod tests;
