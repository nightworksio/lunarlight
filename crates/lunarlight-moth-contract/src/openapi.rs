//! The contract as an `OpenAPI` 3.1 document, and read back from one.
//!
//! The document is one any tool of `OpenAPI` 3.1 reads, and says no more
//! than the contract does:
//!
//! - `openapi`, `info` (its title and version) and `jsonSchemaDialect`,
//!   JSON Schema 2020-12, which every schema is written in;
//! - `paths`: each template, and under it each operation by its method,
//!   with its `operationId` (its name in camel case), its `description`,
//!   its `parameters`, those of its path and of its query, each a string,
//!   its `requestBody` of `application/json`, and its `responses`: the
//!   status it answers on success, with a body of `application/json` or
//!   none, and `default`, an RFC 9457 problem of
//!   `application/problem+json`, which Moth answers every error with;
//! - `components.schemas`: each type under its name, its schema as it was
//!   written, but each `$ref` to `#/$defs/Name` made one to
//!   `#/components/schemas/Name`.
//!
//! Servers, security schemes, headers, examples, callbacks and links are
//! not written: the contract holds none of them. A document is read back
//! by the same parts, so the contract last released is kept as the
//! document it was published as, and compared with the one an application
//! builds.

use std::collections::BTreeMap;

use lunarlight_codegen::Casing;
use lunarlight_http::PathTemplate;
use lunarlight_json::{Document, Indent, LineEnd, New, Node, Options, Value, parse, parse_unique};

use crate::contract::{Contract, DEFS};
use crate::error::{Error, Kind};
use crate::keyword::identifiers;
use crate::operation::{Method, Operation, Query};
use crate::typed::Types;

/// The version of `OpenAPI` the document is written in.
const OPENAPI: &str = "3.1.1";

/// The prefix of the version a document is read back in.
const READ: &str = "3.1.";

/// The dialect every schema is written in.
const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Where the document names a type: its components' schemas.
const COMPONENTS: &str = "#/components/schemas/";

/// The media type of every body.
const JSON: &str = "application/json";

/// The media type of every error's answer.
const PROBLEM: &str = "application/problem+json";

impl Contract {
    /// The contract as an `OpenAPI` 3.1 document, titled `title` at
    /// `version`, laid out over lines with two spaces for each level.
    ///
    /// The paths are in the order their first operation was added, and
    /// each operation under its path in the order it was added.
    #[must_use]
    pub fn openapi(&self, title: &str, version: &str) -> String {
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
            .map(|(_, document)| moving(document, DEFS, COMPONENTS))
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
        let placed: Vec<Vec<Refs>> = paths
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
                        (operation.method.key(), written(operation, id, refs))
                    })
                    .collect();
                (*template, New::Object(methods))
            })
            .collect();
        New::Object(vec![
            ("openapi", New::String(OPENAPI)),
            (
                "info",
                New::Object(vec![
                    ("title", New::String(title)),
                    ("version", New::String(version)),
                ]),
            ),
            ("jsonSchemaDialect", New::String(DIALECT)),
            ("paths", New::Object(paths)),
            (
                "components",
                New::Object(vec![("schemas", New::Object(schemas))]),
            ),
        ])
        .indented(Indent::Spaces(2), LineEnd::Lf)
    }

    /// The contract an `OpenAPI` document written by
    /// [`openapi`](Self::openapi) holds: its operations, in the order of
    /// their paths and of their methods under each, and its types. What
    /// the document or an operation holds beside the parts written is
    /// passed over.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Unread`] where the document is not
    /// JSON with each key once, is not of `OpenAPI` 3.1, has a path that
    /// holds more than its operations, or an operation in other parts than
    /// the ones written: a body or an answer
    /// of another media type or of a type written in place, a parameter of
    /// a header or a cookie, or more than one success. The operations and
    /// types read are then taken as [`Contract::with`] takes them, with its
    /// errors.
    pub fn read(openapi: &str) -> Result<Self, Error> {
        let document =
            parse_unique(openapi, &Options::new()).map_err(|_| Error::new(Kind::Unread, ""))?;
        let root = document.root();
        let version = root.get("openapi".into()).and_then(|node| node.as_str());
        if !version.is_some_and(|version| version.starts_with(READ)) {
            return Err(Error::new(Kind::Unread, "/openapi"));
        }
        let mut types = Types::default();
        if let Some(schemas) = root
            .get("components".into())
            .and_then(|components| components.get("schemas".into()))
        {
            for schema in object(schemas)? {
                let moved = moving_from(schema, COMPONENTS, DEFS);
                types.put(schema.name(), tree(schema, &moved).compact());
            }
        }
        let mut contract = Self::new().taking(&types)?;
        if let Some(paths) = root.get("paths".into()) {
            for path in object(paths)? {
                for item in object(path)? {
                    let method = Method::ALL
                        .into_iter()
                        .find(|method| method.key() == item.name())
                        .ok_or_else(|| unread(item))?;
                    contract = contract.with(operation(method, path.name(), item)?)?;
                }
            }
        }
        Ok(contract)
    }
}

