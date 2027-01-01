//! The contract as an `OpenAPI` document of 3.1 or 3.2, and read back
//! from one.
//!
//! The document is one any tool of its version reads, and says no more
//! than the contract does:
//!
//! - `openapi`, `info` (its title and version) and `jsonSchemaDialect`,
//!   JSON Schema 2020-12, which every schema is written in;
//! - `security`, where the contract has a credential: the one scheme every
//!   operation requires, `credential`;
//! - `paths`: each template, and under it each operation by its method,
//!   with its `operationId` (its name in camel case), its `description`,
//!   `deprecated` where it is going, and beside it `x-retirement`, since
//!   when, until when and what follows it,
//!   `security` of none where it is public,
//!   its `parameters`, those of its path and of its query, each a string,
//!   and the header `Idempotency-Key` where it is asked with one,
//!   its `requestBody` of `application/json`, and its `responses`: each
//!   status it answers on success, with a body of `application/json`, a
//!   stream of `text/event-stream` whose schema is each event's data in
//!   3.1 and whose `itemSchema` is each event in 3.2, a
//!   file of its content type, or of `application/octet-stream` where it
//!   is of any, `x-streamed` where a client streams it, or none, each
//!   status of a problem it names, whose member `code` is one of theirs,
//!   each status it is refused on for its key, whose member `kind` is one
//!   of Moth's for it or any other,
//!   each status it declines a request on with an answer, whose body of
//!   `application/json` names its type beside the problem of that status,
//!   `422` where its body is checked, a problem that names each place the
//!   body is off its type in `errors`, with the kind of each rule it is held
//!   to beside its type, and `default`, an RFC 9457 problem
//!   of `application/problem+json`, which Moth answers every error with. A
//!   body or an answer of `application/json` names its type by a `$ref`,
//!   and one that is a list is an `array` whose `items` name it;
//! - `webhooks`, where the application sends any: each under its name, a
//!   `post` whose `requestBody` names the type a subscriber is sent;
//! - `components.schemas`: each type under its name, its schema as it was
//!   written, but each `$ref` to `#/$defs/Name` made one to
//!   `#/components/schemas/Name`; and `components.securitySchemes`, the
//!   credential: a key of `apiKey` in its header, or a token of `http` and
//!   `bearer`.
//!
//! Servers, other headers, examples, callbacks and links are not written: the
//! contract holds none of them. A document is read back
//! by the same parts, so the contract last released is kept as the
//! document it was published as, and compared with the one an application
//! builds.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_codegen::Casing;
use lunarlight_http::{Keyed, PathTemplate};
use lunarlight_json::{
    Document, Indent, Limits as Bounds, LineEnd, New, Node, Options, Pointer, Value, parse,
    parse_unique,
};
use lunarlight_typed::refs::{moved, tree};
use lunarlight_typed::{DEFS, Types};

use crate::carrier::Carrier;
use crate::contract::Contract;
use crate::error::{Error, Kind};
use crate::format::Formats;
use crate::keyed::{self, HEADER};
use crate::limits::Limits;
use crate::media::{EVENTS, FILE, JSON, STREAMED, is_json};
use crate::operation::{Carried, Form, Held, Method, Operation, Query, Success};
use crate::retirement::{self, RETIREMENT};

mod events;
mod problems;
mod rules;
mod version;
mod webhooks;

pub(crate) use events::{DATA, ITEM, data};
use problems::{checks, coded, codes, error, invalid, members, or_answer, problem};
pub(crate) use rules::{opened, ruled_by};
pub use version::Version;
pub(crate) use webhooks::{POST, WEBHOOKS};

/// The dialect every schema is written in.
const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Where the document names a type: its components' schemas.
const COMPONENTS: &str = "#/components/schemas/";

/// The name of the one scheme of security a document writes, the
/// contract's credential.
const SCHEME: &str = "credential";

/// The member of a problem that names its code.
const CODE: &str = "code";

/// The status a body that is off its type is answered with, as the key of
/// its response.
const INVALID: &str = "422";

/// The same status as a number, which orders it among the statuses of the
/// problems an operation names.
pub(crate) const UNPROCESSABLE: u16 = 422;

