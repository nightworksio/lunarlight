//! Where an address can carry a credential, read out of the URI syntax.

/// The shortest run that reads as a key where it stands as a path segment of its own.
///
/// Longer than any word or version a path is built from, and shorter than the keys
/// and passkeys services put there: thirty-two hexadecimal digits is the usual shape.
const KEY_LENGTH: usize = 20;

/// Where a URL carries a login in front of its host: what stands before `://`, the
/// login, and the rest of the value from its `@` on.
///
/// Read out of the authority alone, which is what stands between `://` and the first
/// `/`, `?` or `#`, so an `@` in a path or a query is not mistaken for a login. The
/// last `@` in it rather than the first, because that is the one every client splits
/// on.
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
pub(super) fn login_ends(rest: &str) -> Option<usize> {
    let ends = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest.get(..ends)?.rfind('@')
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
