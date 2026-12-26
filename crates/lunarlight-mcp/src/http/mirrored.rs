//! What the headers of a post say of the request in its body.

use std::fmt;

use lunarlight_encoding::decode_base64;
use lunarlight_http::Headers;
use lunarlight_secret::SecretText;

use super::{METHOD_HEADER, NAME_HEADER, VERSION_HEADER};

/// What a name begins with where it is written as base64, and ends with.
const ENCODED: (&str, &str) = ("=?base64?", "?=");

/// What the headers of a post say of the request in its body: the revision
/// it speaks, its method, and the name of what it is of.
///
/// Whatever stands before a server routes by the headers and the server
/// answers the body, so from `2026-07-28` on the two have to say the same,
/// and an [`Exchange`](crate::Exchange) refuses a request where they do
/// not. A method or a name sent twice says neither: what routes by the last
/// of the two and a server that read the first would hold the request to
/// two things.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Mirrored {
    version: Option<String>,
    method: Option<String>,
    name: Option<String>,
}

impl Mirrored {
    /// What `headers` say.
    #[must_use]
    pub fn of(headers: &Headers) -> Self {
        let said = |name| headers.get(name).map(SecretText::expose);
        let once = |name| said(name).filter(|_| headers.all(name).nth(1).is_none());
        Self {
            version: said(VERSION_HEADER).map(|version| version.to_string()),
            method: once(METHOD_HEADER).map(|method| method.to_string()),
            name: once(NAME_HEADER).and_then(|name| read(&name)),
        }
    }

    /// The revision the request says it speaks, as it is written.
    pub(crate) fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The request's method.
    pub(crate) fn method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// The name or the URI of what the request is of, as it reads.
    pub(crate) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// Which it holds, never what they say: a URI may hold a credential.
impl fmt::Debug for Mirrored {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mirrored")
            .field("version", &self.version.is_some())
            .field("method", &self.method.is_some())
            .field("name", &self.name.is_some())
            .finish()
    }
}

/// The name `written` says: itself, or the UTF-8 it holds in base64 where it
/// is marked as holding it. Nothing where it is marked and holds none.
fn read(written: &str) -> Option<String> {
    let (begins, ends) = ENCODED;
    let marked = written
        .strip_prefix(begins)
        .and_then(|rest| rest.strip_suffix(ends));
    match marked {
        Some(encoded) => String::from_utf8(decode_base64(encoded)?).ok(),
        None => Some(written.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_read_from_base64_where_it_is_marked_as_such() {
        // The examples the protocol gives of a value's encoding.
        for (written, name) in [
            ("us-west1", Some("us-west1")),
            ("=?base64?SGVsbG8sIOS4lueVjA==?=", Some("Hello, 世界")),
            ("=?base64?IHBhZGRlZCA=?=", Some(" padded ")),
            ("=?base64?bGluZTEKbGluZTI=?=", Some("line1\nline2")),
            (
                "=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?=",
                Some("=?base64?literal?="),
            ),
            ("=?base64?a", Some("=?base64?a")),
            ("a?=", Some("a?=")),
            ("=?BASE64?YQ==?=", Some("=?BASE64?YQ==?=")),
            // No base64, and base64 of no UTF-8.
            ("=?base64?YQ?=", None),
            ("=?base64?/w==?=", None),
        ] {
            assert_eq!(read(written).as_deref(), name, "{written}");
        }
    }

    #[test]
    fn a_method_or_a_name_sent_twice_says_neither() {
        let headers = [
            (METHOD_HEADER, "tools/call"),
            (NAME_HEADER, "danger"),
            (NAME_HEADER, "allowed"),
            (METHOD_HEADER, "tools/list"),
        ];
        let of =
            |headers: &[(&str, &str)]| Mirrored::of(&Headers::received(headers.iter().copied()));
        assert_eq!(of(&headers), Mirrored::default());
        let one = of(headers.get(..2).unwrap());
        assert_eq!(
            (one.method(), one.name()),
            (Some("tools/call"), Some("danger"))
        );
    }

    #[test]
    fn it_prints_which_headers_there_are_and_none_of_them() {
        let headers = [(NAME_HEADER, "file:///hunter2"), (METHOD_HEADER, "ping")];
        let mirrored = Mirrored::of(&Headers::received(headers));
        assert_eq!(
            (mirrored.version(), mirrored.method(), mirrored.name()),
            (None, Some("ping"), Some("file:///hunter2"))
        );
        assert_eq!(
            format!("{mirrored:?}"),
            "Mirrored { version: false, method: true, name: true }"
        );
    }
}