impl Contract {
    /// The contract as an `OpenAPI` 3.1 document, titled `title` at
    /// `version`, laid out over lines with two spaces for each level.
    ///
    /// The paths are in the order their first operation was added, and
    /// each operation under its path in the order it was added. What 3.1
    /// has no word for is left out, and [`unsaid`](Self::unsaid) lists it;
    /// [`openapi_in`](Self::openapi_in) writes a document of 3.2.
    #[must_use]
    pub fn openapi(&self, title: &str, version: &str) -> String {
        self.openapi_in(Version::V3_1, title, version)
    }

    /// The contract as a document of the version `written` of `OpenAPI`,
    /// titled `title` at `version`, as [`openapi`](Self::openapi) writes
    /// one of 3.1.
    ///
    /// ```
    /// use lunarlight_contract::{Contract, Version};
    ///
    /// let document = Contract::new().openapi_in(Version::V3_2, "Notes", "1.0.0");
    /// assert!(document.starts_with("{\n  \"openapi\": \"3.2.1\","));
    /// assert_eq!(Contract::read(&document)?, Contract::new());
    /// # Ok::<(), lunarlight_contract::Error>(())
    /// ```
    #[must_use]
    pub fn openapi_in(&self, written: Version, title: &str, version: &str) -> String {
        let options = Options::new();
        let documents: Vec<(&str, Document<'_>)> = self
            .types
            .iter()
            .filter_map(|(name, schema)| {
                parse(schema, &options)
                    .ok()
                    .map(|document| (name.as_str(), document))
            })
            .collect();
        let moved: Vec<BTreeMap<usize, String>> = documents
            .iter()
            .map(|(_, document)| moving(document.root(), DEFS, COMPONENTS))
            .collect();
        let schemas = documents
            .iter()
            .zip(&moved)
            .map(|((name, document), moved)| (*name, tree(document.root(), moved)))
            .collect();
        let mut paths: Vec<(&str, Vec<&Operation>)> = Vec::new();
        for operation in &self.operations {
            match paths
                .iter_mut()
                .find(|(template, _)| *template == operation.template)
            {
                Some((_, operations)) => operations.push(operation),
                None => paths.push((&operation.template, vec![operation])),
            }
        }
        let ids: Vec<Vec<String>> = paths
            .iter()
            .map(|(_, operations)| {
                operations
                    .iter()
                    .map(|operation| Casing::Camel.of(&operation.name))
                    .collect()
            })
            .collect();
        let placed: Vec<Vec<Refs<'_>>> = paths
            .iter()
            .map(|(_, operations)| operations.iter().map(|operation| refs(operation)).collect())
            .collect();
        let paths = paths
            .iter()
            .zip(&ids)
            .zip(&placed)
            .map(|(((template, operations), ids), refs)| {
                let methods = operations
                    .iter()
                    .zip(ids)
                    .zip(refs)
                    .map(|((operation, id), refs)| {
                        (
                            operation.method.key(),
                            operated(operation, id, refs, written),
                        )
                    })
                    .collect();
                (*template, New::Object(methods))
            })
            .collect();
        let bodies: Vec<String> = self
            .deliveries
            .iter()
            .map(|delivery| place(&delivery.body))
            .collect();
        let mut members = vec![
            ("openapi", New::String(written.as_str())),
            (
                "info",
                New::Object(vec![
                    ("title", New::String(title)),
                    ("version", New::String(version)),
                ]),
            ),
            ("jsonSchemaDialect", New::String(DIALECT)),
        ];
        let mut components = vec![("schemas", New::Object(schemas))];
        if let Some(carrier) = &self.carrier {
            members.push(("security", New::Array(vec![required()])));
            components.push((
                "securitySchemes",
                New::Object(vec![(SCHEME, scheme(carrier))]),
            ));
        }
        members.push(("paths", New::Object(paths)));
        let sent = self.deliveries.iter().zip(&bodies);
        let sent: Vec<(&str, New<'_>)> = sent
            .map(|(delivery, place)| (delivery.name(), webhooks::written(delivery, place)))
            .collect();
        if !sent.is_empty() {
            members.push((WEBHOOKS, New::Object(sent)));
        }
        members.push(("components", New::Object(components)));
        New::Object(members).indented(Indent::default(), LineEnd::Lf)
    }

    /// The contract an `OpenAPI` document written by
    /// [`openapi`](Self::openapi) holds: its operations, in the order of
    /// their paths and of their methods under each, and its types. A body or
    /// an answer whose type is written in place has a type named after the
    /// operation, `ShowNoteBody` or `ShowNoteAnswer`, and after its status
    /// too where the operation answers on several, `ShowNoteAnswer202`, and
    /// each client names
    /// an option of it that is an object of one member after that member
    /// too, `ShowNoteAnswerFontSize`. A schema that says `type` of `array`
    /// and `items`, and no more, is a list, and its `items` the type of
    /// each item, named so where it is written in place. What the document
    /// or an operation holds beside the parts written is passed over.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::TooLarge`] where the document is longer
    /// than a megabyte; [`Kind::Unread`] where it is not
    /// JSON with each key once, is not of `OpenAPI` 3.1 or 3.2, has a path that
    /// holds more than its operations, or an operation in other parts than
    /// the ones written: an `x-retirement` that says no retirement, a body
    /// or an answer of another media type, a parameter of a cookie or of a
    /// header but one `Idempotency-Key`, a
    /// response of a status that is not a success, or none that is, or of
    /// an error's status but neither of a problem that names its codes, nor
    /// of one that names its kinds where the operation is asked with a key,
    /// nor the `422` of a body that is checked; a webhook that is not a `post`
    /// whose body is JSON of a component; or a
    /// requirement of security of another scheme than the one the document
    /// requires, of scopes, or of several schemes, or a scheme that is not a
    /// key in a header or a bearer token. The credential, the operations and
    /// the types read are then taken as [`Contract::guarded_by`] and
    /// [`Contract::with`] take them, and each webhook as
    /// [`Contract::sending`] takes one, with their errors, but for
    /// [`Kind::Format`]: a document another wrote names the formats it
    /// will, and each is kept as it is written.
    pub fn read(openapi: &str) -> Result<Self, Error> {
        Self::read_within(openapi, Limits::new())
    }

    /// The contract a document holds, as [`read`](Self::read) reads one,
    /// within `limits` in place of the default ones: of them, the length of
    /// the document, and the schemas and the work of its types, as the
    /// others are of another writer's document. The contract keeps them, as
    /// [`within`](Self::within) has it.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), each bound the one of `limits`.
    pub fn read_within(openapi: &str, limits: Limits) -> Result<Self, Error> {
        let document = opened_within(openapi, limits)?;
        let root = document.root();
        let version = root
            .get("openapi".into())
            .and_then(|node| node.as_str())
            .and_then(Version::read)
            .ok_or_else(|| Error::new(Kind::Unread, "/openapi"))?;
        let mut types = Types::default();
        if let Some(schemas) = root
            .get("components".into())
            .and_then(|components| components.get("schemas".into()))
        {
            for schema in object(schemas)? {
                let moved = moving(schema, COMPONENTS, DEFS);
                types.insert(schema.name(), &tree(schema, &moved).compact());
            }
        }
        let mut contract = Self::new().within(limits).taking(&types, Formats::Any)?;
        let guarded = guarded(root)?;
        if let Some((_, carrier)) = &guarded {
            contract = contract.guarded_by(carrier.clone())?;
        }
        let scheme = guarded.as_ref().map(|(scheme, _)| *scheme);
        if let Some(paths) = root.get("paths".into()) {
            for path in object(paths)? {
                for item in object(path)? {
                    let method = Method::ALL
                        .into_iter()
                        .find(|method| method.key() == item.name())
                        .ok_or_else(|| unread(item))?;
                    let mut operation = operation(method, path.name(), item, version)?;
                    if let Some(security) = item.get("security".into()) {
                        match requirement(security)? {
                            None => operation = operation.public(),
                            Some(named) if Some(named) == scheme => {}
                            Some(_) => return Err(unread(security)),
                        }
                    }
                    contract = contract.adding(operation, Formats::Any)?;
                }
            }
        }
        for delivery in webhooks::read(root)? {
            contract.send(delivery)?;
        }
        Ok(contract)
    }
}

/// The document `openapi` is, where it is no longer than `limits` say and
/// JSON with each key once.
pub(crate) fn opened_within(openapi: &str, limits: Limits) -> Result<Document<'_>, Error> {
    let most = limits.most_bytes();
    if openapi.len() > most {
        return Err(Error::new(Kind::TooLarge, ""));
    }
    let options = Options::new().limits(Bounds::new().bytes(most));
    parse_unique(openapi, &options).map_err(|_| Error::new(Kind::Unread, ""))
}

/// The places a type is named in an operation's document, written once
/// for the operation's tree to borrow.
struct Refs<'a> {
    body: Option<String>,
    /// Each status of success, the place of the type answered on it, and
    /// how it is answered.
    successes: Vec<(String, Option<String>, &'a Success)>,
    /// Each status of an error the document names, with the problems it is
    /// one of, and the place of the type of the answer it declines with.
    refused: Vec<(String, Option<Refused<'a>>, Option<String>)>,
    /// What says when the operation goes, where it is going.
    retirement: Option<Vec<(&'static str, String)>>,
}

/// The problems an operation answers with on one status.
#[derive(Default)]
struct Refused<'a> {
    /// The code of each it names.
    codes: Vec<&'a str>,
    /// The kind of each it is refused with for its key.
    kinds: &'static [&'static str],
}

/// The places `operation`'s types are named at in the document.
fn refs(operation: &Operation) -> Refs<'_> {
    let mut problems: BTreeMap<u16, Vec<&str>> = BTreeMap::new();
    for refusal in &operation.refusals {
        problems
            .entry(refusal.status)
            .or_default()
            .push(&refusal.code);
    }
    // The answer to a checked body, and to a key that is refused, is one
    // response with the problems the operation names on its status, and one
    // of no code where it names none there.
    let checked = operation.checked.then_some(UNPROCESSABLE);
    for status in checked.into_iter().chain(keyed::statuses(operation.keyed)) {
        problems.entry(status).or_default();
    }
    let mut declined: BTreeMap<u16, String> = operation
        .declined
        .iter()
        .map(|declined| (declined.status, place(&declined.answer)))
        .collect();
    let statuses: BTreeSet<u16> = problems.keys().chain(declined.keys()).copied().collect();
    let refused = statuses
        .into_iter()
        .map(|status| {
            let kinds = keyed::kinds(operation.keyed, status);
            let problem = problems.remove(&status);
            let problem = problem.map(|codes| Refused { codes, kinds });
            (status.to_string(), problem, declined.remove(&status))
        })
        .collect();
    Refs {
        refused,
        retirement: operation.retirement().map(retirement::members),
        body: operation.body.as_deref().map(place),
        successes: operation
            .successes
            .iter()
            .map(|success| {
                (
                    success.status.to_string(),
                    success.answer.as_deref().map(place),
                    success,
                )
            })
            .collect(),
    }
}

