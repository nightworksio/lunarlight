//! The one rule a JWT is told by, as a pattern every engine reads alike and as
//! the scanner the withholder reads it with.
//!
//! A service that refuses a bearer token says so with the token in its
//! sentence, and a JWT turns up there bare, with no name in front of it to say
//! what it is. Its shape says it alone, and [`JWT`] is that shape.
//! `lunarlight-redact` takes it as its `jwt` shape, and the twins in other
//! languages hold theirs to it through `tables.json`, so a token is the same
//! token to every reader.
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
///   write, or an escape, `\n`, `\r`, `\t`, JSON's `\u0022` or a
///   percent-encoded byte such as `%0A`: a token logged inside a JSON string
///   or a URL follows one, and the escape's last characters are base64url's
///   own. A token glued to a word is the word's tail, and is not taken.
/// - **A name may be glued to it** by `_` or `-`, as a cookie's value or a
///   file's name glues `session-` or `tok_` to a token: up to three words,
///   each closed by one of the two, from where the run of base64url begins.
///   The two dots a token needs keep a run of `eyJ` out. The words are
///   counted, so a search tries at most four starts in a run, and the first
///   that fails reads to where the run ends, as every later one would.
/// - **It ends** at its last part. A full stop after it is the sentence's.
///
/// Each place a search may start tries at most four starts of a token, and
/// each reads at most five parts, so it reads in time linear in the text in
/// every engine, also where PCRE and JavaScript go back to try another way.
pub const JWT: &str = concat!(
    r"(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])",
    r"(?:[A-Za-z0-9]*[_-]){0,3}?",
    r"(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+",
    r"|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))"
);

/// What a token starts with, a JSON object's `{"`.
const OPENING: &str = "eyJ";

/// The fewest characters of a header, `{"alg":""}` in base64url.
const SHORTEST_HEADER: usize = 14;

/// The most words, each closed by `_` or `-`, a token may be glued behind: the
/// `{0,3}` of [`JWT`].
const MOST_GLUED: usize = 3;

/// The fewest bytes of a token: a header, and a signed one's payload and
/// signature at their shortest.
const SHORTEST_TOKEN: usize = SHORTEST_HEADER.saturating_add(".eyJ.".len());

/// Where the first JWT in `text` at or after `from` is, as [`JWT`]'s first
/// group finds it.
pub(crate) fn jwt_in(text: &str, from: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    if text.get(from..)?.len() < SHORTEST_TOKEN {
        return None;
    }
    let mut at = from;
    loop {
        let start = at.checked_add(text.get(at..)?.find(OPENING)?)?;
        let rest = text.get(start..)?;
        // A start that runs on from a word is passed over before its run is
        // read. Where a start that may begin one is no token, no later start
        // in its run is either: each reads to where the run ends and finds
        // the same after it, with a shorter header. So the run is read once,
        // and not again from each `eyJ` in it.
        at = if begins(bytes, start) {
            if let Some(length) = token(rest) {
                return Some(start..start.checked_add(length)?);
            }
            start.checked_add(base64url_run(rest))?
        } else {
            start.checked_add(OPENING.len())?
        };
    }
}

/// Whether a token may begin at `at`: at the start, after a byte base64url
/// does not write, after an escape whose last characters are its own, or
/// behind a name glued to it.
fn begins(bytes: &[u8], at: usize) -> bool {
    let back = |by: usize| {
        at.checked_sub(by)
            .and_then(|before| bytes.get(before))
            .copied()
    };
    let hex = |by: usize| back(by).is_some_and(|byte| byte.is_ascii_hexdigit());
    match back(1) {
        None => true,
        Some(byte) if !is_base64url(byte) => true,
        Some(b'_' | b'-') => glued(bytes, at),
        Some(byte) => {
            let escaped = matches!(byte, b'n' | b'r' | b't') && back(2) == Some(b'\\');
            let encoded = hex(1) && hex(2) && back(3) == Some(b'%');
            let unicode = (1..=4).all(hex) && back(5) == Some(b'u') && back(6) == Some(b'\\');
            escaped || encoded || unicode
        }
    }
}

/// Whether what is glued in front of a token at `at`, back to where its run
/// of base64url begins, is no more than [`MOST_GLUED`] words, each closed by
/// `_` or `-`. It looks no further back than the word past them.
fn glued(bytes: &[u8], at: usize) -> bool {
    bytes
        .iter()
        .take(at)
        .rev()
        .take_while(|&&byte| is_base64url(byte))
        .filter(|&&byte| matches!(byte, b'_' | b'-'))
        .nth(MOST_GLUED)
        .is_none()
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