/// The places a type is named in an operation's document, written once
/// for the operation's tree to borrow.
struct Refs {
    body: Option<String>,
    answer: Option<String>,
    status: String,
}

/// The places `operation`'s types are named at in the document.
fn refs(operation: &Operation) -> Refs {
    let place = |name: &String| format!("{COMPONENTS}{name}");
    Refs {
        body: operation.body.as_ref().map(place),
        answer: operation.answer.as_ref().map(place),
        status: operation.status.to_string(),
    }
}

/// `operation`, named `id`, as the object of a path's method.
fn written<'a>(operation: &'a Operation, id: &'a str, refs: &'a Refs) -> New<'a> {
    let mut members = vec![("operationId", New::String(id))];
    if let Some(doc) = &operation.doc {
        members.push(("description", New::String(doc)));
    }
    let mut parameters: Vec<New<'a>> = operation
        .path
        .iter()
        .flat_map(PathTemplate::parameters)
        .map(|name| parameter(name, "path", true))
        .collect();
    parameters.extend(
        operation
            .query
            .iter()
            .map(|query| parameter(&query.name, "query", query.required)),
    );
    if !parameters.is_empty() {
        members.push(("parameters", New::Array(parameters)));
    }
    if let Some(body) = &refs.body {
        members.push((
            "requestBody",
            New::Object(vec![
                ("required", New::Bool(true)),
                ("content", content(JSON, schema(body))),
            ]),
        ));
    }
    let answer = match &refs.answer {
        Some(answer) => New::Object(vec![
            ("description", New::String("The answer.")),
            ("content", content(JSON, schema(answer))),
        ]),
        None => New::Object(vec![("description", New::String("No content."))]),
    };
    members.push((
        "responses",
        New::Object(vec![(refs.status.as_str(), answer), ("default", problem())]),
    ));
    New::Object(members)
}

/// A parameter of a string, `name`, in the path or the query.
fn parameter<'a>(name: &'a str, place: &'a str, required: bool) -> New<'a> {
    New::Object(vec![
        ("name", New::String(name)),
        ("in", New::String(place)),
        ("required", New::Bool(required)),
        ("schema", New::Object(vec![("type", New::String("string"))])),
    ])
}

/// A body of `media`, of `schema`.
fn content<'a>(media: &'a str, schema: New<'a>) -> New<'a> {
    New::Object(vec![(media, New::Object(vec![("schema", schema)]))])
}

/// The schema that names the type at `place`.
fn schema(place: &str) -> New<'_> {
    New::Object(vec![("$ref", New::String(place))])
}

/// The answer to every error: a problem, as RFC 9457 writes its members.
fn problem() -> New<'static> {
    let string = || New::Object(vec![("type", New::String("string"))]);
    let members = New::Object(vec![
        ("type", string()),
        ("title", string()),
        (
            "status",
            New::Object(vec![("type", New::String("integer"))]),
        ),
        ("detail", string()),
        ("instance", string()),
    ]);
    New::Object(vec![
        (
            "description",
            New::String("A problem, as RFC 9457 writes one."),
        ),
        (
            "content",
            content(
                PROBLEM,
                New::Object(vec![
                    ("type", New::String("object")),
                    ("properties", members),
                ]),
            ),
        ),
    ])
}

/// Each `$ref` of `document` that starts with `from`, by where it starts,
/// starting with `to` instead.
fn moving(document: &Document<'_>, from: &str, to: &str) -> BTreeMap<usize, String> {
    moving_from(document.root(), from, to)
}