/// The place of the type `name` in the document: its component, by its
/// name as a pointer writes a token, a `/` in it as `~1` and a `~` as `~0`.
fn place(name: &str) -> String {
    let token = Pointer::root().child(name);
    format!("{}{token}", COMPONENTS.trim_end_matches('/'))
}

/// The type the place `place` in the document names: the name of a
/// component, read as a pointer's token.
fn component(place: &str) -> Option<String> {
    let token = place.strip_prefix(COMPONENTS)?;
    let pointer = Pointer::parse(&format!("/{token}")).ok()?;
    let mut tokens = pointer.tokens();
    let name = tokens.next()?.to_owned();
    tokens.next().is_none().then_some(name)
}

/// `operation`, named `id`, as the object of a path's method in a document
/// of `version`.
fn operated<'a>(
    operation: &'a Operation,
    id: &'a str,
    refs: &'a Refs<'a>,
    version: Version,
) -> New<'a> {
    let mut members = vec![("operationId", New::String(id))];
    if let Some(doc) = &operation.doc {
        members.push(("description", New::String(doc)));
    }
    if let Some(going) = &refs.retirement {
        members.extend(retirement::written(going));
    }
    if operation.public {
        members.push(("security", New::Array(Vec::new())));
    }
    let mut parameters: Vec<New<'a>> = operation
        .path
        .iter()
        .flat_map(PathTemplate::parameters)
        .map(|name| parameter(name, "path", true, false))
        .collect();
    parameters.extend(
        operation
            .query
            .iter()
            .map(|query| parameter(&query.name, "query", query.required, query.repeated)),
    );
    let keyed = operation.keyed.map(|keyed| keyed == Keyed::Required);
    parameters.extend(keyed.map(|required| parameter(HEADER, "header", required, false)));
    if !parameters.is_empty() {
        members.push(("parameters", New::Array(parameters)));
    }
    if let Some(body) = &refs.body {
        members.push((
            "requestBody",
            New::Object(vec![
                ("required", New::Bool(true)),
                (
                    "content",
                    content(JSON, carrying(body, operation.body_carried.is_list())),
                ),
            ]),
        ));
    }
    let mut responses: Vec<(&str, New<'a>)> = refs
        .successes
        .iter()
        .map(|(status, answer, success)| {
            let answer = match (answer, success.form) {
                (_, Form::File(held)) => {
                    let mut media = Vec::new();
                    if held == Held::Stream {
                        media.push((STREAMED, New::Bool(true)));
                    }
                    // A file of any content type is the bytes of anything.
                    let of = success.content_type().unwrap_or(FILE);
                    New::Object(vec![
                        ("description", New::String("The file.")),
                        ("content", New::Object(vec![(of, New::Object(media))])),
                    ])
                }
                (Some(answer), form) => {
                    let content = if form == Form::Events {
                        New::Object(vec![(EVENTS, events::written(answer, version))])
                    } else {
                        content(JSON, carrying(answer, success.listed))
                    };
                    New::Object(vec![
                        ("description", New::String("The answer.")),
                        ("content", content),
                    ])
                }
                (None, _) => New::Object(vec![("description", New::String("No content."))]),
            };
            (status.as_str(), answer)
        })
        .collect();
    let errors = refs.refused.iter();
    responses.extend(errors.filter_map(|(status, refused, declined)| {
        let problem = refused.as_ref().map(|refused| {
            if operation.checked && status == INVALID {
                invalid(refused, &operation.rules)
            } else {
                problem(refused)
            }
        });
        let answer = match declined {
            Some(place) => Some(or_answer(schema(place), problem)),
            None => problem,
        };
        answer.map(|answer| (status.as_str(), answer))
    }));
    responses.push(("default", problem(&Refused::default())));
    members.push(("responses", New::Object(responses)));
    New::Object(members)
}

