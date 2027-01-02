//! A contract read from an `OpenAPI` document of any writer.
//!
//! [`Contract::read`] takes the documents this crate writes, and refuses
//! any other, since the contract released is held to exactly what was
//! published. A document of another writer says more than a contract
//! holds, so [`Contract::read_any`] keeps what a contract can hold and
//! lists the rest, each part as a [`Skipped`]: nothing is left out
//! unsaid.
//!
//! # What is read
//!
//! - `openapi`: `3.2.x`, `3.1.x`, or `3.0.x`, whose schemas are translated into
//!   JSON Schema 2020-12. Any other version is a [`Kind::Version`].
//! - `components.schemas`: each a type of the contract, by its name. A
//!   keyword 2020-12 does not have is left out of it. A type whose schema
//!   does not read as types is left out, and so is each type that names
//!   it.
//! - `paths`: each operation, by its method. Its name is its
//!   `operationId`, or made from its method and its path where it has
//!   none of its own. Its parameters are those of its path item and its
//!   own, of the path and of the query, each a text or texts repeated. Its
//!   body and its answers are those of `application/json`, or a stream
//!   of `text/event-stream`; a schema written in place is a type named
//!   after the operation. A media type of the structured suffix `+json`,
//!   `application/vnd.api+json`, is JSON and read as it, and listed as
//!   one a client sends and asks for as `application/json`. An answer of
//!   neither is a file of the content
//!   type its media type names, `image/png` or `text/plain`, held in
//!   memory, or streamed where it says `x-streamed`; a body of neither
//!   leaves its operation out. A body
//!   or an answer of `application/json` whose schema is an `array` with
//!   `items`, written in place or as a component it names, is a list, and
//!   its `items` the type of each item: a route that lists is kept. A
//!   `422` that names each place a body is off, as this crate writes one,
//!   says the body is checked.
//! - `webhooks`, of 3.1 and 3.2: each `post` whose body is JSON of a component, by
//!   its name. One whose body is written in place, of another method, or of
//!   a type that is no object is listed: a contract names the type a
//!   subscriber reads, and no client is written to send one.
//! - What 3.2 says anew: the events of a stream by `itemSchema`, whose
//!   `data` is JSON of its `contentSchema`; a media type by a `$ref` to
//!   `#/components/mediaTypes/Name`; and `$self`, by which a reference may
//!   name the document. An operation of `query` or of a method
//!   `additionalOperations` names is listed, as a contract knows neither.
//! - `security`: one scheme the document requires, a key in a header or
//!   a bearer token, which `oauth2` and `openIdConnect` are sent as. Where
//!   the document requires none, the first one an operation requires is
//!   the contract's, and an operation that requires nothing is public.
//! - `$ref`: to a component of its kind, `#/components/schemas/Name` in a
//!   schema and `#/components/parameters/Name`, `responses` or
//!   `requestBodies` in an operation, through sixteen references at most.
//!
//! `info.title`, `info.version`, `jsonSchemaDialect` where it is 2020-12,
//! the `description` of a response, what a subscriber answers a webhook,
//! and a `default` response that is a problem alone are read past
//! unlisted: a document must say them, and a
//! contract writes its own.
//!
//! # What it costs
//!
//! The document is JSON of 128 levels at most, each key once, and is held
//! to [`Limits`]: past one it is refused as a [`Kind::TooLarge`]. By
//! default it is a megabyte, holds 1024 operations and as many webhooks,
//! and is read where at most 32768 parts are skipped, whose pointers are
//! 16 megabytes at most, and where the components its references name are
//! 32 at most, each counted as often as it is named, as are the types read
//! again once one is left out. Its types are as long together as it may be:
//! one schema many operations name is a type of each. Each reference is looked up by its name, and
//! each schema is written once, so a document costs in proportion to its
//! length and to what its references lead to.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use lunarlight_http::PathTemplate;
use lunarlight_json::Node;
use lunarlight_schema::DIALECT;

use crate::carrier::Carrier;
use crate::contract::Contract;
use crate::error::{Error, Kind};
use crate::limits::Limits;
use crate::openapi::{Version, WEBHOOKS, opened_within};
use crate::operation::Method;

mod latest;
mod naming;
mod operation;
mod schema;
mod skipped;
mod types;
mod webhooks;

pub use skipped::{Reason, Skipped};

