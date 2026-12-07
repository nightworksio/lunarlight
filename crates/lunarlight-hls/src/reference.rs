//! A reference resolved against a base, as RFC 3986 §5.2 resolves one.
//!
//! RFC 8216 §4.1 resolves every relative address of a playlist against the
//! playlist's own with this algorithm, so a reader that resolves another
//! way, as a browser's URL parser does, can send a player somewhere the
//! playlist did not say. It is written here in full, so every language
//! that reads these playlists gives the same address byte for byte.
//!
//! A reference is split by the regular expression of RFC 3986 Appendix B,
//! which splits any string, and is not otherwise checked: nothing is
//! percent-encoded, decoded, lowered or made canonical, so what a playlist
//! wrote is what is resolved.

/// A reference split into the five parts of RFC 3986 Appendix B. A part
/// that is `None` is absent, which differs from present and empty: `a?` has
/// an empty query, `a` none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Parts<'a> {
    pub(crate) scheme: Option<&'a str>,
    pub(crate) authority: Option<&'a str>,
    pub(crate) path: &'a str,
    pub(crate) query: Option<&'a str>,
    pub(crate) fragment: Option<&'a str>,
}

/// `text` split as `^(([^:/?#]+):)?(//([^/?#]*))?([^?#]*)(\?([^#]*))?(#(.*))?`
/// splits it.
pub(crate) fn split(text: &str) -> Parts<'_> {
    let (scheme, rest) = match text.find([':', '/', '?', '#']) {
        Some(at) if at > 0 && text.as_bytes().get(at) == Some(&b':') => (
            text.get(..at),
            text.get(at.saturating_add(1)..).unwrap_or_default(),
        ),
        _ => (None, text),
    };
    let (authority, rest) = match rest.strip_prefix("//") {
        Some(after) => {
            let end = after.find(['/', '?', '#']).unwrap_or(after.len());
            let (authority, rest) = after.split_at(end);
            (Some(authority), rest)
        }
        None => (None, rest),
    };
    let (rest, fragment) = match rest.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (rest, None),
    };
    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (rest, None),
    };
    Parts {
        scheme,
        authority,
        path,
        query,
        fragment,
    }
}

/// `reference` resolved against `base`, as RFC 3986 §5.2 resolves it, or
/// `None` where `base` has no scheme and so is no base.
///
/// The base's fragment is not used (§5.1). Its user and password, where its
/// authority has them, are carried into every reference without an
/// authority of its own, and its query into an empty reference or one of a
/// fragment alone, as the algorithm says: a caller that must not pass them
/// on takes them off the base first.
///
/// ```
/// use lunarlight_hls::resolve;
///
/// let base = "http://a/b/c/d;p?q";
/// assert_eq!(resolve(base, "../g").as_deref(), Some("http://a/b/g"));
/// assert_eq!(resolve(base, "?y").as_deref(), Some("http://a/b/c/d;p?y"));
/// assert_eq!(resolve(base, "g:h").as_deref(), Some("g:h"));
/// assert_eq!(resolve("/relative", "g"), None);
/// ```
#[must_use]
pub fn resolve(base: &str, reference: &str) -> Option<String> {
    let base = split(base);
    let scheme = base.scheme?;
    let reference = split(reference);
    let (scheme, authority, path, query) = if let Some(own) = reference.scheme {
        (
            own,
            reference.authority,
            without_dots(reference.path),
            reference.query,
        )
    } else if reference.authority.is_some() {
        (
            scheme,
            reference.authority,
            without_dots(reference.path),
            reference.query,
        )
    } else if reference.path.is_empty() {
        (
            scheme,
            base.authority,
            base.path.to_owned(),
            reference.query.or(base.query),
        )
    } else if reference.path.starts_with('/') {
        (
            scheme,
            base.authority,
            without_dots(reference.path),
            reference.query,
        )
    } else {
        (
            scheme,
            base.authority,
            without_dots(&merged(&base, reference.path)),
            reference.query,
        )
    };
    let mut whole = String::with_capacity(
        scheme
            .len()
            .saturating_add(authority.map_or(0, str::len))
            .saturating_add(path.len())
            .saturating_add(query.map_or(0, str::len))
            .saturating_add(reference.fragment.map_or(0, str::len))
            .saturating_add(5),
    );
    whole.push_str(scheme);
    whole.push(':');
    if let Some(authority) = authority {
        whole.push_str("//");
        whole.push_str(authority);
    }
    whole.push_str(&path);
    if let Some(query) = query {
        whole.push('?');
        whole.push_str(query);
    }
    if let Some(fragment) = reference.fragment {
        whole.push('#');
        whole.push_str(fragment);
    }
    Some(whole)
}

/// A relative path put in place of the last segment of the base's path
/// (§5.2.3). Below an authority with no path, it is below the root.
fn merged(base: &Parts<'_>, path: &str) -> String {
    if base.authority.is_some() && base.path.is_empty() {
        return format!("/{path}");
    }
    let kept = base
        .path
        .rfind('/')
        .map_or("", |at| base.path.get(..=at).unwrap_or_default());
    format!("{kept}{path}")
}

/// `path` with its `.` and `..` segments taken out, as §5.2.4 takes them
/// out, step by step. A `..` above the root stays at the root.
fn without_dots(path: &str) -> String {
    let mut input = path;
    let mut output = String::with_capacity(path.len());
    while !input.is_empty() {
        if let Some(rest) = input
            .strip_prefix("../")
            .or_else(|| input.strip_prefix("./"))
        {
            // A: a leading `../` or `./` is dropped.
            input = rest;
        } else if input.starts_with("/./") {
            // B: `/./` is `/`.
            input = input.get(2..).unwrap_or_default();
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") {
            // C: `/../` is `/`, and the segment before it goes.
            input = input.get(3..).unwrap_or_default();
            drop_last(&mut output);
        } else if input == "/.." {
            input = "/";
            drop_last(&mut output);
        } else if input == "." || input == ".." {
            // D: a path of a dot or two alone is nothing.
            input = "";
        } else {
            // E: the first segment, with the `/` before it, is kept.
            let from = usize::from(input.starts_with('/'));
            let end = input
                .get(from..)
                .and_then(|rest| rest.find('/'))
                .map_or(input.len(), |at| at.saturating_add(from));
            let (segment, rest) = input.split_at(end);
            output.push_str(segment);
            input = rest;
        }
    }
    output
}

/// The last segment of `output` taken off, with the `/` before it.
fn drop_last(output: &mut String) {
    let end = output.rfind('/').unwrap_or(0);
    output.truncate(end);
}

#[cfg(test)]
mod tests;
