//! Which vocabulary an element of a feed is from, by its namespace.
//!
//! RSS 2.0 has no namespace, and RSS 1.0 and Atom each have their own. A
//! feed in any of them borrows elements from others, Dublin Core's date
//! and the content module's full text most often, and each comes with a
//! prefix the feed chooses. So an element is known by the namespace its
//! prefix stands for, and not by its prefix: `media:title` is no title. A
//! feed that uses one of the customary prefixes without declaring it, as
//! careless feeds do with `content:` and `dc:`, has it read as the custom
//! has it.

use std::collections::HashMap;

use lunarlight_xml::Element;

use crate::link::Bases;

/// A vocabulary a feed is written in, or borrows from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Space {
    /// No namespace: RSS 2.0's, and an attribute's without a prefix.
    None,
    /// Atom 1.0, and the Atom 0.3 before it, whose elements are named alike.
    Atom,
    /// RSS 1.0, RSS 0.90 and the namespace some RSS 2.0 feeds declare.
    Rss,
    /// RDF, whose `about` names an RSS 1.0 item.
    Rdf,
    /// Dublin Core's elements, whose `date` is an RSS item's date.
    Dc,
    /// RSS's content module, whose `encoded` is an item's full text.
    Content,
    /// Any other.
    Other,
}

impl Space {
    /// The vocabulary of the namespace `uri`.
    fn named(uri: &str) -> Self {
        match uri.trim() {
            "" => Self::None,
            "http://www.w3.org/2005/Atom" | "http://purl.org/atom/ns#" => Self::Atom,
            "http://purl.org/rss/1.0/"
            | "http://my.netscape.com/rdf/simple/0.9/"
            | "http://backend.userland.com/rss2"
            | "http://backend.userland.com/RSS2" => Self::Rss,
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#" => Self::Rdf,
            "http://purl.org/dc/elements/1.1/" => Self::Dc,
            "http://purl.org/rss/1.0/modules/content/" => Self::Content,
            _ => Self::Other,
        }
    }

    /// The vocabulary `prefix` stands for by custom, where a feed uses it
    /// without declaring it.
    fn customary(prefix: &str) -> Self {
        match prefix {
            "atom" => Self::Atom,
            "rdf" => Self::Rdf,
            "dc" => Self::Dc,
            "content" => Self::Content,
            _ => Self::Other,
        }
    }
}

/// What one open element declares: the namespaces of its prefixes, the
/// default one under the empty prefix, and the `xml:base` within it.
#[derive(Debug)]
struct Scope {
    declared: HashMap<String, Space>,
    base: Option<usize>,
}

/// The scopes of the elements that are open, outermost first.
///
/// Only the parts of a feed are open here: its root, its channel, an entry
/// and the field being read. So a lookup looks through four scopes at most,
/// and each in one step, however many prefixes the feed declares.
#[derive(Debug, Default)]
pub(crate) struct Scopes {
    open: Vec<Scope>,
}

impl Scopes {
    /// Opens the scope of `element`, with the namespaces it declares and
    /// the `xml:base` it writes, added to `bases`.
    pub(crate) fn enter(&mut self, element: &Element<'_>, bases: &mut Bases) {
        let mut declared = HashMap::new();
        for attribute in element.attributes() {
            if attribute.name() == "xmlns" {
                declared.insert(String::new(), Space::named(attribute.value()));
            } else if attribute.prefix() == Some("xmlns") {
                declared.insert(
                    attribute.local().to_owned(),
                    Space::named(attribute.value()),
                );
            }
        }
        let within = self.base();
        let base = match element.value("xml:base") {
            Some(href) => Some(bases.push(within, href)),
            None => within,
        };
        self.open.push(Scope { declared, base });
    }

    /// Closes the innermost scope.
    pub(crate) fn leave(&mut self) {
        self.open.pop();
    }

    /// The `xml:base` the innermost element is within.
    pub(crate) fn base(&self) -> Option<usize> {
        self.open.last().and_then(|scope| scope.base)
    }

    /// The namespace `key` is declared as, by the innermost scope that
    /// declares it.
    fn declared(&self, key: &str) -> Option<Space> {
        self.open
            .iter()
            .rev()
            .find_map(|scope| scope.declared.get(key).copied())
    }

    /// The vocabulary of `element`, in the innermost scope.
    pub(crate) fn element(&self, element: &Element<'_>) -> Space {
        match element.prefix() {
            None => self.declared("").unwrap_or(Space::None),
            Some(prefix) => self
                .declared(prefix)
                .unwrap_or_else(|| Space::customary(prefix)),
        }
    }