use latest::{Latest, MEDIA_TYPES, OWN, local};
use schema::Writer;
use types::Candidate;

/// The prefix of the version of a document whose schemas are of the
/// dialect of `OpenAPI` 3.0.
const OLD: &str = "3.0.";

/// How many references are followed from a parameter, a body or a
/// response to the component it is: a chain longer, or one that comes
/// round, names nothing.
const MOST_FOLLOWED: usize = 16;

impl Contract {
    /// The contract an `OpenAPI` document of any writer holds, of version
    /// 3.2, 3.1 or 3.0, and each part of the document the contract does not
    /// hold, in the order the document writes them.
    ///
    /// The operations are in the order of their paths and of their
    /// methods under each. A generator shows the parts skipped, or fails
    /// on those whose [`Reason::narrows`].
    ///
    /// ```
    /// use lunarlight_contract::Contract;
    ///
    /// let (contract, skipped) = Contract::read_any(r##"{
    ///     "openapi": "3.0.3",
    ///     "info": {"title": "Notes", "version": "1"},
    ///     "tags": [{"name": "notes"}],
    ///     "paths": {"/notes/{id}": {"get": {
    ///         "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
    ///         "responses": {"200": {"description": "The note.", "content": {"application/json": {
    ///             "schema": {"$ref": "#/components/schemas/Note"}
    ///         }}}}
    ///     }}},
    ///     "components": {"schemas": {"Note": {
    ///         "type": "object",
    ///         "properties": {"text": {"type": "string", "nullable": true}}
    ///     }}}
    /// }"##)?;
    /// let show = &contract.operations()[0];
    /// assert_eq!((show.name(), show.successes()[0].answer()), ("get notes by id", Some("Note")));
    /// let places: Vec<(&str, &str)> = skipped.iter().map(|part| (part.at(), part.kind())).collect();
    /// assert_eq!(places, [("/tags", "unheld")]);
    /// # Ok::<(), lunarlight_contract::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Unread`] where the document is not
    /// JSON with each key once, of 128 levels at most;
    /// [`Kind::Version`] where it is not of `OpenAPI` 3.2, 3.1 or 3.0;
    /// [`Kind::TooLarge`] where it passes one of the default [`Limits`]: it
    /// is longer than a megabyte, holds more than 1024 operations, 1024
    /// webhooks or 32768 parts to skip, names components of more than 32
    /// megabytes in all, or has types of more than a megabyte together or of
    /// more than 10000 schemas; and [`Kind::Schema`] where its schemas do not read
    /// as types once 64 of them are left out one by one.
    pub fn read_any(openapi: &str) -> Result<(Self, Vec<Skipped>), Error> {
        Self::read_any_within(openapi, Limits::new())
    }

