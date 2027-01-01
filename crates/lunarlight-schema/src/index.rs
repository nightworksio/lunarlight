//! Every schema of every document found, and every name one is reached
//! by: a document's own, an `$id` and an `$anchor`.
//!
//! A `$ref` may name a schema that is written later than itself, or in
//! another document, so every schema is found before any is read: each is
//! given its place in the order they are written, a document's after the
//! one before it, and the URI its own references resolve against. This is
//! also where a schema that uses a keyword not taken is refused, wherever
//! it is, whether a reference reaches it or not: a schema is taken whole or
//! not at all.

use std::collections::BTreeMap;

use lunarlight_http::percent::decode_text;
use lunarlight_http::reference::resolve;
use lunarlight_json::{Document, Node, Pointer, Value};

use crate::error::{Bound, Error, Kind};
use crate::keyword::{DIALECT, Holds, holds, taken};
use crate::limits::Limits;

/// The base a document's name is resolved against where it is a path and
/// not a URI: one of a scheme nothing else uses, so a reference resolved
/// against it is one of the documents handed over or none.
pub(crate) const BASE: &str = "lunarlight:/";

/// A document handed over: the name the caller gave it, the URI that name
/// resolves to, and what it was read as.
pub(crate) struct Text<'t> {
    pub(crate) name: &'t str,
    pub(crate) uri: String,
    pub(crate) document: Document<'t>,
}

/// Where a schema is: its document, its value, the JSON Pointer to it, and
/// the URI its references resolve against.
pub(crate) struct Place<'d> {
    pub(crate) document: usize,
    pub(crate) node: Node<'d>,
    pub(crate) pointer: Pointer,
    pub(crate) base: String,
}

/// Every schema found, in the order they are written, and the names each
/// is reached by.
pub(crate) struct Index<'d, 't> {
    pub(crate) texts: &'d [Text<'t>],
    pub(crate) places: Vec<Place<'d>>,
    /// The schema that is each document's own value, by its document.
    pub(crate) roots: Vec<usize>,
    limits: Limits,
    /// The keyword the caller marks a secret by, where it names one.
    secret: Option<&'d str>,
    /// Each schema's place among them, by its document and its first byte,
    /// which no other value of the document starts at.
    found: BTreeMap<(usize, usize), usize>,
    /// Each schema an absolute URI without a fragment names.
    resources: BTreeMap<String, usize>,
    /// Each schema an `$anchor` names, by the URI it is resolved against
    /// and the anchor.
    anchors: BTreeMap<(String, String), usize>,
}

