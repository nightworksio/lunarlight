//! The contract: each operation, and the types they read and answer with,
//! read as one schema of types.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_codegen::named_objects;
use lunarlight_http::PathTemplate;
use lunarlight_json::{New, Options, parse};
use lunarlight_schema::{Bound, Model, Schema};
use lunarlight_typed::refs::identifiers;
use lunarlight_typed::{DEFS, Types};

use crate::carrier::{Carrier, token};
use crate::client::keyed::NAME;
use crate::delivery::Delivery;
use crate::error::{Error, Kind};
use crate::format::Formats;
use crate::limits::Limits;
use crate::media::{EVENTS, is_json};
use crate::operation::{Form, Method, Operation, Refusal, Success, folded, shape};
use crate::rules::rule_kinds;

/// The name of the body's own parameter in each client.
const BODY: &str = "body";

/// The name a TypeScript class keeps for its constructor, which no
/// operation of its client can be named.
const CONSTRUCTOR: &str = "constructor";

/// An application's operations, each a route as a client calls it, and
/// the types they read and answer with.
///
/// Every type is read as one JSON Schema document, each under its name in
/// `$defs`, through `lunarlight-schema`, whose model is what `OpenAPI`'s
/// components are written from, what [`diff`](crate::diff) compares, and
/// what each [`Client`](crate::Client)'s types are generated from. An
/// operation is checked as it is added, so a contract is always whole: the
/// names of its operations and their parameters are ones every client can
/// write, each type it names is in it, and each body and answer is an
/// object or one of a few, or a list of them.
///
/// A list is of a type an operation names, and not a type itself: a type
/// whose schema says an array is one no body and no answer is of. An
/// object can gain a field without breaking a client, and so can each
/// item of a list, where a text, a number or a list of them cannot.
///
/// A type keeps the name it was given, which `OpenAPI` and
/// [`diff`](crate::diff) write. A client writes it by the name
/// [`names`](lunarlight_codegen::names) gives it: as it is where every
/// language writes a type by it (`PanelArray_of_Downloader`), and otherwise
/// made of its words (`body-setup-answer` makes `BodySetupAnswer`). Two
/// types written alike are a [`Kind::Collided`] of the client.
///
/// A contract [`guarded_by`](Self::guarded_by) a credential has each
/// operation but a [`public`](Operation::public) one sent with it, as its
/// [`Carrier`] says.
#[derive(Debug, Clone, Default)]
pub struct Contract {
    pub(crate) operations: Vec<Operation>,
    /// Each webhook the application sends, in the order they were added.
    pub(crate) deliveries: Vec<Delivery>,
    /// Each type, by its name and its schema, in the order of the names.
    pub(crate) types: Vec<(String, String)>,
    /// The model of every type, where there is one.
    pub(crate) model: Option<Model>,
    /// The name of each type of the model a value of which is an object or
    /// one of a few, found once as the model is read: every operation is held
    /// to them, and the types are as long together as the limits take.
    objects: BTreeSet<String>,
    /// How each operation that is not public is sent its credential, where
    /// one is.
    pub(crate) carrier: Option<Carrier>,
    /// What its types are read within.
    limits: Limits,
}

/// Whether two contracts say the same. What each reads its types within is
/// no part of that: a contract read from a long document is the one it was
/// written from. Which types are objects is what the model says.
impl PartialEq for Contract {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            operations,
            deliveries,
            types,
            model,
            objects: _,
            carrier,
            limits: _,
        } = other;
        let own = (&self.operations, &self.deliveries, &self.types);
        let sent = (&self.model, &self.carrier);
        (own, sent) == ((operations, deliveries, types), (model, carrier))
    }
}

impl Eq for Contract {}

