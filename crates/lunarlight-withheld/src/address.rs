//! Where an address can carry a credential, read out of the URI syntax.

use super::escaped::{read, written_at};
use super::key::reads_as_key;
use super::logins::{self, Logins};

/// `text` parted by the first `://` in it.
fn split_address(text: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = text.split_at(logins::address(text)?);
    Some((scheme, rest.strip_prefix("://")?))
}

/// Where a URL carries a login in front of its host: what stands before `://`,
/// the login, and the rest of the value from its `@` on.
///
/// Read out of the authority, which is what stands between `://` and the first
/// `/`, `?` or `#`, so an `@` in a path or a query is not mistaken for a login.
/// The last `@` in it rather than the first, because that is the one every
/// client splits on.
///
/// One shape is read past the authority: a password with a `/`, `?` or `#`
/// written into it unencoded. The URI syntax ends the authority there, but
/// whoever wrote it meant a password, and a line that shows the rest of it
/// shows most of a credential. `Logins::ends` says how it is told from a path.
///
/// Public because a support bundle marks a login rather than withholding it,
/// and must find it where this does rather than by a rule of its own.
#[must_use]
pub fn login(value: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = split_address(value)?;
    let at = Logins::new(rest).ends(0)?;
    Some((scheme, rest.get(..at)?, rest.get(at..)?))
}

/// An address that has a path, in the pieces a path segment is withheld
/// between.
pub(super) struct Parts<'a> {
    /// What stands before `://`.
    pub(super) scheme: &'a str,
    /// The host, with any login and port.
    pub(super) authority: &'a str,
    /// The path, without the `/` it opens with, and the query and the fragment,
    /// each with the character that opens it.
    pub(super) path: &'a str,
}

/// The pieces of `value`, where it is an address with a path.
pub(super) fn parts(value: &str) -> Option<Parts<'_>> {
    let (scheme, rest) = split_address(value)?;
    let (authority, path) = rest.split_once('/')?;
    // A `/` in a query or a fragment opens no path.
    (!authority.contains(['?', '#'])).then_some(Parts {
        scheme,
        authority,
        path,
    })
}

/// Whether `behind`, a query or a fragment read by what it stands for, opens as
/// a path does, with a `/`, or a `!` and a `/`.
pub(super) fn is_a_route(behind: &str) -> bool {
    let standing = read(behind);
    standing
        .strip_prefix('!')
        .unwrap_or(&standing)
        .starts_with('/')
}

/// `path` parted where its query or its fragment opens.
pub(super) fn path_and_tail(path: &str) -> (&str, &str) {
    path.split_at(path.find(['?', '#']).unwrap_or(path.len()))
}

/// Whether `url` opens with a scheme and its `://`, as a whole URL does.
pub(super) fn has_scheme(url: &str) -> bool {
    split_address(url).is_some_and(|(scheme, _)| is_scheme(scheme))
}

/// Whether `text` is written as a scheme is.
fn is_scheme(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_alphabetic())
        && text.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}

/// Where the login ends in `rest`, what follows an address's `://`: as it is
/// written first, since a `/` that is percent-encoded is a part of a login, and
/// then as it is read, where its `@` is percent-encoded.
fn login_written(rest: &str) -> Option<usize> {
    let mut written = Logins::new(rest);
    written.ends(0).or_else(|| {
        let at = written_at(rest, Logins::new(&read(rest)).ends(0)?, 0);
        let segment = rest.get(..written.path(at)).unwrap_or(rest);
        (!in_given(segment, at)).then_some(at)
    })
}

/// Whether `at` is within the parameters of the last segment of `address`,
/// which are withheld as such: a percent-encoded `@` there closes no login.
pub(super) fn in_given(address: &str, at: usize) -> bool {
    let front = address.get(..at).unwrap_or(address);
    let starts = front.rfind('/').map_or(0, |slash| slash.saturating_add(1));
    let (name, _) = name_and_given(address.get(starts..).unwrap_or_default());
    at >= starts.saturating_add(name.len())
}

