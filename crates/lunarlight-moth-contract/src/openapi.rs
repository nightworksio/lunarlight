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
//!   `security` of none where it is public,
//!   its `parameters`, those of its path and of its query, each a string,
//!   its `requestBody` of `application/json`, and its `responses`: each
//!   status it answers on success, with a body of `application/json`, a
//!   stream of `text/event-stream` whose schema is each event's data in
//!   3.1 and whose `itemSchema` is each event in 3.2, a
//!   file of its content type, or of `application/octet-stream` where it
//!   is of any, `x-streamed` where a client streams it, or none, each
//!   status of a problem it names, whose member `code` is one of theirs,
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
//! Servers, headers, examples, callbacks and links are not written: the
//! contract holds none of them. A document is read back
//! by the same parts, so the contract last released is kept as the
//! document it was published as, and compared with the one an application
//! builds.

use std::collections::BTreeMap;

use lunarlight_codegen::Casing;
use lunarlight_http::PathTemplate;
use lunarlight_json::{
    Document, Indent, LineEnd, New, Node, Options, Pointer, Value, parse, parse_unique,
};

use crate::carrier::Carrier;
use crate::contract::{Contract, DEFS};
use crate::error::{Error, Kind};
use crate::format::Formats;
use crate::media::{EVENTS, FILE, JSON, PROBLEM, STREAMED, is_json};
use crate::moved::{moved, tree};
use crate::operation::{Carried, Form, Held, Method, Operation, Query, Success};
use crate::typed::Types;
use crate::valid::{ERRORS, ERRORS_CUT, POINTER, REASON};

mod events;
mod rules;
mod version;
mod webhooks;

pub(crate) use events::{DATA, ITEM, data};
pub(crate) use rules::ruled_by;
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
    /// use lunarlight_moth_contract::{Contract, Version};
    ///
    /// let document = Contract::new().openapi_in(Version::V3_2, "Notes", "1.0.0");
    /// assert!(document.starts_with("{\n  \"openapi\": \"3.2.1\","));
    /// assert_eq!(Contract::read(&document)?, Contract::new());
    /// # Ok::<(), lunarlight_moth_contract::Error>(())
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
        New::Object(members).indented(Indent::Spaces(2), LineEnd::Lf)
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
    /// [`Error`] of the kind [`Kind::Unread`] where the document is not
    /// JSON with each key once, is not of `OpenAPI` 3.1 or 3.2, has a path that
    /// holds more than its operations, or an operation in other parts than
    /// the ones written: a body or an answer
    /// of another media type, a parameter of a header or a cookie, a
    /// response of a status that is not a success, or none that is, or of
    /// an error's status but neither of a problem that names its codes nor
    /// the `422` of a body that is checked; a webhook that is not a `post`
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
        let document =
            parse_unique(openapi, &Options::new()).map_err(|_| Error::new(Kind::Unread, ""))?;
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
        let mut contract = Self::new().taking(&types, Formats::Any)?;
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

/// The places a type is named in an operation's document, written once
/// for the operation's tree to borrow.
struct Refs<'a> {
    body: Option<String>,
    /// Each status of success, the place of the type answered on it, and
    /// how it is answered.
    successes: Vec<(String, Option<String>, &'a Success)>,
    /// Each status of a problem the operation names, and the codes of
    /// those it answers with on it.
    refused: Vec<(String, Vec<&'a str>)>,
}

/// The places `operation`'s types are named at in the document.
fn refs(operation: &Operation) -> Refs<'_> {
    let mut refused: Vec<(u16, Vec<&str>)> = Vec::new();
    for refusal in &operation.refusals {
        match refused.last_mut() {
            Some((last, codes)) if *last == refusal.status => codes.push(&refusal.code),
            _ => refused.push((refusal.status, vec![&refusal.code])),
        }
    }
    // The answer to a checked body is one response with the problems the
    // operation names on its status, and one of no code where it names
    // none there.
    if operation.checked {
        let at = refused.partition_point(|(status, _)| *status < UNPROCESSABLE);
        if refused.get(at).map(|(status, _)| *status) != Some(UNPROCESSABLE) {
            refused.insert(at, (UNPROCESSABLE, Vec::new()));
        }
    }
    let refused = refused
        .into_iter()
        .map(|(status, codes)| (status.to_string(), codes))
        .collect();
    Refs {
        refused,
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
    responses.extend(refs.refused.iter().map(|(status, codes)| {
        let answer = if operation.checked && status == INVALID {
            invalid(codes, &operation.rules)
        } else {
            problem(codes)
        };
        (status.as_str(), answer)
    }));
    responses.push(("default", problem(&[])));
    members.push(("responses", New::Object(responses)));
    New::Object(members)
}

/// A parameter of a string, `name`, in the path or the query.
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

/// A schema of the type `name` alone.
fn of_type<'a>(name: &'static str) -> New<'a> {
    New::Object(vec![("type", New::String(name))])
}

/// The members of a problem, as RFC 9457 writes them, and `code`, one of
/// `codes`, where it names any.
fn problem_members<'a>(codes: &[&'a str]) -> Vec<(&'static str, New<'a>)> {
    let mut members = vec![
        ("type", of_type("string")),
        ("title", of_type("string")),
        ("status", of_type("integer")),
        ("detail", of_type("string")),
        ("instance", of_type("string")),
    ];
    if !codes.is_empty() {
        let named = codes.iter().copied().map(New::String).collect();
        members.push((CODE, New::Object(vec![("enum", New::Array(named))])));
    }
    members
}