impl Contract {
    /// A contract with no operation.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The contract, which reads the types it takes from here on within
    /// `limits`, in place of the default ones: how long they are together,
    /// how many schemas they are and how much work that is. The other bounds
    /// are a document's.
    #[must_use]
    pub const fn within(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The contract, each of whose operations but a
    /// [`public`](Operation::public) one is sent with a credential as
    /// `carrier` says, in place of any it had.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Header`] where the carrier's header
    /// is not named as RFC 9110 names a field, or is one a client or HTTP
    /// writes itself: `accept`, `connection`, `content-length`,
    /// `content-type`, `host`, `te` or `transfer-encoding`.
    pub fn guarded_by(self, carrier: Carrier) -> Result<Self, Error> {
        if !carrier.sendable() {
            return Err(Error::new(Kind::Header, carrier.header_name()));
        }
        Ok(Self {
            carrier: Some(carrier),
            ..self
        })
    }

    /// How each operation that is not public is sent its credential, where
    /// the contract is [`guarded_by`](Self::guarded_by) one.
    #[must_use]
    pub const fn carrier(&self) -> Option<&Carrier> {
        self.carrier.as_ref()
    }

    /// The contract, with `operation` and the types it names.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Name`] where the name of the operation
    /// or of a parameter is not one every client can write;
    /// [`Kind::Repeated`] where an operation of its name,
    /// or of its method and template, is in the contract already;
    /// [`Kind::Template`] where its template is none, or ends in the rest of
    /// a path, which no path of `OpenAPI`'s does; [`Kind::Status`] where
    /// a status it answers with is not a success; [`Kind::Parameter`] where two of its
    /// parameters are named alike; [`Kind::Conflict`] where a type it names
    /// has another schema than one of that name in the contract;
    /// [`Kind::Reference`] where a schema names what is not a type of the
    /// contract; [`Kind::Format`] where one names a format the contract does
    /// not know for a value of its type, as [`Unknown`](crate::Unknown) says
    /// it; [`Kind::Schema`] where `lunarlight-schema` does not read
    /// one as types; [`Kind::TooLarge`] where the types together are more
    /// than [`Limits`] take; [`Kind::Shape`] where its body or its answer, or each
    /// item of one that is a list, is not
    /// an object, or one of a few, each named or
    /// written in place as an object of one member that is always there, no
    /// two of one member; and [`Kind::Body`] where it reads a body with
    /// `GET`, `HEAD` or `TRACE`, or answers with one to `HEAD` or on `204`
    /// or `205`; and [`Kind::Media`] where the content type of a file it
    /// answers with is not a type and a subtype, or is JSON,
    /// `application/json` or one of the suffix `+json`, or
    /// `text/event-stream`. A problem it
    /// [`refuses`](Operation::refuses) with is
    /// [`Kind::Status`] where its status is not an error's, `4xx` or `5xx`,
    /// [`Kind::Name`] where its code holds no word, and [`Kind::Conflict`]
    /// where its code is written as another's of the contract is, `NOT_FOUND`
    /// and `not-found`, or named with another status. The kind of a rule it
    /// is [`ruled`](Operation::ruled) by is a [`Kind::Rule`] where it is not
    /// a word in `snake_case`, or is a keyword of a schema.
    pub fn with(self, operation: Operation) -> Result<Self, Error> {
        self.adding(operation, Formats::Known)
    }

    /// The contract, with each operation of a route `routes` picks
    /// refusing a request with a problem of `code` on `status`, as
    /// [`Operation::refusing`] has it: a refusal a server answers before
    /// it looks for the route, told of each operation it is answered to.
    ///
    /// # Errors
    ///
    /// [`Error`] as [`Operation::refusing`] refuses the refusal, and as
    /// [`with`](Self::with) refuses a problem an operation names.
    pub fn refusing_on(
        mut self,
        code: &str,
        status: u16,
        routes: impl Fn(&PathTemplate) -> bool,
    ) -> Result<Self, Error> {
        for mut operation in std::mem::take(&mut self.operations) {
            if operation.path.as_ref().is_some_and(&routes) {
                operation = operation.refusing(code, status)?;
            }
            self.refused(&operation)?;
            self.operations.push(operation);
        }
        Ok(self)
    }

    /// The contract, with `operation` and the types it names, each held to
    /// the formats the contract knows where `formats` says so: an operation
    /// the application describes is, and one read from a document is not.
    pub(crate) fn adding(self, operation: Operation, formats: Formats) -> Result<Self, Error> {
        let mut contract = self.taking(&operation.types, formats)?;
        contract.hold(operation)?;
        Ok(contract)
    }

    /// Takes `operation`, whose types the contract holds already, as
    /// [`with`](Self::with) takes one, and is as it was where it refuses
    /// it.
    pub(crate) fn hold(&mut self, operation: Operation) -> Result<(), Error> {
        let path = self.check(&operation)?;
        for name in operation.body.iter().chain(operation.answers_named()) {
            self.shaped(name)?;
        }
        self.operations.push(Operation {
            types: Types::default(),
            path: Some(path),
            untold: false,
            // Only a body is checked, so an operation that reads none is
            // kept as one that checks none, and is read back as it is.
            checked: operation.checked && operation.body.is_some(),
            rules: if operation.body.is_some() {
                operation.rules
            } else {
                Vec::new()
            },
            ..operation
        });
        Ok(())
    }

    /// Refuses the type `name` where it is not an object or one of a few.
    fn shaped(&self, name: &str) -> Result<(), Error> {
        if self.objects.contains(name) {
            Ok(())
        } else {
            Err(Error::new(Kind::Shape, name))
        }
    }

    /// Holds `model`, the types' own, and finds which of them are objects.
    fn modelled(&mut self, model: Option<Model>) {
        let objects = model.as_ref().map(|model| {
            counted(
                self.types
                    .iter()
                    .map(|(name, schema)| length(name, schema))
                    .fold(0, usize::saturating_add),
            );
            let named = named_objects(model).into_iter();
            named.map(str::to_owned).collect()
        });
        self.objects = objects.unwrap_or_default();
        self.model = model;
    }

    /// The contract, whose application sends the webhook `delivery`, with
    /// the types it carries.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Name`] where its name holds no word,
    /// [`Kind::Repeated`] where the contract has one of its name already,
    /// and as [`with`](Self::with) refuses the type of a body.
    pub fn sending(self, mut delivery: Delivery) -> Result<Self, Error> {
        let types = std::mem::take(&mut delivery.types);
        let mut contract = self.taking(&types, Formats::Known)?;
        contract.send(delivery)?;
        Ok(contract)
    }

    /// Takes `delivery`, whose types the contract holds already, as
    /// [`sending`](Self::sending) takes one, and is as it was where it
    /// refuses it.
    pub(crate) fn send(&mut self, delivery: Delivery) -> Result<(), Error> {
        if folded(&delivery.name).is_empty() {
            return Err(Error::new(Kind::Name, &delivery.name));
        }
        if self
            .deliveries
            .iter()
            .any(|other| other.name == delivery.name)
        {
            return Err(Error::new(Kind::Repeated, &delivery.name));
        }
        self.shaped(&delivery.body)?;
        self.deliveries.push(delivery);
        Ok(())
    }

    /// Each webhook the application sends, in the order they were added.
    #[must_use]
    pub fn deliveries(&self) -> &[Delivery] {
        &self.deliveries
    }

    /// Each operation, in the order they were added.
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }

