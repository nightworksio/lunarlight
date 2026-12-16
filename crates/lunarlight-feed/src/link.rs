//! Links made whole against the base they are written within.
//!
//! A link in a feed may be relative. RFC 3986 reads it against its base:
//! the `xml:base` of the element it is in or of one around it, each read
//! against the one around it, and outermost the address the feed was
//! fetched from. A base can be declared after a link that it is the base
//! of, around a later entry or at the end of the feed, and the feed's own
//! word for where it is may come after its entries. So a link is kept as
//! it is written, with the base it is within, and made whole once the
//! whole feed is read.

use lunarlight_http::base::without_login;
use lunarlight_secret::SecretText;
use lunarlight_url::{Position, Url};

/// A link as it is written, and the `xml:base` it is within.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Written {
    href: String,
    base: Option<usize>,
}

impl Written {
    /// `href`, within the base `base` names, or `None` when nothing is
    /// written.
    pub(crate) fn new(href: &str, base: Option<usize>) -> Option<Self> {
        let href = href.trim();
        (!href.is_empty()).then(|| Self {
            href: href.to_owned(),
            base,
        })
    }

    /// The link as it is written, trimmed.
    pub(crate) fn into_href(self) -> String {
        self.href
    }
}

/// Every `xml:base` of a feed, in the order they are written, each with the
/// one it is within.
///
/// They are kept in one list, and one within another refers to it by its
/// place, so a base is held once however many links it is the base of.
#[derive(Debug, Default)]
pub(crate) struct Bases {
    written: Vec<(Option<usize>, String)>,
}

impl Bases {
    /// The base `href`, within the base `within`, and its place.
    pub(crate) fn push(&mut self, within: Option<usize>, href: &str) -> usize {
        // The list holds the one just pushed, so it is never empty here.
        self.written.push((within, href.trim().to_owned()));
        self.written.len().saturating_sub(1)
    }

    /// Each base made whole, outermost on `document`, the base of the whole
    /// feed. A base is written after the one it is within, so the one it is
    /// within is made whole before it.
    pub(crate) fn resolve(&self, document: Option<Url>) -> Resolved {
        let mut bases: Vec<Option<Url>> = Vec::with_capacity(self.written.len());
        for (within, href) in &self.written {
            let outer = match within {
                Some(place) => bases.get(*place).and_then(Option::as_ref),
                None => document.as_ref(),
            };
            let whole = joined(outer, href);
            bases.push(whole);
        }
        Resolved { document, bases }
    }
}

/// Every base of a feed, made whole.
#[derive(Debug)]
pub(crate) struct Resolved {
    document: Option<Url>,
    bases: Vec<Option<Url>>,
}

impl Resolved {
    /// `written` made whole against its base, if it is then a web address.
    ///
    /// Only `http` and `https` are given: a link of another scheme, such as
    /// `javascript:` or `data:`, is no page a reader of the feed should be
    /// sent to.
    pub(crate) fn link(&self, written: &Written) -> Option<String> {
        let base = match written.base {
            Some(place) => self.bases.get(place).and_then(Option::as_ref),
            None => self.document.as_ref(),
        };
        joined(base, &written.href)
            .filter(|url| matches!(url.scheme(), "http" | "https"))
            .map(|url| url.expose_href().to_owned())
    }
}

/// `href` read against `base`, or alone where there is no base.
fn joined(base: Option<&Url>, href: &str) -> Option<Url> {
    match base {
        Some(base) => base.join(href).ok(),
        None => Url::parse(href).ok(),
    }
}

