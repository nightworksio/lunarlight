//! A path and a rule's pattern, written as RFC 9309 compares them, and the
//! matcher that sets one against the other within a bound of work.
//!
//! A rule is a stranger's text, matched against every path a crawler asks
//! about. A regular expression built from it could be made to try every way
//! of placing its wildcards, which grows without end in the number of them.
//! The matcher here keeps one place to go back to, the last `*` it passed,
//! which is the usual way to match a wildcard: each step moves along the
//! path or along the rule, or goes back once to the byte after the place
//! it last went back to, so a rule costs at most its length times the
//! path's, and the caller's count of steps stops it sooner.

use lunarlight_encoding::percent::{Kept, unescape, write_escape};

#[cfg(test)]
mod tests;

/// `text` as RFC 9309 compares it: each byte outside ASCII percent-encoded,
/// a percent-encoding of an unreserved character decoded, and every other
/// percent-encoding written with capitals, so that `/café`,
/// `/caf%C3%A9` and `/caf%c3%a9` are one path and `/%62az` is `/baz`. A `%`
/// that starts no percent-encoding is a `%`.
///
/// In a `path`, a `*` and a `$` are written `%2A` and `%24`, as RFC 9309's
/// section 2.2.3 has a rule write them to match them as they are: in a rule
/// a `*` is a wildcard, and a `$` the end of the path where it ends the
/// rule, and itself, so `%24`, anywhere else.
///
/// It stops once it has written more than `most` bytes, and answers what
/// it has written: a start of the whole encoding, longer than `most`. A
/// caller that refuses what is longer than `most` so refuses it without
/// encoding the rest of a stranger's text, which may be far longer.
pub(crate) fn encoded(text: &str, path: bool, most: usize) -> String {
    let bytes = text.as_bytes();
    // An encoding writes at most three bytes past `most` before it stops.
    let mut written = String::with_capacity(bytes.len().min(most.saturating_add(3)));
    let mut at = 0;
    while written.len() <= most
        && let Some(&byte) = bytes.get(at)
    {
        let next = at.saturating_add(1);
        if let Some((value, _)) = bytes.get(at..).and_then(unescape) {
            // The unreserved characters of RFC 3986 mean themselves written
            // as a percent-encoding, and RFC 9309 has them decoded before a
            // path and a rule are compared.
            if Kept::UNRESERVED.keeps(value) {
                written.push(char::from(value));
            } else {
                write_escape(&mut written, value);
            }
            at = at.saturating_add(3);
            continue;
        }
        let special = match byte {
            b'*' => path,
            b'$' => path || next < bytes.len(),
            _ => !byte.is_ascii(),
        };
        if special {
            write_escape(&mut written, byte);
        } else {
            written.push(char::from(byte));
        }
        at = next;
    }
    written
}

/// Takes one step from what is `left`, or says that none is.
fn spend(left: &mut usize) -> Option<()> {
    *left = left.checked_sub(1)?;
    Some(())
}

/// Whether the rule `pattern`, written as [`encoded`] writes it, matches
/// `path` from its start, or nothing where the steps `left` run out first.
///
/// A `*` matches any run of bytes, the empty one too, and a `$` that ends
/// the pattern matches the end of the path; anywhere else a `$` is itself.
/// Without that `$`, the pattern matches a path it is a start of. Each turn
/// of either loop is a step.
pub(crate) fn matches(pattern: &str, path: &[u8], left: &mut usize) -> Option<bool> {
    let (pattern, anchored) = match pattern.strip_suffix('$') {
        Some(body) => (body.as_bytes(), true),
        None => (pattern.as_bytes(), false),
    };
    let mut on = 0;
    let mut at = 0;
    // The last `*` passed, and the byte of the path it was last tried from.
    let mut star = None;
    let mut from = 0;
    while let Some(&byte) = path.get(at) {
        spend(left)?;
        match pattern.get(on) {
            Some(b'*') => {
                star = Some(on);
                on = on.saturating_add(1);
                from = at;
            }
            Some(&wanted) if wanted == byte => {
                on = on.saturating_add(1);
                at = at.saturating_add(1);
            }
            None if !anchored => return Some(true),
            _ => {
                // With no `*` to go back to, the path is not matched.
                let Some(back) = star else {
                    return Some(false);
                };
                on = back.saturating_add(1);
                from = from.saturating_add(1);
                at = from;
            }
        }
    }
    while pattern.get(on) == Some(&b'*') {
        spend(left)?;
        on = on.saturating_add(1);
    }
    Some(on == pattern.len())
}
