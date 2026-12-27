//! Where an address can carry a credential, read out of the URI syntax.

use lunarlight_unicode::is_white_space;

use super::escaped::{read, written_at};
use super::key::reads_as_key;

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
    /// The path, without the `/` it opens with, and the query and the fragment, each
    /// with the character that opens it.
    pub(super) path: &'a str,
}

/// The pieces of `value`, where it is an address with a path.
pub(super) fn parts(value: &str) -> Option<Parts<'_>> {
    let (scheme, rest) = value.split_once("://")?;
    let (authority, path) = rest.split_once('/')?;
    // A `/` in a query or a fragment opens no path.
    (!authority.contains(['?', '#'])).then_some(Parts {
        scheme,
        authority,
        path,
    })
}

/// `path` parted where its query or its fragment opens.
pub(super) fn path_and_tail(path: &str) -> (&str, &str) {
    path.split_at(path.find(['?', '#']).unwrap_or(path.len()))
}

/// Whether `url` opens with a scheme and its `://`, as a whole URL does.
pub(super) fn has_scheme(url: &str) -> bool {
    url.split_once("://")
        .is_some_and(|(scheme, _)| is_scheme(scheme))
}

/// Whether `text` is written as a scheme is.
fn is_scheme(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_alphabetic())
        && text.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}

/// Where the login ends in `rest`, which stands for `standing` and follows an address's
/// `://`: as it is written first, since a `/` that is percent-encoded is a part of a
/// login, and then as it is read, where its `@` is percent-encoded.
pub(super) fn login_written(rest: &str, standing: &str) -> Option<usize> {
    login_ends(rest).or_else(|| {
        let at = written_at(rest, login_ends(standing)?);
        (!in_given(rest, at)).then_some(at)
    })
}

/// Whether `at` is within the parameters of a segment of `address`, which are withheld as
/// such: a percent-encoded `@` there closes no login.
fn in_given(address: &str, at: usize) -> bool {
    let (front, back) = address.split_at_checked(at).unwrap_or((address, ""));
    let starts = front.rfind('/').map_or(0, |slash| slash.saturating_add(1));
    let ends = back.find(['/', '?', '#']).unwrap_or(back.len());
    let segment = address
        .get(starts..at.saturating_add(ends))
        .unwrap_or_default();
    let (name, _) = name_and_given(segment);
    at >= starts.saturating_add(name.len())
}

/// What follows the login of a URL written without its scheme, from its `@` on.
///
/// A text that opens with a `/` is a path, whose `@` is its own, and so is an `@` past the
/// first `/`, as in `packages/@scope/name`. A version after it makes a package of what
/// stands in front, `name@1.2.3`, unless that holds a `:`.
pub(super) fn login_without_scheme(url: &str) -> Option<&str> {
    let at = login_written(url, &read(url))
        .or_else(|| {
            // A scheme with a slash too few, `https:/<login>@host`.
            let (cut, rest) = url.split_at(cut_scheme(url)?);
            Some(cut.len().saturating_add(login_written(rest, &read(rest))?))
        })
        .filter(|&at| at > 0)?;
    let (login, rest) = url.split_at_checked(at)?;
    let login = read(login);
    let standing = read(rest);
    let host = standing.strip_prefix('@')?;
    let host = host.split(['/', '?', '#']).next().unwrap_or_default();
    (!login.starts_with('/') && (login.contains(':') || !is_version(host))).then_some(rest)
}

/// Where the scheme `url` opens with ends, with any slashes after its `:`, or nothing
/// where it opens with none.
fn cut_scheme(url: &str) -> Option<usize> {
    let (scheme, rest) = url.split_once(':')?;
    let slashes = rest
        .find(|character| !matches!(character, '/' | '\\'))
        .unwrap_or(rest.len());
    is_scheme(scheme).then(|| url.len().saturating_sub(rest.len()).saturating_add(slashes))
}

/// Whether `host` is a version, `1.2.3-rc.1` or `v2`, and no address of a machine.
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

/// What opens the parameters of a segment beside a `;`: a `;`, a `?` and a `#` that were
/// percent-encoded, so that what follows stands in the path.
const ENCODED_OPENERS: [&str; 3] = ["%3B", "%3F", ENCODED_FRAGMENT];

/// A `#` that was percent-encoded.
const ENCODED_FRAGMENT: &str = "%23";

/// A path segment's name, and the parameters it is given with what opens them: from the
/// first `;`, or `;`, `?` or `#` that is percent-encoded, where a `=` stands somewhere
/// after it, or where a key stands after such a `#`. Without them the name is the whole
/// segment.
pub(super) fn name_and_given(segment: &str) -> (&str, &str) {
    segment
        .char_indices()
        .map(|(at, _)| segment.split_at(at))
        .find(|(_, given)| !opener(given).is_empty())
        .filter(|(_, given)| {
            let opens = opener(given);
            let held = given.get(opens.len()..).unwrap_or_default();
            ["=", "%3D", "%3d"]
                .iter()
                .any(|equals| held.contains(equals))
                || opens == ENCODED_FRAGMENT && reads_as_key(&read(held))
        })
        .unwrap_or((segment, ""))
}

/// What opens the parameters `given` starts with, or nothing where it starts with none.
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