    /// Each type, by its name and its schema, in the order of the names.
    pub fn types(&self) -> impl Iterator<Item = (&str, &str)> {
        self.types
            .iter()
            .map(|(name, schema)| (name.as_str(), schema.as_str()))
    }

    /// The model of every type, as `lunarlight-schema` reads it: none where
    /// the contract names no type.
    #[must_use]
    pub const fn model(&self) -> Option<&Model> {
        self.model.as_ref()
    }

    /// The contract, with each type of `types` that it does not hold, and
    /// its model read again where one is new. A type it takes is held to
    /// the formats the contract knows where `formats` says so.
    pub(crate) fn taking(self, types: &Types, formats: Formats) -> Result<Self, Error> {
        match types.doubled() {
            Some(name) => Err(Error::new(Kind::Conflict, name)),
            None => self.naming(types.each(), formats),
        }
    }

    /// The contract, with each of `types`, by its name and its schema, as
    /// [`taking`](Self::taking) says.
    ///
    /// # Errors
    ///
    /// Beside those, [`Kind::TooLarge`] at the first type that makes them
    /// longer together than the contract's limits take, before it is read.
    pub(crate) fn naming<'t>(
        mut self,
        types: impl Iterator<Item = (&'t str, &'t str)>,
        formats: Formats,
    ) -> Result<Self, Error> {
        let most = self.limits.most_types();
        let mut long = self.types.iter().fold(0, |long: usize, (name, schema)| {
            long.saturating_add(length(name, schema))
        });
        let mut new: BTreeMap<&str, &str> = BTreeMap::new();
        for (name, schema) in types {
            let held = match new.get(name) {
                Some(held) => Some(*held),
                None => self.schema_of(name),
            };
            match held {
                Some(held) if held != schema => return Err(Error::new(Kind::Conflict, name)),
                Some(_) => {}
                None => {
                    long = long.saturating_add(length(name, schema));
                    if long > most {
                        return Err(Error::new(Kind::TooLarge, ""));
                    }
                    taken(name, schema)?;
                    formats.hold(name, schema).map_err(Error::unknown)?;
                    new.insert(name, schema);
                }
            }
        }
        if !new.is_empty() {
            let new = new.into_iter();
            self.types
                .extend(new.map(|(name, schema)| (name.to_owned(), schema.to_owned())));
            self.types.sort_by(|one, other| one.0.cmp(&other.0));
            let read = model(&self.types, self.limits)?;
            self.modelled(Some(read));
        }
        Ok(self)
    }

    /// The schema of the type `name`, where the contract holds it, found by
    /// the order its types are kept in.
    fn schema_of(&self, name: &str) -> Option<&str> {
        let at = self
            .types
            .binary_search_by(|(held, _)| held.as_str().cmp(name))
            .ok()?;
        self.types.get(at).map(|(_, schema)| schema.as_str())
    }

    /// The contract without each type `gone` names: one that none of its
    /// operations, none of its webhooks and none of its other types names. Its model is read
    /// again where a type is gone, and is none where no type is left.
    pub(crate) fn without(mut self, gone: &BTreeSet<String>) -> Self {
        let held = self.types.len();
        self.types.retain(|(name, _)| !gone.contains(name));
        if self.types.len() != held {
            let read = if self.types.is_empty() {
                None
            } else {
                model(&self.types, self.limits).ok()
            };
            self.modelled(read);
        }
        self
    }

    /// Refuses `operation` where its names, its template or its status are
    /// not ones the contract takes beside the operations it holds, and
    /// answers its template as `lunarlight-http` reads it.
    fn check(&self, operation: &Operation) -> Result<PathTemplate, Error> {
        let name = &operation.name;
        let called = folded(name);
        if called.is_empty() || called == CONSTRUCTOR {
            return Err(Error::new(Kind::Name, name));
        }
        if self
            .operations
            .iter()
            .any(|other| folded(&other.name) == called)
        {
            return Err(Error::new(Kind::Repeated, name));
        }
        // A path of `OpenAPI`'s has no parameter that takes the rest of it.
        let template = PathTemplate::new(&operation.template)
            .ok()
            .filter(|template| template.rest().is_none())
            .ok_or_else(|| Error::new(Kind::Template, &operation.template))?;
        let routed = shape(&template);
        if self
            .operations
            .iter()
            .any(|other| other.method == operation.method && other.route() == routed)
        {
            let at = format!("{} {}", operation.method.as_str(), operation.template);
            return Err(Error::new(Kind::Repeated, &at));
        }
        // `OpenAPI` holds each path once, and two templates of one route
        // under other names are two paths no reader tells apart.
        if self
            .operations
            .iter()
            .any(|other| other.route() == routed && other.template != operation.template)
        {
            return Err(Error::new(Kind::Parameter, &operation.template));
        }
        let successes = &operation.successes;
        if successes
            .iter()
            .any(|success| !(200..=299).contains(&success.status))
        {
            return Err(Error::new(Kind::Status, name));
        }
        // A client takes a stream or a file on any success, so it has no
        // other answer to tell one from.
        let alone = successes.iter().any(|success| success.form != Form::Json);
        let mut declined = operation.declined.iter();
        if declined.any(|declined| alone || !(400..=499).contains(&declined.status)) {
            return Err(Error::new(Kind::Status, name));
        }
        let unread = matches!(operation.method, Method::Get | Method::Head | Method::Trace);
        let unanswered = |status| operation.method == Method::Head || matches!(status, 204 | 205);
        if (unread && operation.body.is_some())
            || (operation.method == Method::Head && !operation.declined.is_empty())
            || successes
                .iter()
                .any(|success| unanswered(success.status) && success.carries())
        {
            return Err(Error::new(Kind::Body, name));
        }
        let mut files = successes.iter().filter_map(Success::content_type);
        if let Some(media) = files.find(|media| !filed(media)) {
            return Err(Error::new(Kind::Media, media));
        }
        self.refused(operation)?;
        rule_kinds(operation.rules.iter().map(String::as_str))?;
        // The function of an operation asked with a key takes it by a name
        // of its own.
        let key = operation.keyed.map(|_| folded(NAME));
        let mut seen: Vec<String> = key.into_iter().collect();
        let names = template
            .parameters()
            .chain(operation.query.iter().map(|query| query.name.as_str()));
        for parameter in names {
            let called = folded(parameter);
            if called.is_empty() {
                return Err(Error::new(Kind::Name, parameter));
            }
            if called == BODY || seen.contains(&called) {
                return Err(Error::new(Kind::Parameter, parameter));
            }
            seen.push(called);
        }
        Ok(template)
    }
}