/// A parameter of a string, `name`, in the path, the query or a header.
///
/// A `repeated` one is a list of strings, each written as a pair of its
/// own, as the `form` style `OpenAPI` writes a query in by default does.
fn parameter<'a>(name: &'a str, place: &'a str, required: bool, repeated: bool) -> New<'a> {
    let string = New::Object(vec![("type", New::String("string"))]);
    let schema = if repeated {
        New::Object(vec![("type", New::String("array")), ("items", string)])
    } else {
        string
    };
    New::Object(vec![
        ("name", New::String(name)),
        ("in", New::String(place)),
        ("required", New::Bool(required)),
        ("schema", schema),
    ])
}

/// What a document or an operation requires: the contract's credential.
fn required() -> New<'static> {
    New::Object(vec![(SCHEME, New::Array(Vec::new()))])
}

/// The scheme of security `carrier` says a credential is sent by: a key
/// of `apiKey` in its header, or a token of `http` and `bearer`.
fn scheme(carrier: &Carrier) -> New<'_> {
    if carrier.is_bearer() {
        New::Object(vec![
            ("type", New::String("http")),
            ("scheme", New::String("bearer")),
        ])
    } else {
        New::Object(vec![
            ("type", New::String("apiKey")),
            ("in", New::String("header")),
            ("name", New::String(carrier.header_name())),
        ])
    }
}