    /// The contract of a document of any writer, as
    /// [`read_any`](Self::read_any) reads one, within `limits` in place of
    /// the default ones: for a document its caller knows to be longer. The
    /// contract keeps them, as [`within`](Self::within) has it.
    ///
    /// # Errors
    ///
    /// As [`read_any`](Self::read_any), each bound the one of `limits`.
    pub fn read_any_within(openapi: &str, limits: Limits) -> Result<(Self, Vec<Skipped>), Error> {
        let document = opened_within(openapi, limits)?;
        let root = document.root();
        let written = root.get("openapi".into()).and_then(|node| node.as_str());
        let version = written.and_then(Version::read);
        let old = version.is_none();
        if old && !written.is_some_and(|written| written.starts_with(OLD)) {
            return Err(Error::new(Kind::Version, "/openapi"));
        }
        let latest = (version == Some(Version::V3_2)).then(|| Latest::of(root));
        let mut reader = Reader::new(root, old, latest, limits);
        reader.around(root);
        let found = reader.found(root)?;
        let ids: Vec<(Option<&str>, Method, &str)> = found
            .iter()
            .map(|found| (found.id(), found.method, found.template))
            .collect();
        let names = naming::names(&ids);
        let guard = reader.guard(root, &found);
        let scheme = guard.as_ref().map(|guard| (guard.scheme, guard.rooted));
        let mut read = Vec::new();
        for (found, name) in found.iter().zip(&names) {
            match reader.operation(found, name, scheme) {
                Ok((operation, placed)) => read.push((found.item, operation, placed)),
                Err(error) => reader.skips.refused(Reason::Operation, found.item, error),
            }
        }
        // What is over already is refused before its types are read.
        reader.skips.bounded()?;
        let (mut contract, types) = types::kept(&reader.candidates, &mut reader.skips, limits)?;
        // The credential is one a contract is guarded by already: its header
        // was held to that as its scheme was read.
        contract.carrier = guard.map(|guard| guard.carrier);
        let mut orphaned = BTreeSet::new();
        for (item, operation, placed) in read {
            let gone = operation
                .body
                .iter()
                .chain(operation.answers_named())
                .find(|name| !types.contains(*name))
                .cloned();
            let held = if let Some(gone) = gone {
                Err(Error::new(Kind::Reference, &gone))
            } else {
                contract.hold(operation)
            };
            if let Err(error) = held {
                reader.skips.refused(Reason::Operation, item, error);
                orphaned.extend(placed);
            }
        }
        for (item, delivery) in reader.deliveries(root)? {
            let held = if types.contains(&delivery.body) {
                contract.send(delivery)
            } else {
                Err(Error::new(Kind::Reference, &delivery.body))
            };
            if let Err(error) = held {
                reader.skips.refused(Reason::Unheld, item, error);
            }
        }
        // A type written in place of an operation left out is no type of
        // the contract, but where a type that stays names it.
        let referred: BTreeSet<&String> = reader
            .candidates
            .iter()
            .filter(|candidate| !orphaned.contains(&candidate.name))
            .flat_map(|candidate| &candidate.names)
            .collect();
        orphaned.retain(|name| !referred.contains(name));
        let contract = contract.without(&orphaned);
        reader.skips.listed().map(|skipped| (contract, skipped))
    }
}

/// The parts skipped as a document is read, each with the byte it is at,
/// and how much of the document its references led to.
pub(crate) struct Skips {
    found: Vec<(usize, Skipped)>,
    /// Each part kept, by the byte it is at and why it is skipped: a
    /// parameter of a path item, or a component many operations name, is
    /// read for each of them and kept once.
    kept: HashSet<(usize, Reason)>,
    /// How many bytes their pointers are.
    pointed: usize,
    /// How many bytes the components named so far are, and the types read
    /// again since one was left out.
    reached: usize,
    /// Whether the document is past one of these bounds.
    over: bool,
    limits: Limits,
}

impl Skips {
    /// No part skipped, of a document read within `limits`.
    fn new(limits: Limits) -> Self {
        Self {
            found: Vec::new(),
            kept: HashSet::new(),
            pointed: 0,
            reached: 0,
            over: false,
            limits,
        }
    }

    /// The part `node`, skipped for `reason`.
    fn push(&mut self, reason: Reason, node: Node<'_>) {
        let position = node.span().start;
        if self.takes(position, reason) {
            self.keep(position, Skipped::new(reason, node.pointer().to_string()));
        }
    }

    /// The part `node`, skipped for `reason`, which `error` says more of.
    fn refused(&mut self, reason: Reason, node: Node<'_>, error: Error) {
        let position = node.span().start;
        if self.takes(position, reason) {
            let at = node.pointer().to_string();
            self.keep(position, Skipped::with(reason, at, error));
        }
    }

    /// `skipped`, which is at the byte `position` of the document.
    fn add(&mut self, position: usize, skipped: Skipped) {
        if self.takes(position, skipped.reason()) {
            self.keep(position, skipped);
        }
    }

    /// Whether a part at the byte `position`, skipped for `reason`, is one
    /// to keep: asked before its pointer is written, which is as long as
    /// every key above it.
    fn takes(&mut self, position: usize, reason: Reason) -> bool {
        if self.over || !self.kept.insert((position, reason)) {
            return false;
        }
        if self.found.len() >= self.limits.most_skipped() {
            self.over = true;
        }
        !self.over
    }

    /// Keeps `skipped`, unless its pointer is past what all may be.
    fn keep(&mut self, position: usize, skipped: Skipped) {
        self.pointed = self.pointed.saturating_add(skipped.at().len());
        if self.pointed > self.limits.most_pointed() {
            self.over = true;
        } else {
            self.found.push((position, skipped));
        }
    }

    /// Whether the component `node`, which a reference names, is read: not
    /// once the components named are past their limit.
    fn reaches(&mut self, node: Node<'_>) -> bool {
        self.charge(node.span().len());
        !self.over
    }

