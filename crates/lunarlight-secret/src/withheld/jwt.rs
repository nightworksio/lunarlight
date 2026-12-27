//! The one rule a JWT is told by, as a pattern every engine reads alike and as
//! the scanner the withholder reads it with.
//!
//! A service that refuses a bearer token says so with the token in its sentence,
//! and a JWT turns up there bare, with no name in front of it to say what it is.
//! Its shape says it alone, and [`JWT`] is that shape. `lunarlight-redact` takes
//! it as its `jwt` shape, and the twins in other languages hold theirs to it
//! through `tables.json`, so a token is the same token to every reader.
//!
//! The withholder does not compile the pattern: this crate takes no regular
//! expressions, so [`jwt_in`] reads the same rule by hand, and a test holds the
//! two to the same matches over the vectors of both components and every
//! near miss of a token.

use std::ops::Range;

/// A JWT, as a pattern that Rust, PCRE and JavaScript read alike: what may
/// stand before it, then the token itself as the first group.
///
/// - **The header** is a JSON object, which every JOSE library writes opening
///   `{"`, so it starts `eyJ`. It names its algorithm, so it is at least
///   `{"alg":""}`, fourteen characters of base64url: `eyJ` and eleven more.
///   That keeps out a short word that happens to start `eyJ`. A header whose
///   JSON opens with white space, as `{ "` does (`eyAi`), is not taken: no JOSE
///   library writes one, and a start widened to every encoding of `{` would
///   take in words of prose.
/// - **A signed token** is the header, a dot, the payload, a dot and the
///   signature. The payload of a JWT is its claims, a JSON object (RFC 7519,
///   section 7.2), so it starts `eyJ` too. That second anchor is what keeps
///   a dotted name after a header out, and it is why no part needs a length of
///   its own. A JWS over anything else is a signature on content, not a token
///   somebody presents. The signature may be empty: an unsecured JWT
///   (`"alg":"none"`) still carries the claims somebody presents.
/// - **An encrypted token** is the header and four parts, each after a dot:
///   the encrypted key, which is empty where the key is agreed beforehand
///   (`dir`, ECDH-ES), the initialization vector, the ciphertext and the tag,
///   none of them empty. None of these has a shape of its own, so five parts
///   are what tell one. It is tried first, so that a token of five parts is
///   never taken as the three of a signed one with two left showing.
/// - **What stands before it** is the start, or a byte base64url does not
///   write, or an escape, `\n`, `\r`, `\t` or a percent-encoded byte such as
///   `%0A`: a token logged inside a JSON string or a URL follows one, and the
///   escape's last characters are base64url's own. A token glued to a word is
///   the word's tail, and a search that tried each `eyJ` in a run of them
///   would read the run once for every one.
/// - **It ends** at its last part. A full stop after it is the sentence's.
///
/// Each place a search may start reads at most five parts, so it reads in
/// time linear in the text in every engine, also where PCRE and JavaScript
/// go back to try another way.
pub const JWT: &str = r"(?:^|[^A-Za-z0-9_-]|\\[nrt]|%[0-9A-Fa-f]{2})(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))";

/// What a token starts with, a JSON object's `{"`.
const OPENING: &str = "eyJ";

/// The fewest characters of a header, `{"alg":""}` in base64url.
const SHORTEST_HEADER: usize = 14;

/// The fewest bytes of a token: a header, and a signed one's payload and signature at
/// their shortest.
const SHORTEST_TOKEN: usize = SHORTEST_HEADER.saturating_add(".eyJ.".len());

/// Where the first JWT in `text` at or after `from` is, as [`JWT`]'s first
/// group finds it.
pub(crate) fn jwt_in(text: &str, from: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    // A start that runs on from a word is passed over before its run is read,
    // so that a long run of `eyJ` is read once, and not again from each of
    // its starts.
    text.get(from..)
        .filter(|rest| rest.len() >= SHORTEST_TOKEN)?
        .match_indices(OPENING)
        .filter_map(|(at, _)| from.checked_add(at))
        .filter(|&start| begins(bytes, start))
        .find_map(|start| {
            let length = token(text.get(start..)?)?;
            Some(start..start.checked_add(length)?)
        })
}

/// Whether a token may begin at `at`: at the start, after a byte base64url
/// does not write, or after an escape whose last characters are its own.
fn begins(bytes: &[u8], at: usize) -> bool {
    let back = |by: usize| {
        at.checked_sub(by)
            .and_then(|before| bytes.get(before))
            .copied()
    };
    match back(1) {
        None => true,
        Some(byte) if !is_base64url(byte) => true,
        Some(byte) => {
            let escaped = matches!(byte, b'n' | b'r' | b't') && back(2) == Some(b'\\');
            let encoded = byte.is_ascii_hexdigit()
                && back(2).is_some_and(|byte| byte.is_ascii_hexdigit())
                && back(3) == Some(b'%');
            escaped || encoded
        }
    }
}

/// How long the token `text` starts with is, where it starts one: a header
/// and then the four parts of an encrypted token or the payload and
/// signature of a signed one.
fn token(text: &str) -> Option<usize> {
    let header = base64url_run(text);
    if header < SHORTEST_HEADER {
        return None;
    }
    let second = text.get(header..)?.strip_prefix('.')?;
    let after = encrypted(second).or_else(|| signed(second))?;
    text.len().checked_sub(after.len())
}

/// What follows an encrypted token's tag, where `key`, the text after its
/// header's dot, starts the rest of one: the encrypted key, empty or not,
/// then the initialization vector, the ciphertext and the tag, each a dot and
/// a run that is not empty.
fn encrypted(key: &str) -> Option<&str> {
    let mut rest = key.get(base64url_run(key)..)?;
    for _ in 0..3 {
        rest = rest.strip_prefix('.')?;
        let run = base64url_run(rest);
        if run == 0 {
            return None;
        }
        rest = rest.get(run..)?;
    }
    Some(rest)
}

/// What follows a signed token's signature, where `payload`, the text after
/// its header's dot, starts the rest of one: a payload that starts `eyJ`, a
/// dot and a signature, empty or not.
fn signed(payload: &str) -> Option<&str> {
    if !payload.starts_with(OPENING) {
        return None;
    }
    let signature = payload.get(base64url_run(payload)..)?.strip_prefix('.')?;
    signature.get(base64url_run(signature)..)
}

/// Whether `byte` is one base64url writes.
const fn is_base64url(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}

/// How many of the bytes at the start of `text` base64url writes.
fn base64url_run(text: &str) -> usize {
    text.bytes().take_while(|&byte| is_base64url(byte)).count()
}

#[cfg(test)]
mod tests;