/// Each `$ref` of the schema `node` that starts with `from`, by where it
/// starts, starting with `to` instead. A value the schema holds as data,
/// an example or a default, is left as it is written.
fn moving_from(node: Node<'_>, from: &str, to: &str) -> BTreeMap<usize, String> {
    let mut moved = BTreeMap::new();
    for node in identifiers(node) {
        if node.name() == "$ref"
            && let Some(rest) = node.as_str().and_then(|place| place.strip_prefix(from))
        {
            moved.insert(node.span().start, format!("{to}{rest}"));
        }
    }
    moved
}

/// `node` as a value to write, each string that starts where `moved` holds
/// one written as `moved` says.
///
/// The value was read within the limits of a document's depth, so the
/// calls are as deep as the limits let a document be.
fn tree<'a>(node: Node<'a>, moved: &'a BTreeMap<usize, String>) -> New<'a> {
    match node.value() {
        Value::Null => New::Null,
        Value::Bool(value) => New::Bool(value),
        Value::Number(written) => New::Number(written),
        Value::String(text) => {
            New::String(moved.get(&node.span().start).map_or(text, String::as_str))
        }
        Value::Array(array) => New::Array(array.items().map(|item| tree(item, moved)).collect()),
        Value::Object(object) => New::Object(
            object
                .members()
                .map(|member| (member.name(), tree(member, moved)))
                .collect(),
        ),
    }
}

/// The members of `node`, which is an object.
fn object(node: Node<'_>) -> Result<Vec<Node<'_>>, Error> {
    match node.value() {
        Value::Object(object) => Ok(object.members().collect()),
        _ => Err(unread(node)),
    }
}

/// `node`, which is not as an operation is written.
fn unread(node: Node<'_>) -> Error {
    Error::new(Kind::Unread, &node.pointer().to_string())
}

/// The operation of `method` on `template` that `item` writes.
fn operation(method: Method, template: &str, item: Node<'_>) -> Result<Operation, Error> {
    let text = |key: &str| item.get(key.into()).and_then(|node| node.as_str());
    let name = text("operationId").ok_or_else(|| unread(item))?;
    let mut operation = Operation::new(method, name, template);
    operation.doc = text("description").map(str::to_owned);
    if let Some(parameters) = item.get("parameters".into()) {
        let Value::Array(array) = parameters.value() else {
            return Err(unread(parameters));
        };
        for parameter in array.items() {
            let field = |key: &str| parameter.get(key.into()).map(|node| node.value());
            let required = matches!(field("required"), Some(Value::Bool(true)));
            match (field("name"), field("in")) {
                (Some(Value::String(_)), Some(Value::String("path"))) if required => {}
                (Some(Value::String(name)), Some(Value::String("query"))) => {
                    operation.query.push(Query {
                        name: name.to_owned(),
                        required,
                    });
                }
                _ => return Err(unread(parameter)),
            }
        }
    }
    if let Some(body) = item.get("requestBody".into()) {
        operation.body = Some(named(body, true)?);
    }
    let responses = item.get("responses".into()).ok_or_else(|| unread(item))?;
    let mut answered = false;
    for response in object(responses)? {
        if response.name() == "default" {
            continue;
        }
        let status = response
            .name()
            .parse::<u16>()
            .ok()
            .filter(|status| (200..=299).contains(status) && !answered)
            .ok_or_else(|| unread(response))?;
        answered = true;
        operation.status = status;
        if response.get("content".into()).is_some() {
            operation.answer = Some(named(response, false)?);
        }
    }
    if !answered {
        return Err(unread(responses));
    }
    Ok(operation)
}

/// The name of the type the body of `node` names, of `application/json`
/// and through a `$ref` to a component alone; where `required`, the body
/// must say it is.
fn named(node: Node<'_>, required: bool) -> Result<String, Error> {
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
    let place = json
        .get("schema".into())
        .and_then(|schema| {
            let members = object(schema).ok()?;
            let [reference] = members.as_slice() else {
                return None;
            };
            (reference.name() == "$ref")
                .then(|| reference.as_str())
                .flatten()
        })
        .filter(|_| json.name() == JSON)
        .and_then(|place| place.strip_prefix(COMPONENTS))
        .ok_or_else(|| unread(*json))?;
    Ok(place.to_owned())
}

#[cfg(test)]
mod tests;