    /// Charges `bytes` more that are read again, once for each time they are.
    fn charge(&mut self, bytes: usize) {
        self.reached = self.reached.saturating_add(bytes);
        if self.reached > self.limits.most_reached() {
            self.over = true;
        }
    }

    /// Refuses a document that is past a bound.
    fn bounded(&self) -> Result<(), Error> {
        if self.over {
            return Err(Error::new(Kind::TooLarge, ""));
        }
        Ok(())
    }

    /// Each member of the object `node` that is none of `known`, as a
    /// part a contract holds nothing of.
    fn rest(&mut self, node: Node<'_>, known: &[&str]) {
        for member in node.children() {
            if !known.contains(&member.name()) {
                self.push(Reason::Unheld, member);
            }
        }
    }

    /// The parts skipped, in the order the document writes them.
    fn listed(mut self) -> Result<Vec<Skipped>, Error> {
        self.bounded()?;
        self.found.sort_by_key(|(position, _)| *position);
        Ok(self.found.into_iter().map(|(_, skipped)| skipped).collect())
    }
}

/// A component's name as a reference writes it, a token of a JSON
/// Pointer, read: `~1` is `/` and `~0` is `~`.
fn token(written: &str) -> String {
    written.replace("~1", "/").replace("~0", "~")
}

/// The components of a kind, by their names.
type Named<'d> = BTreeMap<&'d str, Node<'d>>;

/// The members of `node`'s member `key`, by their names.
fn named<'d>(node: Option<Node<'d>>, key: &str) -> Named<'d> {
    node.and_then(|node| node.get(key.into()))
        .map(|section| {
            section
                .children()
                .map(|member| (member.name(), member))
                .collect()
        })
        .unwrap_or_default()
}

/// An operation as a document writes it.
struct Found<'d> {
    method: Method,
    template: &'d str,
    /// Its template as `lunarlight-http` reads it, where it is one.
    path: Option<PathTemplate>,
    item: Node<'d>,
    /// The parameters of its path item.
    shared: Option<Node<'d>>,
}

impl<'d> Found<'d> {
    /// Its `operationId`, where it has one.
    fn id(&self) -> Option<&'d str> {
        self.item
            .get("operationId".into())
            .and_then(|node| node.as_str())
    }
}

/// The credential a document is guarded by.
struct Guard<'d> {
    /// The name of its scheme.
    scheme: &'d str,
    /// How it is sent.
    carrier: Carrier,
    /// Whether the document requires it of each operation, and not each
    /// operation of its own.
    rooted: bool,
}

/// The reader of one document.
struct Reader<'d> {
    /// Whether the document is of `OpenAPI` 3.0.
    old: bool,
    /// What the document says as one of 3.2, where it is one.
    latest: Option<Latest<'d>>,
    skips: Skips,
    parameters: Named<'d>,
    responses: Named<'d>,
    bodies: Named<'d>,
    schemes: Named<'d>,
    /// The media types a document of 3.2 has among its components.
    media: Named<'d>,
    /// Each schema among the components, as the document writes it: what
    /// a body or an answer that names one is read by.
    schemas: Named<'d>,
    /// Each type the document may give the contract, and where each is in
    /// the list by its name.
    candidates: Vec<Candidate>,
    types: BTreeMap<String, usize>,
    /// The types written in place in the operation being read, which are
    /// the contract's once the operation is read whole.
    pending: Vec<Candidate>,
}

impl<'d> Reader<'d> {
    /// The reader of the document `root`, with each of its components'
    /// schemas a type the contract may hold.
    fn new(root: Node<'d>, old: bool, latest: Option<Latest<'d>>, limits: Limits) -> Self {
        let components = root.get("components".into());
        let mut reader = Self {
            old,
            latest,
            skips: Skips::new(limits),
            parameters: named(components, "parameters"),
            responses: named(components, "responses"),
            bodies: named(components, "requestBodies"),
            schemes: named(components, "securitySchemes"),
            media: named(components, MEDIA_TYPES),
            schemas: named(components, "schemas"),
            candidates: Vec::new(),
            types: BTreeMap::new(),
            pending: Vec::new(),
        };
        for (name, schema) in reader.schemas.clone() {
            let candidate = reader.candidate(name, schema);
            reader.keep(candidate);
        }
        reader
    }