/// A response of `description`, a problem of the members `members`, of
/// which `required` are always there.
fn problem_of<'a>(
    description: &'static str,
    members: Vec<(&'static str, New<'a>)>,
    required: &[&'static str],
) -> New<'a> {
    let mut schema = vec![
        ("type", New::String("object")),
        ("properties", New::Object(members)),
    ];
    if !required.is_empty() {
        let required = required.iter().copied().map(New::String);
        schema.push(("required", New::Array(required.collect())));
    }
    New::Object(vec![
        ("description", New::String(description)),
        ("content", content(PROBLEM, New::Object(schema))),
    ])
}

/// The answer to an error: a problem, as RFC 9457 writes its members, of
/// one of `codes` where it names any, in its member `code`.
fn problem<'a>(codes: &[&'a str]) -> New<'a> {
    problem_of(
        "A problem, as RFC 9457 writes one.",
        problem_members(codes),
        &[],
    )
}

/// The answer to a body that is off its type: a problem that names each
/// place it is off, as [`Valid`](crate::Valid) answers one. `errors` holds
/// each place, the JSON Pointer of it in the body and the keyword of the
/// type's schema it does not meet or the kind of the rule of `ruled` it
/// breaks, and `errors_cut` whether there are more
/// places than it holds. Both are always there, but where the status is
/// one of a problem of `codes` too, which holds neither.
fn invalid<'a>(codes: &[&'a str], ruled: &'a [String]) -> New<'a> {
    let place = New::Object(vec![
        ("type", New::String("object")),
        (
            "properties",
            New::Object(vec![
                (POINTER, of_type("string")),
                (REASON, rules::reason(ruled)),
            ]),
        ),
        (
            "required",
            New::Array(vec![New::String(POINTER), New::String(REASON)]),
        ),
    ]);
    let mut members = problem_members(codes);
    members.push((
        ERRORS,
        New::Object(vec![("type", New::String("array")), ("items", place)]),
    ));
    members.push((ERRORS_CUT, of_type("boolean")));
    let required: &[&'static str] = if codes.is_empty() {
        &[ERRORS, ERRORS_CUT]
    } else {
        &[]
    };
    problem_of(
        "The body is off its type: a problem that names each place it is.",
        members,
        required,
    )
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

/// Each parameter of the query that `item` writes. One of its path is its
/// template's own, and one of anything else is not as an operation is
/// written.
fn queries(item: Node<'_>) -> Result<Vec<Query>, Error> {
    let mut queries = Vec::new();
    let Some(parameters) = item.get("parameters".into()) else {
        return Ok(queries);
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
            _ => return Err(unread(parameter)),
        }
    }
    Ok(queries)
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
    operation.query = queries(item)?;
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
    let (mut operation, successes) = refusing(operation, responses)?;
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

/// `operation`, refusing as each response of an error's status among
/// `responses` says, and the responses of any other status but `default`,
/// which are read as its successes.
fn refusing(
    mut operation: Operation,
    responses: Node<'_>,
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
        // The places a body is off are read back by the member that
        // holds them, and the codes of the problems it names by theirs.
        // A response of an error's status with neither is no part of a
        // contract.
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
        for code in codes(response)? {
            operation = operation.refuses(code, status);
        }
    }
    Ok((operation, successes))
}

/// The members of the problem `response` answers with, where it is one.
fn members(response: Node<'_>) -> Option<Node<'_>> {
    response
        .get("content".into())
        .and_then(|content| content.get(PROBLEM.into()))
        .and_then(|media| media.get("schema".into()))
        .and_then(|schema| schema.get("properties".into()))
}

/// Whether `response` is the answer to a body that is off its type, as
/// this crate writes it: a problem with the member that holds each place.
fn checks(response: Node<'_>) -> bool {
    members(response).is_some_and(|members| members.get(ERRORS.into()).is_some())
}

/// The codes the problem `response` answers with is one of, where its
/// member `code` names any.
fn coded(response: Node<'_>) -> Option<Node<'_>> {
    members(response)
        .and_then(|members| members.get(CODE.into()))
        .and_then(|code| code.get("enum".into()))
}

/// The status of an error `key` of a response names, `4xx` or `5xx`.
fn error(key: &str) -> Option<u16> {
    key.parse::<u16>()
        .ok()
        .filter(|status| (400..=599).contains(status))
}

/// The code of each problem `response` answers with, as its member `code`
/// names them; a response of anything else is not as a document is
/// written.
fn codes(response: Node<'_>) -> Result<Vec<&str>, Error> {
    let codes = coded(response).ok_or_else(|| unread(response))?;
    let Value::Array(array) = codes.value() else {
        return Err(unread(codes));
    };
    let named: Vec<&str> = array.items().filter_map(|code| code.as_str()).collect();
    if named.is_empty() || named.len() != array.items().count() {
        return Err(unread(codes));
    }
    Ok(named)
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
    let schema = match json.name() {
        JSON => json.get("schema".into()),
        EVENTS => events::read(*json, version),
        _ => None,
    }
    .ok_or_else(|| unread(*json))?;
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
            .map(|name| (name, listed, *json))
            .ok_or_else(|| unread(*json));
    }
    let name = Casing::Pascal.of(base);
    let moved = moving(schema, COMPONENTS, DEFS);
    types.insert(&name, &tree(schema, &moved).compact());
    Ok((name, listed, *json))
}

#[cfg(test)]
mod tests;