/// The base of the whole feed: the address the caller fetched it from, or
/// else the feed's own word for where it is, when that is a whole URL.
///
/// Its login, as `http` finds one, its query and its fragment are left
/// out. A link written as a fragment alone, or written empty, would carry
/// them, and a private feed's address holds its credential in them more
/// often than not. A URL whose login cannot be left out, as the readers of
/// a URL would end its authority apart, is no base.
pub(crate) fn document(address: Option<&SecretText>, own: Option<&str>) -> Option<Url> {
    let read = |text: &str| without_login(text.trim()).and_then(|text| Url::parse(&text).ok());
    let address = address.and_then(|address| read(&address.expose()));
    let base = address.or_else(|| own.and_then(read))?;
    // A base with no host, such as `mailto:`, has nothing relative read
    // against it.
    if base.has_opaque_path() {
        return None;
    }
    // The text up to the path's end, read again, is the base without its
    // query and its fragment.
    Url::parse(base.expose_slice(..Position::AfterPath)?).ok()
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    fn whole(
        document: Option<&str>,
        bases: &[(Option<usize>, &str)],
        link: &Written,
    ) -> Option<String> {
        let mut written = Bases::default();
        for (within, href) in bases {
            written.push(*within, href);
        }
        written
            .resolve(document.map(|document| Url::parse(document).unwrap()))
            .link(link)
    }

    fn written(href: &str, base: Option<usize>) -> Written {
        Written::new(href, base).unwrap()
    }

    #[test]
    fn a_link_with_nothing_written_is_no_link() {
        assert_eq!(Written::new(" \n", None), None);
        assert_eq!(
            Written::new(" /a ", Some(2)),
            Some(Written {
                href: "/a".to_owned(),
                base: Some(2)
            })
        );
    }

    #[test]
    fn a_relative_link_is_read_against_its_bases_outermost_on_the_document() {
        let document = Some("https://example.org/blog/feed.xml");
        assert_eq!(
            whole(document, &[], &written("post/1", None)).as_deref(),
            Some("https://example.org/blog/post/1")
        );
        let bases = [
            (None, "/news/"),
            (Some(0), "2026/"),
            (None, "https://other.example/x/"),
        ];
        assert_eq!(
            whole(document, &bases, &written("a", Some(1))).as_deref(),
            Some("https://example.org/news/2026/a")
        );
        assert_eq!(
            whole(document, &bases, &written("../b", Some(0))).as_deref(),
            Some("https://example.org/b")
        );
        assert_eq!(
            whole(document, &bases, &written("c", Some(2))).as_deref(),
            Some("https://other.example/x/c")
        );
        assert_eq!(
            whole(None, &bases, &written("c", Some(2))).as_deref(),
            Some("https://other.example/x/c")
        );
    }

    #[test]
    fn a_link_with_no_base_to_read_it_against_is_no_link() {
        assert_eq!(whole(None, &[], &written("post/1", None)), None);
        assert_eq!(
            whole(None, &[(None, "/news/")], &written("a", Some(0))),
            None
        );
        assert_eq!(whole(None, &[], &written("a", Some(7))), None);
        assert_eq!(
            whole(None, &[], &written("HTTPS://Example.ORG", None)).as_deref(),
            Some("https://example.org/")
        );
    }

    #[test]
    fn only_a_web_address_is_a_link() {
        let document = Some("https://example.org/feed");
        for href in [
            "javascript:alert(1)",
            "data:text/html,x",
            "mailto:a@example.org",
            "ftp://example.org/",
        ] {
            assert_eq!(whole(document, &[], &written(href, None)), None, "{href}");
        }
        assert_eq!(
            whole(document, &[], &written("http://example.org/a", None)).as_deref(),
            Some("http://example.org/a")
        );
    }

    #[test]
    fn the_document_s_base_is_the_address_and_else_the_feed_s_own_word() {
        let address = SecretText::plain("https://example.org/feed.xml");
        assert_eq!(
            document(Some(&address), Some("https://own.example/"))
                .map(|url| url.expose_href().to_owned()),
            Some("https://example.org/feed.xml".to_owned())
        );
        assert_eq!(
            document(None, Some(" https://own.example/feed "))
                .map(|url| url.expose_href().to_owned()),
            Some("https://own.example/feed".to_owned())
        );
        let unread = SecretText::plain("not a url");
        assert_eq!(
            document(Some(&unread), Some("https://own.example/"))
                .map(|url| url.expose_href().to_owned()),
            Some("https://own.example/".to_owned())
        );
        assert_eq!(document(Some(&unread), Some("/relative")), None);
        assert_eq!(document(None, None), None);
        assert_eq!(document(None, Some("mailto:a@example.org")), None);
        let misread = SecretText::plain("https:reader@example.org/feed");
        assert_eq!(document(Some(&misread), None), None);
    }

    #[test]
    fn no_credential_of_the_address_is_carried_into_a_link() {
        let address = SecretText::plain("https://reader:")
            .and_secret(Secret::new("pass"))
            .and("@example.org/feed?token=")
            .and_secret(Secret::new("hush"))
            .and("#top");
        let base = document(Some(&address), None);
        assert_eq!(
            base.as_ref().map(Url::expose_href),
            Some("https://example.org/feed")
        );
        let resolved = Bases::default().resolve(base);
        for href in ["#comments", "?page=2", "/a"] {
            let link = resolved.link(&written(href, None)).unwrap();
            assert!(
                !link.contains("hush") && !link.contains("pass") && !link.contains("reader"),
                "{link}"
            );
        }
        assert_eq!(
            resolved.link(&written("#comments", None)).as_deref(),
            Some("https://example.org/feed#comments")
        );
    }
}
