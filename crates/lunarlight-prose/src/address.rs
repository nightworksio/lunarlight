//! A URL and an email address.

use lunarlight_url::Url;

use crate::written::spaced;

/// The schemes whose URLs have no `//` after the colon. Any other text of a
/// word, a colon and more is a label and what it labels, `Note: read this`,
/// which a URL parser reads as a URL of the scheme `note`.
pub(crate) const OPAQUE_SCHEMES: [&str; 9] = [
    "about",
    "blob",
    "data",
    "javascript",
    "magnet",
    "mailto",
    "sms",
    "tel",
    "urn",
];

/// Whether `text` is an absolute URL, or one that starts at its host,
/// `//host/path`.
///
/// The URL Standard reads nearly any text with a colon in it as a URL, and
/// takes white space out of one, so the text is first held to the shape a
/// person means by a URL: no white space, and a scheme followed by `//` or
/// one of [`OPAQUE_SCHEMES`]. `lunarlight-url` then reads it, so a host no
/// browser takes is no URL here either.
///
/// The text starts with the letter a scheme starts with. The URL reader
/// holds the rest of a scheme to what RFC 3986 writes one with, and it
/// passes over a control character before one, which no person means.
pub(crate) fn is_url(text: &str) -> bool {
    if spaced(text) {
        return false;
    }
    if let Some(host) = text.strip_prefix("//") {
        // A host starts with a letter, a digit or the bracket of an IPv6
        // address, which tells `//host` from a comment's `// note`.
        let hosted = host
            .bytes()
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric() || first == b'[');
        return hosted && Url::parse(&format!("https:{text}")).is_ok();
    }
    let Some((scheme, rest)) = text.split_once(':') else {
        return false;
    };
    let opaque = OPAQUE_SCHEMES
        .iter()
        .any(|known| scheme.eq_ignore_ascii_case(known));
    let lettered = scheme
        .bytes()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    lettered && (rest.starts_with("//") || (opaque && !rest.is_empty())) && Url::parse(text).is_ok()
}

/// The most bytes of the part before the `@`, as RFC 5321 bounds it.
const LOCAL: usize = 64;

/// The most bytes of a domain, and of one label of it, as DNS bounds them.
const DOMAIN: usize = 253;
const LABEL: usize = 63;

/// The marks RFC 5322 takes in an atom beside letters and digits.
const ATEXT: &[u8] = b"!#$%&'*+/=?^_`{|}~-";

/// Whether `text` is an email address as most are written: RFC 5322's
/// `addr-spec` with a dot-atom before the `@` and a domain name after it.
///
/// The quoted form and the address literal, `"a b"@[192.0.2.1]`, are left
/// out: nobody types them, and a reader of them takes prose with an `@` in
/// it. The domain has two labels or more and its last holds a letter, so
/// `me@home` and `3@5.0` are not addresses.
pub(crate) fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    is_local(local) && is_domain(domain)
}

/// Whether `local` is a dot-atom: atoms of letters, digits and marks, with
/// one dot between each two.
fn is_local(local: &str) -> bool {
    local.len() <= LOCAL
        && local.split('.').all(|atom| {
            !atom.is_empty()
                && atom
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || ATEXT.contains(&byte))
        })
}

/// Whether `domain` is a name of two labels or more whose last holds a
/// letter.
fn is_domain(domain: &str) -> bool {
    let named = domain
        .rsplit('.')
        .next()
        .is_some_and(|last| last.bytes().any(|byte| byte.is_ascii_alphabetic()));
    domain.len() <= DOMAIN && domain.contains('.') && named && domain.split('.').all(is_label)
}

/// Whether `label` is letters, digits and hyphens, with no hyphen at
/// either end.
fn is_label(label: &str) -> bool {
    (1..=LABEL).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
