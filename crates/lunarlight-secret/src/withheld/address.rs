//! Where an address can carry a credential, read out of the URI syntax.

use lunarlight_unicode::is_white_space;

/// The shortest run that reads as a key where it stands as a path segment of its own.
///
/// Longer than any word or version a path is built from, and shorter than the keys
/// and passkeys services put there: thirty-two hexadecimal digits is the usual shape.
pub(crate) const KEY_LENGTH: usize = 20;

/// Where a URL carries a login in front of its host: what stands before `://`, the
/// login, and the rest of the value from its `@` on.
///
/// Read out of the authority, which is what stands between `://` and the first `/`,
/// `?` or `#`, so an `@` in a path or a query is not mistaken for a login. The last
/// `@` in it rather than the first, because that is the one every client splits on.
///
/// One shape is read past the authority: a password with a `/`, `?` or `#` written
/// into it unencoded. The URI syntax ends the authority there, but whoever wrote it
/// meant a password, and a line that shows the rest of it shows most of a
/// credential. `login_ends` says how it is told from a path.
///
/// Public because a support bundle marks a login rather than withholding it, and must
/// find it where this does rather than by a rule of its own.
#[must_use]
pub fn login(value: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = value.split_once("://")?;
    let at = login_ends(rest)?;
    Some((scheme, rest.get(..at)?, rest.get(at..)?))
}

/// Where the login ends in what follows an address's `://`: at the `@` that closes it,
/// or nothing where the address carries none.
///
/// Where the authority holds no `@`, the login may still run past it: an authority of
/// `<name>:<password>` followed, in the same word, by an `@` and a host is a password
/// cut short by a character it should have encoded. What tells it from a path that
/// holds an `@` is the colon. An authority without one is a host, and
/// `https://social.example/@ana` names an account by its route. An authority whose
/// colon is followed only by digits is a host and its port, and
/// `http://localhost:3000/@vite/client` is a development server's path, which a log
/// line quotes far more often than anyone writes a password of digits and a slash.
/// An authority that opens on `[` is an IPv6 address, whose colons are its own.
pub(super) fn login_ends(rest: &str) -> Option<usize> {
    let ends = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..ends)?;
    if let Some(at) = authority.rfind('@') {
        return Some(at);
    }
    let (_, password) = authority.split_once(':')?;
    if authority.starts_with('[') || password.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    // The `@` has to stand in the same word and in front of any other address.
    let after = rest.get(ends..)?;
    // An offset into `rest` is within it, so the sums cannot pass its length.
    let at = ends.saturating_add(after.find('@')?);
    let between = rest.get(ends..at)?;
    if between.contains(is_white_space) || between.contains("://") {
        return None;
    }
    // From there the host is read as an authority is, within the word: the last `@`
    // in front of it is the one that closes the login.
    let host = rest.get(at.saturating_add(1)..)?;
    let host_ends = host
        .find(|character: char| matches!(character, '/' | '?' | '#') || is_white_space(character))
        .unwrap_or(host.len());
    let host = host.get(..host_ends)?;
    Some(
        host.rfind('@')
            .map_or(at, |more| at.saturating_add(1).saturating_add(more)),
    )
}

/// An address that has a path, in the pieces a path segment is withheld between.
pub(super) struct Parts<'a> {
    /// What stands before `://`.
    pub(super) scheme: &'a str,
    /// The host, with any login and port.
    pub(super) authority: &'a str,
    /// The path, without the `/` it opens with.
    pub(super) path: &'a str,
    /// The query and the fragment, each with the character that opens it.
    pub(super) tail: &'a str,
}

/// The pieces of `value`, where it is an address with a path.
pub(super) fn parts(value: &str) -> Option<Parts<'_>> {
    let (scheme, rest) = value.split_once("://")?;
    let ends = rest.find(['?', '#']).unwrap_or(rest.len());
    let (address, tail) = rest.split_at(ends);
    let (authority, path) = address.split_once('/')?;
    Some(Parts {
        scheme,
        authority,
        path,
        tail,
    })
}

/// Whether a path segment reads as a key rather than as a name: long, built only of
/// letters and digits, and carrying both.
pub(super) fn reads_as_key(segment: &str) -> bool {
    segment.len() >= KEY_LENGTH
        && segment
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
        && segment.chars().any(|character| character.is_ascii_digit())
        && segment
            .chars()
            .any(|character| character.is_ascii_alphabetic())
}