    /// What the attribute of `element` in `space` named `local` says. An
    /// attribute without a prefix is in no namespace, whatever the
    /// element's default is.
    pub(crate) fn attribute<'e>(
        &self,
        element: &'e Element<'_>,
        space: Space,
        local: &str,
    ) -> Option<&'e str> {
        element
            .attributes()
            .iter()
            .find(|attribute| {
                let named = match attribute.prefix() {
                    None => Space::None,
                    Some(prefix) => self
                        .declared(prefix)
                        .unwrap_or_else(|| Space::customary(prefix)),
                };
                named == space && attribute.local() == local
            })
            .map(lunarlight_xml::Attribute::value)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_xml::{Event, Options, Reader};

    use super::*;

    /// The first element of `text` and its scope, within `scopes`.
    fn entered<'t>(text: &'t str, scopes: &mut Scopes, bases: &mut Bases) -> Element<'t> {
        let mut reader = Reader::new(text, Options::new(8));
        let Ok(Event::Start(element)) = reader.read() else {
            panic!("{text} starts with an element");
        };
        scopes.enter(&element, bases);
        element
    }

    #[test]
    fn a_namespace_is_known_by_what_it_is_and_not_by_its_prefix() {
        let mut scopes = Scopes::default();
        let mut bases = Bases::default();
        let root = entered(
            "<f xmlns='http://www.w3.org/2005/Atom' xmlns:m='http://purl.org/dc/elements/1.1/' xmlns:content='http://example.org/x'/>",
            &mut scopes,
            &mut bases,
        );
        assert_eq!(scopes.element(&root), Space::Atom);
        let date = entered("<m:date/>", &mut scopes, &mut bases);
        assert_eq!(scopes.element(&date), Space::Dc);
        scopes.leave();
        let other = entered("<content:encoded/>", &mut scopes, &mut bases);
        assert_eq!(scopes.element(&other), Space::Other);
        scopes.leave();
        let inner = entered(
            "<e xmlns='http://purl.org/rss/1.0/'/>",
            &mut scopes,
            &mut bases,
        );
        assert_eq!(scopes.element(&inner), Space::Rss);
        scopes.leave();
        assert_eq!(scopes.element(&inner), Space::Atom);
        scopes.leave();
        assert_eq!(scopes.element(&inner), Space::None);
    }

    #[test]
    fn each_known_namespace_is_its_vocabulary() {
        let cases = [
            ("", Space::None),
            (" http://www.w3.org/2005/Atom ", Space::Atom),
            ("http://purl.org/atom/ns#", Space::Atom),
            ("http://purl.org/rss/1.0/", Space::Rss),
            ("http://my.netscape.com/rdf/simple/0.9/", Space::Rss),
            ("http://backend.userland.com/rss2", Space::Rss),
            ("http://backend.userland.com/RSS2", Space::Rss),
            ("http://www.w3.org/1999/02/22-rdf-syntax-ns#", Space::Rdf),
            ("http://purl.org/dc/elements/1.1/", Space::Dc),
            ("http://purl.org/rss/1.0/modules/content/", Space::Content),
            ("http://search.yahoo.com/mrss/", Space::Other),
        ];
        for (uri, space) in cases {
            assert_eq!(Space::named(uri), space, "{uri}");
        }
    }

    #[test]
    fn a_customary_prefix_undeclared_is_read_as_the_custom_has_it() {
        let mut scopes = Scopes::default();
        let mut bases = Bases::default();
        for (text, space) in [
            ("<atom:link/>", Space::Atom),
            ("<rdf:RDF/>", Space::Rdf),
            ("<dc:date/>", Space::Dc),
            ("<content:encoded/>", Space::Content),
            ("<media:title/>", Space::Other),
            ("<title/>", Space::None),
        ] {
            let element = entered(text, &mut scopes, &mut bases);
            assert_eq!(scopes.element(&element), space, "{text}");
            scopes.leave();
        }
    }

    #[test]
    fn an_attribute_is_found_by_its_namespace_and_its_name() {
        let mut scopes = Scopes::default();
        let mut bases = Bases::default();
        let item = entered(
            "<item xmlns='http://purl.org/rss/1.0/' xmlns:r='http://www.w3.org/1999/02/22-rdf-syntax-ns#' r:about='a' type='html' rdf:resource='b' x:about='c'/>",
            &mut scopes,
            &mut bases,
        );
        assert_eq!(scopes.attribute(&item, Space::Rdf, "about"), Some("a"));
        assert_eq!(scopes.attribute(&item, Space::None, "type"), Some("html"));
        assert_eq!(scopes.attribute(&item, Space::Rdf, "resource"), Some("b"));
        assert_eq!(scopes.attribute(&item, Space::Rss, "type"), None);
        assert_eq!(scopes.attribute(&item, Space::None, "about"), None);
        assert_eq!(scopes.attribute(&item, Space::Rdf, "missing"), None);
    }

    #[test]
    fn each_element_is_within_the_innermost_base() {
        let mut scopes = Scopes::default();
        let mut bases = Bases::default();
        assert_eq!(scopes.base(), None);
        entered(
            "<f xml:base='https://example.org/a/'/>",
            &mut scopes,
            &mut bases,
        );
        assert_eq!(scopes.base(), Some(0));
        entered("<e/>", &mut scopes, &mut bases);
        assert_eq!(scopes.base(), Some(0));
        entered("<l xml:base='b/'/>", &mut scopes, &mut bases);
        assert_eq!(scopes.base(), Some(1));
        scopes.leave();
        scopes.leave();
        assert_eq!(scopes.base(), Some(0));
        let resolved = bases.resolve(None);
        let link = crate::link::Written::new("c", Some(1)).unwrap();
        assert_eq!(
            resolved.link(&link).as_deref(),
            Some("https://example.org/a/b/c")
        );
    }
}
