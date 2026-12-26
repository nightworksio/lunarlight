//! What a document of `OpenAPI` 3.2 says that one of 3.1 does not: a name
//! of its own, media types among its components, methods by any name, and
//! what each event of a stream is.

use lunarlight_json::Node;

use super::Reader;
use super::skipped::Reason;
use crate::error::Error;
use crate::openapi::{DATA, ITEM, data, unread};

/// The key a document names itself by.
pub(super) const OWN: &str = "$self";

/// The key of the media types among a document's components, and the kind
/// a reference to one names.
pub(super) const MEDIA_TYPES: &str = "mediaTypes";

/// Where the dialects of `OpenAPI`'s own schemas are named: 2020-12 and
/// the words of `OpenAPI` beside it, `discriminator` and `xml` among them.
const DIALECTS: &str = "https://spec.openapis.org/oas/";

/// A document of 3.2, by the URI it names itself by: empty where it names
/// none.
#[derive(Clone, Copy)]
pub(super) struct Latest<'d>(&'d str);

impl<'d> Latest<'d> {
    /// The document `root`, which is of 3.2.
    pub(super) fn of(root: Node<'d>) -> Self {
        let own = root.get(OWN.into()).and_then(|own| own.as_str());
        Self(own.unwrap_or_default())
    }
}

/// The reference `to` of a document of 3.2 where `latest` says it is one,
/// as a fragment where it names the document by its own URI. A URI written
/// otherwise, resolved against that one, is of another document.
pub(super) fn local<'t>(latest: Option<Latest<'_>>, to: &'t str) -> &'t str {
    latest
        .and_then(|Latest(own)| to.strip_prefix(own))
        .filter(|rest| rest.starts_with('#'))
        .unwrap_or(to)
}

/// Whether the keyword `$schema` of `member` names a dialect of
/// `OpenAPI`'s own, whose every word but its own is 2020-12's.
pub(super) fn is_dialect(member: Node<'_>) -> bool {
    member.name() == "$schema"
        && member
            .as_str()
            .is_some_and(|dialect| dialect.starts_with(DIALECTS))
}

impl<'d> Reader<'d> {
    /// Lists `item`, what a path holds that is no operation of a method a
    /// contract knows. In 3.2 that may be an operation still, of `query`
    /// or of a method `additionalOperations` names, which is left out as
    /// an operation.
    pub(super) fn beside(&mut self, item: Node<'d>) {
        let latest = self.latest.is_some();
        match item.name() {
            "parameters" => {}
            "query" if latest => self.left(item),
            "additionalOperations" if latest => {
                for operation in item.children() {
                    self.left(operation);
                }
            }
            _ => self.skips.push(Reason::Unheld, item),
        }
    }

    /// Lists the operation `item`, of a method no contract holds.
    fn left(&mut self, item: Node<'d>) {
        self.skips.refused(Reason::Operation, item, unread(item));
    }

    /// The media type `written` is, or in 3.2 names by a `$ref`.
    pub(super) fn media(&mut self, written: Node<'d>) -> Result<Node<'d>, Error> {
        if self.latest.is_none() {
            return Ok(written);
        }
        let (skips, latest) = (&mut self.skips, self.latest);
        Self::resolved(skips, latest, &self.media, MEDIA_TYPES, written)
            .ok_or_else(|| unread(written))
    }

    /// The schema of the data of each event of the stream `media`: in 3.2
    /// the `contentSchema` of the data its `itemSchema` says, written in
    /// place or as a component, and before it the `schema` of the media
    /// type. What else an event written in place says, its name or its id,
    /// is listed: a client hands the stream over unread.
    pub(super) fn events(&mut self, media: Node<'d>) -> Result<Node<'d>, Error> {
        if self.latest.is_none() {
            self.skips.rest(media, &["schema"]);
            return media.get("schema".into()).ok_or_else(|| unread(media));
        }
        self.skips.rest(media, &[ITEM]);
        let item = media.get(ITEM.into()).ok_or_else(|| unread(media))?;
        if let Some(name) = self.named(item) {
            let component = self.schemas.get(name.as_str()).copied();
            // Data written in place is a type of each stream that names it.
            let held = component.and_then(data);
            let held = held.filter(|held| self.skips.reaches(*held));
            return held.ok_or_else(|| unread(media));
        }
        let held = data(item).ok_or_else(|| unread(media))?;
        // An event whose data has a schema has both of these.
        let fields = item.get("properties".into());
        let field = fields.and_then(|fields| fields.get(DATA.into()));
        let known: [&[&str]; 3] = [
            &["type", "properties", "required"],
            &[DATA],
            &["type", "contentMediaType", "contentSchema"],
        ];
        let written = [Some(item), fields, field].into_iter().zip(known);
        for (node, known) in written.filter_map(|(node, known)| Some((node?, known))) {
            self.skips.rest(node, known);
        }
        Ok(held)
    }
}
