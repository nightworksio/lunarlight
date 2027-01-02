//! How long the value is that comes right after its sign: in a query, in a
//! cookie header and in the parameters of an `Authorization`.

use std::ops::Range;

use super::{ESCAPED_AMPERSAND, is_name, is_word};
use crate::scan::{self, is_space};

/// How long the value is that comes right after `=` in a query.
pub(super) fn queried(rest: &[u8]) -> usize {
    let mut end = 0_usize;
    loop {
        end = end.saturating_add(scan::run(rest.get(end..).unwrap_or_default(), |byte| {
            !b" \t&;\"'\\".contains(&byte)
        }));
        match rest.get(end..) {
            // A path, and neither an escape nor a quote.
            Some([b'\\', next, ..]) if !b"\"'nrt\\".contains(next) => end = end.saturating_add(2),
            _ => return end,
        }
    }
}

/// How long the value is that comes right after an `=` written escaped, up to
/// what ends a value in a query, or `%26`.
pub(super) fn escaped_end(rest: &[u8]) -> usize {
    let value = |byte: u8| !b" \t&;\"'\\%".contains(&byte);
    let mut end = scan::run(rest, value);
    while rest.get(end..).is_some_and(|more| {
        more.starts_with(b"%")
            && !more
                .get(..ESCAPED_AMPERSAND.len())
                .is_some_and(|sign| sign.eq_ignore_ascii_case(ESCAPED_AMPERSAND.as_bytes()))
    }) {
        let after = end.saturating_add(1);
        end = after.saturating_add(scan::run(rest.get(after..).unwrap_or_default(), value));
    }
    end
}

/// The pairs of a cookie header.
pub(super) fn pairs(rest: &[u8]) -> Option<Range<usize>> {
    let mut end = pair(rest)?;
    loop {
        let more = rest.get(end..)?;
        let gap = scan::run(more.get(1..).unwrap_or_default(), is_space).saturating_add(1);
        match more.get(gap..).and_then(pair) {
            Some(next) if more.starts_with(b";") => {
                end = end.saturating_add(gap.saturating_add(next));
            }
            _ => return Some(0..end),
        }
    }
}

/// How long the pair is that `text` begins with.
fn pair(text: &[u8]) -> Option<usize> {
    let name = scan::run(scan::window(text), |byte| !b" \t=;\"'".contains(&byte));
    let value = text.get(name..)?.strip_prefix(b"=").filter(|_| name > 0)?;
    let value = scan::run(value, |byte| !b" \t;\"'".contains(&byte));
    Some(name.saturating_add(1).saturating_add(value))
}

/// How long the parameters are that `rest` begins with: `username="…", uri=…`.
pub(super) fn parameters(rest: &[u8]) -> Option<usize> {
    let mut end = parameter(rest)?;
    loop {
        let more = rest.get(end..)?;
        let gap = scan::run(more, |byte| byte == b',' || is_space(byte));
        match more.get(gap..).and_then(parameter) {
            Some(next) if more.get(..gap)?.contains(&b',') => {
                end = end.saturating_add(gap.saturating_add(next));
            }
            _ => return Some(end),
        }
    }
}

/// How long the parameter is that `text` begins with.
fn parameter(text: &[u8]) -> Option<usize> {
    let name = scan::run(text, |byte| is_name(byte) || byte == b'*');
    let value = text.get(name..)?.strip_prefix(b"=").filter(|_| name > 0)?;
    let escapes = scan::run(value, |byte| byte == b'\\');
    let length = match value.get(escapes..)?.strip_prefix(b"\"") {
        Some(quoted) => {
            let end = scan::run(quoted, |byte| byte != b'"');
            escapes
                .saturating_add(1)
                .saturating_add(end.saturating_add(1).min(quoted.len()))
        }
        None => scan::run(value, |byte| byte != b',' && is_word(byte)),
    };
    (length > 0).then_some(name.saturating_add(1).saturating_add(length))
}