/// A body of `media`, of `schema`.
fn content<'a>(media: &'a str, schema: New<'a>) -> New<'a> {
    New::Object(vec![(media, New::Object(vec![("schema", schema)]))])
}

/// The schema that names the type at `place`.
fn schema(place: &str) -> New<'_> {
    New::Object(vec![("$ref", New::String(place))])
}

/// The schema of a body or an answer of the type at `place`: the type, or
/// where it is `listed`, a list whose items are each of it.
fn carrying(place: &str, listed: bool) -> New<'_> {
    let one = schema(place);
    if listed {
        New::Object(vec![("type", New::String("array")), ("items", one)])
    } else {
        one
    }
}

/// Each `$ref` of the schema `node` that starts with `from`, by where it
/// starts, starting with `to` instead.
fn moving(node: Node<'_>, from: &str, to: &str) -> BTreeMap<usize, String> {
    moved(node, |place| {
        place.strip_prefix(from).map(|rest| format!("{to}{rest}"))
    })
}

/// The members of `node`, which is an object.
fn object(node: Node<'_>) -> Result<Vec<Node<'_>>, Error> {
    match node.value() {
        Value::Object(object) => Ok(object.members().collect()),
        _ => Err(unread(node)),
    }
}

/// `node`, which is not as an operation is written.
pub(crate) fn unread(node: Node<'_>) -> Error {
    Error::new(Kind::Unread, &node.pointer().to_string())
}

/// Each parameter of the query that `item` writes, and whether each request
/// names an `Idempotency-Key`, where it writes that header. One of its path
/// is its template's own, and one of anything else is not as an operation
/// is written.
fn queries(item: Node<'_>) -> Result<(Vec<Query>, Option<Keyed>), Error> {
    let (mut queries, mut keyed) = (Vec::new(), None);
    let Some(parameters) = item.get("parameters".into()) else {
        return Ok((queries, keyed));
    };
    let Value::Array(array) = parameters.value() else {
        return Err(unread(parameters));
    };
    for parameter in array.items() {
        let field = |key: &str| parameter.get(key.into()).map(|node| node.value());
        let required = matches!(field("required"), Some(Value::Bool(true)));
        match (field("name"), field("in")) {
            (Some(Value::String(_)), Some(Value::String("path"))) if required => {}
            (Some(Value::String(name)), Some(Value::String("query"))) => {
                let repeated = list(parameter)?;
                queries.push(Query {
                    name: name.to_owned(),
                    required,
                    repeated,
                });
            }
            (Some(Value::String(HEADER)), Some(Value::String("header"))) if keyed.is_none() => {
                keyed = Some(keyed::asked(required));
            }
            _ => return Err(unread(parameter)),
        }
    }
    Ok((queries, keyed))
}

/// The operation of `method` on `template` that `item` writes in a
/// document of `version`.
fn operation(
    method: Method,
    template: &str,
    item: Node<'_>,
    version: Version,
) -> Result<Operation, Error> {
    let text = |key: &str| item.get(key.into()).and_then(|node| node.as_str());
    let name = text("operationId").ok_or_else(|| unread(item))?;
    let mut operation = Operation::new(method, name, template);
    operation.doc = text("description").map(str::to_owned);
    if let Some(going) = item.get(RETIREMENT.into()) {
        operation.retirement = Some(retirement::read(going).ok_or_else(|| unread(going))?);
    }
    (operation.query, operation.keyed) = queries(item)?;
    if let Some(body) = item.get("requestBody".into()) {
        let (named, listed, media) = carried(
            body,
            true,
            &mut operation.types,
            &format!("{name} body"),
            version,
        )?;
        if media.name() != JSON {
            return Err(unread(media));
        }
        operation.body = Some(named);
        operation.body_carried = Carried::of(listed);
    }
    let responses = item.get("responses".into()).ok_or_else(|| unread(item))?;
    let (mut operation, successes) = refusing(operation, responses, version)?;
    if successes.is_empty() {
        return Err(unread(responses));
    }
    let several = successes.len() > 1;
    for response in successes {
        let status = response
            .name()
            .parse::<u16>()
            .ok()
            .filter(|status| (200..=299).contains(status))
            .ok_or_else(|| unread(response))?;
        let success = if let Some((held, media)) = file(response)? {
            if several {
                return Err(unread(response));
            }
            Success::file(status, held, media)
        } else if response.get("content".into()).is_some() {
            let base = if several {
                format!("{name} answer {status}")
            } else {
                format!("{name} answer")
            };
            let (answer, listed, media) =
                carried(response, false, &mut operation.types, &base, version)?;
            let form = if media.name() == EVENTS {
                Form::Events
            } else {
                Form::Json
            };
            // A stream is its operation's one success, and each event's
            // data one value of its type, so one beside another, or one of
            // lists, is not as a document is written.
            if form == Form::Events && (several || listed) {
                return Err(unread(media));
            }
            Success {
                listed,
                ..Success::new(status, Some(answer), form)
            }
        } else {
            Success::new(status, None, Form::Json)
        };
        operation = operation.succeeding(success);
    }
    Ok(operation)
}

/// `operation`, refusing and declining as each response of an error's status
/// among `responses` says, and the responses of any other status but `default`,
/// which are read as its successes.
fn refusing(
    mut operation: Operation,
    responses: Node<'_>,
    version: Version,
) -> Result<(Operation, Vec<Node<'_>>), Error> {
    let mut successes = Vec::new();
    for response in object(responses)? {
        let name = response.name();
        if name == "default" {
            continue;
        }
        let Some(status) = error(name) else {
            successes.push(response);
            continue;
        };
        // JSON of a type, beside a problem or alone, is an answer the
        // operation declines a request with.
        let answer = response
            .get("content".into())
            .and_then(|content| content.get(JSON.into()));
        if let Some(answer) = answer {
            let base = format!("{} answer {status}", operation.name);
            let (named, listed) = typed(answer, &mut operation.types, &base, version)?;
            if listed {
                return Err(unread(answer));
            }
            operation = operation.declining(status, named);
            if members(response).is_none() {
                continue;
            }
        }
        // The places a body is off are read back by the member that
        // holds them, and the codes of the problems it names by theirs.
        // A response of an error's status with neither is no part of a
        // contract, but where it is one a request is refused with for the
        // key the operation is asked with.
        if name == INVALID && checks(response) {
            operation.checked = true;
            operation.rules = members(response)
                .map(ruled_by)
                .into_iter()
                .flatten()
                .filter_map(|kind| kind.as_str().map(str::to_owned))
                .collect();
            if coded(response).is_none() {
                continue;
            }
        }
        let of_its_key = operation.keyed.is_some() && keyed::refuses(members(response));
        if of_its_key && coded(response).is_none() {
            continue;
        }
        for code in codes(response)? {
            operation = operation.refuses(code, status);
        }
    }
    Ok((operation, successes))
}

/// The scheme of security the document `root` requires of each operation,
/// by its name, and how its credential is carried; none where it requires
/// none.
/// A scheme that is not a key of `apiKey` in a header or a token of `http`
/// and `bearer` is not as a document is written.
fn guarded(root: Node<'_>) -> Result<Option<(&str, Carrier)>, Error> {
    let Some(security) = root.get("security".into()) else {
        return Ok(None);
    };
    let Some(name) = requirement(security)? else {
        return Ok(None);
    };
    let scheme = root
        .get("components".into())
        .and_then(|components| components.get("securitySchemes".into()))
        .and_then(|schemes| schemes.get(name.into()))
        .ok_or_else(|| unread(security))?;
    let field = |key: &str| scheme.get(key.into()).and_then(|node| node.as_str());
    let carrier = match (field("type"), field("in"), field("name"), field("scheme")) {
        (Some("apiKey"), Some("header"), Some(header), _) => Carrier::header(header),
        (Some("http"), _, _, Some(bearer)) if bearer.eq_ignore_ascii_case("bearer") => {
            Carrier::bearer()
        }
        _ => return Err(unread(scheme)),
    };
    Ok(Some((name, carrier)))
}

/// The one scheme of security `security` requires, by its name, or none
/// where it is empty; one that requires another number of schemes, or
/// scopes of one, is not as a document is written.
fn requirement(security: Node<'_>) -> Result<Option<&str>, Error> {
    let Value::Array(array) = security.value() else {
        return Err(unread(security));
    };
    let requirements: Vec<Node<'_>> = array.items().collect();
    match requirements.as_slice() {
        [] => Ok(None),
        [one] => match object(*one)?.as_slice() {
            [scheme] if matches!(scheme.value(), Value::Array(scopes) if scopes.items().next().is_none()) => {
                Ok(Some(scheme.name()))
            }
            _ => Err(unread(*one)),
        },
        _ => Err(unread(security)),
    }
}

/// Whether the parameter `parameter` is a list of strings, each written as
/// a pair of its own; one of another style, exploded otherwise, or a list
/// of what is not a string, is not as an operation is written.
fn list(parameter: Node<'_>) -> Result<bool, Error> {
    let field = |key: &str| parameter.get(key.into()).map(|node| node.value());
    let style = matches!(field("style"), None | Some(Value::String("form")));
    let exploded = matches!(field("explode"), None | Some(Value::Bool(true)));
    if !(style && exploded) {
        return Err(unread(parameter));
    }
    let typed = |node: Option<Node<'_>>, ty: &str| {
        node.and_then(|node| node.get("type".into()))
            .and_then(|node| node.as_str())
            == Some(ty)
    };
    let schema = parameter.get("schema".into());
    if !typed(schema, "array") {
        return Ok(false);
    }
    if typed(schema.and_then(|it| it.get("items".into())), "string") {
        Ok(true)
    } else {
        Err(unread(parameter))
    }
}