    /// Keeps `candidate` as a type the contract may hold.
    fn keep(&mut self, candidate: Candidate) {
        self.types
            .insert(candidate.name.clone(), self.candidates.len());
        self.candidates.push(candidate);
    }

    /// The schema `node` as the type `name` the contract may hold.
    fn candidate(&mut self, name: &str, node: Node<'d>) -> Candidate {
        let mut writer = Writer {
            old: self.old,
            latest: self.latest,
            skips: &mut self.skips,
            names: Vec::new(),
            broken: None,
        };
        let mut schema = String::new();
        writer.schema(node, &mut schema);
        let broken = writer
            .broken
            .map(|node| (node.span().start, node.pointer().to_string()));
        Candidate {
            name: name.to_owned(),
            schema,
            names: writer.names,
            at: node.pointer().to_string(),
            position: node.span().start,
            broken,
        }
    }

    /// Lists what the document says around its paths and its components
    /// that a contract holds nothing of.
    fn around(&mut self, root: Node<'d>) {
        let mut known = vec![
            "openapi",
            "info",
            "jsonSchemaDialect",
            "security",
            "paths",
            "components",
        ];
        if !self.old {
            known.push(WEBHOOKS);
        }
        if self.latest.is_some() {
            known.push(OWN);
        }
        self.skips.rest(root, &known);
        if let Some(info) = root.get("info".into()) {
            self.skips.rest(info, &["title", "version"]);
        }
        if let Some(dialect) = root.get("jsonSchemaDialect".into())
            && dialect.as_str() != Some(DIALECT)
        {
            self.skips.push(Reason::Unheld, dialect);
        }
        if let Some(components) = root.get("components".into()) {
            let mut known = vec![
                "schemas",
                "securitySchemes",
                "parameters",
                "responses",
                "requestBodies",
            ];
            if self.latest.is_some() {
                known.push(MEDIA_TYPES);
            }
            self.skips.rest(components, &known);
        }
    }

    /// Each operation the document `root` writes, in the order of their
    /// paths and of their methods under each; what a path holds beside
    /// its operations and their parameters is listed.
    fn found(&mut self, root: Node<'d>) -> Result<Vec<Found<'d>>, Error> {
        let mut found = Vec::new();
        let Some(paths) = root.get("paths".into()) else {
            return Ok(found);
        };
        for path in paths.children() {
            let template = path.name();
            if !template.starts_with('/') {
                self.skips.push(Reason::Unheld, path);
                continue;
            }
            // `{+name}` is no parameter of `OpenAPI`'s.
            let read = PathTemplate::new(template).ok();
            let read = read.filter(|template| template.rest().is_none());
            let shared = path.get("parameters".into());
            for item in path.children() {
                let method = Method::ALL
                    .into_iter()
                    .find(|method| method.key() == item.name());
                let Some(method) = method else {
                    self.beside(item);
                    continue;
                };
                if found.len() >= self.skips.limits.most_operations() {
                    return Err(Error::new(Kind::TooLarge, "/paths"));
                }
                found.push(Found {
                    method,
                    template,
                    path: read.clone(),
                    item,
                    shared,
                });
            }
        }
        Ok(found)
    }

    /// The component `node` is, or names by a `$ref` to one of `kind`
    /// among `components`, by its own URI where `latest` says it has one;
    /// where it names none, it is listed and nothing
    /// is answered.
    fn resolved(
        skips: &mut Skips,
        latest: Option<Latest<'d>>,
        components: &Named<'d>,
        kind: &str,
        node: Node<'d>,
    ) -> Option<Node<'d>> {
        let mut at = node;
        for _ in 0..=MOST_FOLLOWED {
            let Some(to) = at.get("$ref".into()).and_then(|to| to.as_str()) else {
                return Some(at);
            };
            let next = local(latest, to)
                .strip_prefix("#/components/")
                .and_then(|rest| rest.strip_prefix(kind))
                .and_then(|rest| rest.strip_prefix('/'))
                .and_then(|name| components.get(token(name).as_str()).copied());
            let Some(next) = next.filter(|next| skips.reaches(*next)) else {
                break;
            };
            at = next;
        }
        skips.push(Reason::Reference, node);
        None
    }
}

#[cfg(test)]
mod tests;