/// What follows the login of a URL written without its scheme, from its `@` on.
///
/// A text that opens with a `/` is a path, whose `@` is its own, and so is an
/// `@` past the first `/`, as in `packages/@scope/name`. A version after it
/// makes a package of what stands in front, `name@1.2.3`, unless that holds a
/// `:`.
pub(super) fn login_without_scheme(url: &str) -> Option<&str> {
    let at = login_written(url)
        .or_else(|| {
            // A scheme with a slash too few, `https:/<login>@host`.
            let (cut, rest) = url.split_at(cut_scheme(url)?);
            Some(cut.len().saturating_add(login_written(rest)?))
        })
        .filter(|&at| at > 0)?;
    let (login, rest) = url.split_at_checked(at)?;
    let login = read(login);
    let standing = read(rest);
    let host = standing.strip_prefix('@')?;
    let host = host.split(['/', '?', '#']).next().unwrap_or_default();
    (!login.starts_with('/') && (login.contains(':') || !is_version(host))).then_some(rest)
}

/// Where the scheme `url` opens with ends, with any slashes after its `:`, or
/// nothing where it opens with none.
fn cut_scheme(url: &str) -> Option<usize> {
    let (scheme, rest) = url.split_once(':')?;
    let slashes = rest
        .find(|character| !matches!(character, '/' | '\\'))
        .unwrap_or(rest.len());
    is_scheme(scheme).then(|| url.len().saturating_sub(rest.len()).saturating_add(slashes))
}

/// Whether `host` is a version, `1.2.3-rc.1` or `v2`, and no address of a
/// machine.
fn is_version(host: &str) -> bool {
    let number = |label: &str| !label.is_empty() && label.bytes().all(|byte| byte.is_ascii_digit());
    let labels: Vec<&str> = host.strip_prefix('v').unwrap_or(host).split('.').collect();
    let address = !host.starts_with('v') && labels.len() == 4 && labels.iter().copied().all(number);
    let opens = labels.first().copied().is_some_and(number);
    let rest = labels.iter().skip(1).all(|label| {
        !label.is_empty()
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-'))
    });
    opens && rest && !address
}

/// What opens the parameters of a segment beside a `;`: a `;`, a `?` and a `#`
/// that were percent-encoded, so that what follows stands in the path.
const ENCODED_OPENERS: [&str; 3] = ["%3B", "%3F", ENCODED_FRAGMENT];

/// A `#` that was percent-encoded.
const ENCODED_FRAGMENT: &str = "%23";

/// A path segment's name, and the parameters it is given with what opens them:
/// from the first `;`, or `;`, `?` or `#` that is percent-encoded, where a `=`
/// stands somewhere after it, or where a key stands after such a `#`. Without
/// them the name is the whole segment.
pub(super) fn name_and_given(segment: &str) -> (&str, &str) {
    let opens = segment.bytes().enumerate().find(|&(at, byte)| {
        matches!(byte, b';' | b'%') && !opener(segment.get(at..).unwrap_or_default()).is_empty()
    });
    opens
        .map(|(at, _)| segment.split_at(at))
        .filter(|(_, given)| {
            let opens = opener(given);
            let held = given.get(opens.len()..).unwrap_or_default();
            ["=", "%3D", "%3d"]
                .iter()
                .any(|equals| held.contains(equals))
                || opens == ENCODED_FRAGMENT && reads_as_key(&read(held), false)
        })
        .unwrap_or((segment, ""))
}

/// What opens the parameters `given` starts with, or nothing where it starts
/// with none.
pub(super) fn opener(given: &str) -> &str {
    if given.starts_with(';') {
        return ";";
    }
    given
        .get(..ENCODED_FRAGMENT.len())
        .filter(|start| {
            ENCODED_OPENERS
                .iter()
                .any(|opens| start.eq_ignore_ascii_case(opens))
        })
        .unwrap_or_default()
}