/// How a client holds the file `response` answers with, and its content
/// type, where its one media type is a file's, which each is but those of
/// JSON, `application/json` and each of the suffix `+json`, and that of a
/// stream of events: streamed where `x-streamed` is `true`,
/// and in memory where nothing else is said of it. Any other content is
/// read as a type's.
fn file(response: Node<'_>) -> Result<Option<(Held, &str)>, Error> {
    let Some(content) = response.get("content".into()) else {
        return Ok(None);
    };
    let members = object(content)?;
    let [media] = members.as_slice() else {
        return Ok(None);
    };
    // JSON, of the suffix `+json` too, and events are of a type.
    let named = media.name().to_ascii_lowercase();
    if is_json(&named) || named == EVENTS {
        return Ok(None);
    }
    let held = match object(*media)?.as_slice() {
        [] => Held::Memory,
        [streamed]
            if streamed.name() == STREAMED && matches!(streamed.value(), Value::Bool(true)) =>
        {
            Held::Stream
        }
        _ => return Err(unread(*media)),
    };
    Ok(Some((held, media.name())))
}

/// The schema of each item of the list `schema` says, where it says one
/// and no more of it: `type` of `array`, and `items`.
fn items<'n>(schema: Node<'n>, members: &[Node<'n>]) -> Option<Node<'n>> {
    let array = schema.get("type".into()).and_then(|kind| kind.as_str()) == Some("array");
    schema
        .get("items".into())
        .filter(|_| array && members.len() == 2)
}

/// The name of the type of the body of `node`, of `application/json` or
/// `text/event-stream`, whether the body is a list of it, and the node of
/// its media type; where `required`, the body must say it is. A type that
/// is a `$ref` to a component is that one, and one written in place is
/// added to `types`, named after `base`.
fn carried<'n>(
    node: Node<'n>,
    required: bool,
    types: &mut Types,
    base: &str,
    version: Version,
) -> Result<(String, bool, Node<'n>), Error> {
    if required
        && !matches!(
            node.get("required".into()).map(|it| it.value()),
            Some(Value::Bool(true))
        )
    {
        return Err(unread(node));
    }
    let content = node.get("content".into()).ok_or_else(|| unread(node))?;
    let only = object(content)?;
    let [json] = only.as_slice() else {
        return Err(unread(content));
    };
    let (name, listed) = typed(*json, types, base, version)?;
    Ok((name, listed, *json))
}

/// The name of the type `json` carries, a media type of a body or an
/// answer, and whether it carries a list of it, as [`carried`] reads one.
fn typed(
    json: Node<'_>,
    types: &mut Types,
    base: &str,
    version: Version,
) -> Result<(String, bool), Error> {
    let schema = match json.name() {
        JSON => json.get("schema".into()),
        EVENTS => events::read(json, version),
        _ => None,
    }
    .ok_or_else(|| unread(json))?;
    let members = object(schema)?;
    let each = items(schema, &members);
    let (schema, members, listed) = match each {
        Some(each) => (each, object(each)?, true),
        None => (schema, members, false),
    };
    if let [reference] = members.as_slice()
        && reference.name() == "$ref"
        && let Some(place) = reference.as_str()
    {
        return component(place)
            .map(|name| (name, listed))
            .ok_or_else(|| unread(json));
    }
    let name = Casing::Pascal.of(base);
    let moved = moving(schema, COMPONENTS, DEFS);
    types.insert(&name, &tree(schema, &moved).compact());
    Ok((name, listed))
}

#[cfg(test)]
mod tests;