impl<'d, 't> Index<'d, 't> {
    /// Every schema of `texts`, found.
    pub(crate) fn new(
        texts: &'d [Text<'t>],
        limits: Limits,
        secret: Option<&'d str>,
    ) -> Result<Self, Error> {
        let mut index = Self {
            texts,
            places: Vec::new(),
            roots: Vec::new(),
            limits,
            secret,
            found: BTreeMap::new(),
            resources: BTreeMap::new(),
            anchors: BTreeMap::new(),
        };
        for (document, text) in texts.iter().enumerate() {
            if index.resources.contains_key(&text.uri) {
                return Err(Error::new(Kind::Duplicate, text.name, "", None));
            }
            let first = index.places.len();
            index.resources.insert(text.uri.clone(), first);
            index.roots.push(first);
            index.walk(
                document,
                text.document.root(),
                Pointer::root(),
                &text.uri,
                None,
            )?;
        }
        Ok(index)
    }

    /// The limits the documents are read within.
    pub(crate) const fn limits(&self) -> Limits {
        self.limits
    }

    /// The keyword the caller marks a secret by, where it names one.
    pub(crate) const fn secret(&self) -> Option<&'d str> {
        self.secret
    }

    /// The name of the document `document`.
    pub(crate) fn name(&self, document: usize) -> &'t str {
        self.texts.get(document).map_or("", |text| text.name)
    }

    /// An error of `kind` at `pointer` in the document `document`.
    pub(crate) fn error(
        &self,
        kind: Kind,
        document: usize,
        pointer: &Pointer,
        keyword: Option<&str>,
    ) -> Error {
        Error::new(kind, self.name(document), &pointer.to_string(), keyword)
    }

    /// The schema at `node` and every schema within it, found.
    fn walk(
        &mut self,
        document: usize,
        node: Node<'d>,
        pointer: Pointer,
        base: &str,
        keyword: Option<&str>,
    ) -> Result<(), Error> {
        let object = match node.value() {
            Value::Bool(_) => {
                self.place(document, node, pointer, base.to_owned())?;
                return Ok(());
            }
            Value::Object(object) => object,
            _ => return Err(self.error(Kind::Invalid, document, &pointer, keyword)),
        };
        self.distinct(document, node, &pointer, None)?;
        let mut base = base.to_owned();
        if let Some(id) = object.get("$id") {
            let at = pointer.clone().child("$id");
            let invalid = || self.error(Kind::Invalid, document, &at, Some("$id"));
            let written = id.as_str().ok_or_else(invalid)?;
            let resolved = resolve(&base, written).ok_or_else(invalid)?;
            let (uri, fragment) = resolved.split_once('#').unwrap_or((&resolved, ""));
            if !fragment.is_empty() {
                return Err(invalid());
            }
            // A document handed over under its own `$id` names one schema
            // by one URI twice, which is no second name; only a URI
            // recorded for another schema is.
            match self.resources.get(uri) {
                Some(known) if *known == self.places.len() => {}
                Some(_) => return Err(self.error(Kind::Duplicate, document, &at, Some("$id"))),
                None => {
                    self.resources.insert(uri.to_owned(), self.places.len());
                }
            }
            uri.clone_into(&mut base);
        }
        let id = self.place(document, node, pointer.clone(), base.clone())?;
        for member in object.members() {
            let key = member.name();
            let at = pointer.clone().child(key);
            if !taken(key) && self.secret != Some(key) {
                return Err(self.error(Kind::Untaken, document, &at, Some(key)));
            }
            match key {
                "$schema" => match member.as_str() {
                    Some(dialect) if dialect.strip_suffix('#').unwrap_or(dialect) == DIALECT => {}
                    Some(_) => return Err(self.error(Kind::Dialect, document, &at, Some(key))),
                    None => return Err(self.error(Kind::Invalid, document, &at, Some(key))),
                },
                "$anchor" => {
                    let name = member.as_str().filter(|name| is_anchor(name));
                    let Some(name) = name else {
                        return Err(self.error(Kind::Invalid, document, &at, Some(key)));
                    };
                    let named = (base.clone(), name.to_owned());
                    if self.anchors.contains_key(&named) {
                        return Err(self.error(Kind::Duplicate, document, &at, Some(key)));
                    }
                    self.anchors.insert(named, id);
                }
                _ => self.within(document, member, at, &base, key)?,
            }
        }
        Ok(())
    }

    /// The schemas the member `key` holds, at `member`, found.
    fn within(
        &mut self,
        document: usize,
        member: Node<'d>,
        at: Pointer,
        base: &str,
        key: &str,
    ) -> Result<(), Error> {
        match (holds(key), member.value()) {
            (Holds::Nothing, _) => Ok(()),
            (Holds::One, _) => self.walk(document, member, at, base, Some(key)),
            (Holds::List, Value::Array(array)) if !array.is_empty() => {
                for (index, item) in array.items().enumerate() {
                    let place = at.clone().child(index.to_string());
                    self.walk(document, item, place, base, Some(key))?;
                }
                Ok(())
            }
            (Holds::Named, Value::Object(object)) => {
                self.distinct(document, member, &at, Some(key))?;
                for named in object.members() {
                    let place = at.clone().child(named.name());
                    self.walk(document, named, place, base, Some(key))?;
                }
                Ok(())
            }
            _ => Err(self.error(Kind::Invalid, document, &at, Some(key))),
        }
    }

    /// Refuses an object of `node` with a key twice, at the later of the
    /// two, about `keyword`, or the key itself where that is `None`.
    fn distinct(
        &self,
        document: usize,
        node: Node<'d>,
        pointer: &Pointer,
        keyword: Option<&str>,
    ) -> Result<(), Error> {
        let Some(hidden) = node.children().find(Node::is_shadowed) else {
            return Ok(());
        };
        let key = hidden.name();
        let at = pointer.clone().child(key);
        Err(self.error(Kind::Duplicate, document, &at, Some(keyword.unwrap_or(key))))
    }

    /// The schema at `node`, given its place among them.
    fn place(
        &mut self,
        document: usize,
        node: Node<'d>,
        pointer: Pointer,
        base: String,
    ) -> Result<usize, Error> {
        if self.places.len() >= self.limits.most_schemas() {
            let past = Kind::TooLarge {
                what: Bound::Schemas,
                limit: self.limits.most_schemas(),
            };
            return Err(self.error(past, document, &pointer, None));
        }
        let id = self.places.len();
        self.found.insert((document, node.span().start), id);
        self.places.push(Place {
            document,
            node,
            pointer,
            base,
        });
        Ok(id)
    }

    /// The schema the value `node` of the document `document` is, if it is
    /// one.
    pub(crate) fn schema_at(&self, document: usize, node: Node<'_>) -> Option<usize> {
        self.found.get(&(document, node.span().start)).copied()
    }

    /// The schema `reference` names, resolved against `base`: by a URI,
    /// and then by a JSON Pointer within it or an anchor. [`Kind::Remote`]
    /// where the URI is of no document or schema handed over, and
    /// [`Kind::Unresolved`] where what follows it names no schema.
    pub(crate) fn reference(&self, base: &str, reference: &str) -> Result<usize, Kind> {
        let resolved = resolve(base, reference).ok_or(Kind::Unresolved)?;
        let (uri, fragment) = match resolved.split_once('#') {
            Some((uri, fragment)) => (uri, fragment),
            None => (resolved.as_str(), ""),
        };
        let resource = *self.resources.get(uri).ok_or(Kind::Remote)?;
        if fragment.is_empty() {
            return Ok(resource);
        }
        let fragment = decode_text(fragment).map_err(|_| Kind::Unresolved)?;
        if !fragment.starts_with('/') {
            return self
                .anchors
                .get(&(uri.to_owned(), fragment))
                .copied()
                .ok_or(Kind::Unresolved);
        }
        let pointer =
            Pointer::parse_within(&fragment, &self.limits.json()).map_err(|_| Kind::Unresolved)?;
        let place = self.places.get(resource).ok_or(Kind::Unresolved)?;
        let whole = pointer.tokens().fold(place.pointer.clone(), Pointer::child);
        let text = self.texts.get(place.document).ok_or(Kind::Unresolved)?;
        let node = text.document.pointed(&whole).ok_or(Kind::Unresolved)?;
        self.schema_at(place.document, node).ok_or(Kind::Unresolved)
    }
}

/// Whether `name` is an anchor as 2020-12 writes one: a letter or `_`, then
/// letters, digits, `-`, `.` and `_`.
fn is_anchor(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'))
}

/// The URI the document named `name` is reached by: `name` resolved
/// against [`BASE`], without a fragment.
pub(crate) fn uri_of(name: &str) -> String {
    let resolved = resolve(BASE, name).unwrap_or_else(|| BASE.to_owned());
    match resolved.split_once('#') {
        Some((uri, _)) => uri.to_owned(),
        None => resolved,
    }
}

#[cfg(test)]
mod tests;