impl Contract {
    /// Refuses `operation` where a problem it names is not one each client
    /// can tell apart beside those the contract names: its status is not an
    /// error's, its code holds no word, or its code is written as another's
    /// is, or named with another status.
    pub(crate) fn refused(&self, operation: &Operation) -> Result<(), Error> {
        let named = self
            .operations
            .iter()
            .flat_map(|other| &other.refusals)
            .chain(&operation.refusals);
        for refusal in &operation.refusals {
            if !(400..=599).contains(&refusal.status) {
                return Err(Error::new(Kind::Status, &operation.name));
            }
            let called = folded(&refusal.code);
            if called.is_empty() {
                return Err(Error::new(Kind::Name, &refusal.code));
            }
            let clashes = |other: &&Refusal| {
                folded(&other.code) == called
                    && (other.code != refusal.code || other.status != refusal.status)
            };
            if named.clone().any(|other| clashes(&other)) {
                return Err(Error::new(Kind::Conflict, &refusal.code));
            }
        }
        Ok(())
    }
}

/// Refuses the type `name` of `schema` where its schema names what is not a
/// type of the contract.
fn taken(name: &str, schema: &str) -> Result<(), Error> {
    counted(length(name, schema));
    let document = parse(schema, &Options::new()).map_err(|_| Error::new(Kind::Schema, name))?;
    // A `$ref` is resolved against the one document every type is read
    // from, and an `$id` would make a base of its own, so each names a type
    // of the contract by its place in `$defs`, which `OpenAPI` names by its
    // place in its components.
    let elsewhere = identifiers(document.root())
        .iter()
        .any(|node| match node.name() {
            "$ref" => node.as_str().is_some_and(|to| !to.starts_with(DEFS)),
            _ => node.as_str().is_some(),
        });
    if elsewhere {
        return Err(Error::new(Kind::Reference, name));
    }
    Ok(())
}

/// How many bytes the type `name` of `schema` is of all that a contract
/// takes.
pub(crate) const fn length(name: &str, schema: &str) -> usize {
    name.len().saturating_add(schema.len())
}

/// Counts `bytes` of types read, each time they are, for the test that holds
/// what a document costs to what it is allowed.
#[cfg(test)]
fn counted(bytes: usize) {
    READ.with(|read| read.set(read.get().saturating_add(bytes)));
}

/// Counts nothing: no one asks but a test.
#[cfg(not(test))]
const fn counted(_: usize) {}

#[cfg(test)]
thread_local! {
    /// How many bytes of types this thread read.
    static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many bytes of types were read on this thread since this was asked last.
#[cfg(test)]
pub(crate) fn read_since() -> usize {
    READ.with(std::cell::Cell::take)
}

/// The model of `types`, each under its name in the `$defs` of one
/// document, read within `limits`.
fn model(types: &[(String, String)], limits: Limits) -> Result<Model, Error> {
    let members = types
        .iter()
        .map(|(name, schema)| (name.as_str(), New::Raw(schema)))
        .collect();
    let text = New::Object(vec![("$defs", New::Object(members))]).compact();
    counted(text.len());
    Schema::read_all("", &[("", &text)], limits.model(text.len()))
        .and_then(|schema| schema.model())
        .map_err(|error| {
            // The types together pass a bound, which is no fault of the one
            // that was read as they did: left out, the next would pass it.
            let all = matches!(
                error.reason(),
                lunarlight_schema::Kind::TooMuch { .. }
                    | lunarlight_schema::Kind::TooLarge {
                        what: Bound::Schemas,
                        ..
                    }
            );
            if all {
                return Error::new(Kind::TooLarge, "");
            }
            Error::schema(&named(error.at()), error)
        })
}

/// Whether `media` is a content type a file is answered with: a type and
/// a subtype, each a token, so that it is sent as `accept` as it is
/// written, and neither JSON, `application/json` or one of the suffix
/// `+json`, nor a stream of events, which an operation answers in a form
/// of its own and a reader of its document would read so.
fn filed(media: &str) -> bool {
    let halves = media.split_once('/');
    halves.is_some_and(|(kind, sub)| token(kind) && token(sub))
        && !is_json(media)
        && media != EVENTS
}

/// The name of the type a place in the document of every type is within,
/// `Note` of `/$defs/Note/properties/text`, or the place itself where it is
/// within none.
fn named(at: &str) -> String {
    at.strip_prefix("/$defs/")
        .map_or(at, |rest| rest.split('/').next().unwrap_or(rest))
        .to_owned()
}

#[cfg(test)]
mod tests;
