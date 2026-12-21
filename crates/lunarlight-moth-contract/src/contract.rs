//! The contract: each operation, and the types they read and answer with,
//! read as one schema of types.

use lunarlight_codegen::{Casing, Language, Place};
use lunarlight_http::PathTemplate;
use lunarlight_json::{New, Options, parse};
use lunarlight_schema::{Model, Schema, Shape, Type};

use crate::error::{Error, Kind};
use crate::keyword::identifiers;
use crate::operation::{Method, Operation, folded, shape};
use crate::typed::Types;

/// Where a schema names another type of the contract: the `$defs` of the
/// one document all of them are read as.
pub(crate) const DEFS: &str = "#/$defs/";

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
/// operation is checked as it is added, so a contract is always whole: its
/// names are ones every client can write, each type it names is in it,
/// and each body and answer is an object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contract {
    pub(crate) operations: Vec<Operation>,
    /// Each type, by its name and its schema, in the order of the names.
    pub(crate) types: Vec<(String, String)>,
    /// The model of every type, where there is one.
    pub(crate) model: Option<Model>,
}

impl Contract {
    /// A contract with no operation.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The contract, with `operation` and the types it names.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Name`] where a name is not one every
    /// client can write; [`Kind::Repeated`] where an operation of its name,
    /// or of its method and template, is in the contract already;
    /// [`Kind::Template`] where its template is none; [`Kind::Status`] where
    /// its answer is not a success; [`Kind::Parameter`] where two of its
    /// parameters are named alike; [`Kind::Conflict`] where a type it names
    /// has another schema than one of that name in the contract;
    /// [`Kind::Reference`] where a schema names what is not a type of the
    /// contract; [`Kind::Schema`] where `lunarlight-schema` does not read
    /// one as types; [`Kind::Shape`] where its body or its answer is not
    /// an object, or one of a few named; and [`Kind::Body`] where it reads a body with `GET`,
    /// `HEAD` or `TRACE`, or answers with one to `HEAD` or with `204` or
    /// `205`.
    pub fn with(self, operation: Operation) -> Result<Self, Error> {
        let mut contract = self.taking(&operation.types)?;
        let path = contract.check(&operation)?;
        for name in operation.body.iter().chain(&operation.answer) {
            let model = contract.model.as_ref();
            if model.is_none_or(|model| objects(model, name).is_none()) {
                return Err(Error::new(Kind::Shape, name));
            }
        }
        contract.operations.push(Operation {
            types: Types::default(),
            path: Some(path),
            ..operation
        });
        Ok(contract)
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
    /// its model read again where one is new.
    pub(crate) fn taking(mut self, types: &Types) -> Result<Self, Error> {
        if let Some(name) = types.doubled.first() {
            return Err(Error::new(Kind::Conflict, name));
        }
        let mut new = false;
        for (name, schema) in &types.held {
            match self.types.iter().find(|(held, _)| held == name) {
                Some((_, held)) if held != schema => return Err(Error::new(Kind::Conflict, name)),
                Some(_) => {}
                None => {
                    taken(name, schema)?;
                    self.types.push((name.clone(), schema.clone()));
                    new = true;
                }
            }
        }
        if new {
            self.types.sort_by(|one, other| one.0.cmp(&other.0));
            self.model = Some(model(&self.types)?);
        }
        Ok(self)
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
        let template = PathTemplate::new(&operation.template)
            .map_err(|_| Error::new(Kind::Template, &operation.template))?;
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
        if !(200..=299).contains(&operation.status) {
            return Err(Error::new(Kind::Status, name));
        }
        let unread = matches!(operation.method, Method::Get | Method::Head | Method::Trace);
        let unanswered = operation.method == Method::Head || matches!(operation.status, 204 | 205);
        if (unread && operation.body.is_some()) || (unanswered && operation.answer.is_some()) {
            return Err(Error::new(Kind::Body, name));
        }
        let mut seen: Vec<String> = Vec::new();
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

/// Refuses the type `name` of `schema` where its name is not written as
/// every language writes a type's, or its schema names what is not a type
/// of the contract.
fn taken(name: &str, schema: &str) -> Result<(), Error> {
    let written = Language::ALL.iter().all(|language| {
        language
            .identifier(name, Casing::Pascal, Place::Type)
            .is_some_and(|identifier| identifier == name)
    });
    if !written {
        return Err(Error::new(Kind::Name, name));
    }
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

/// The types that are objects, structs or tagged unions, that a value of the
/// type `name` is one of, each once: `name` itself where it is one, and none
/// where a value of it may be something else. A union of objects names each,
/// as every client writes one written in place by a name of its own.
pub(crate) fn objects<'m>(model: &'m Model, name: &'m str) -> Option<Vec<&'m str>> {
    let mut found = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut open = vec![name];
    while let Some(name) = open.pop() {
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let options = match &model.definition(name)?.shape {
            Shape::Struct(_) | Shape::Tagged(_) => {
                found.push(name);
                continue;
            }
            Shape::Untagged(options) => options.as_slice(),
            Shape::Alias(ty) => std::slice::from_ref(ty),
        };
        for option in options.iter().rev() {
            let Type::Named(name) = option else {
                return None;
            };
            open.push(name);
        }
    }
    Some(found)
}

/// The model of `types`, each under its name in the `$defs` of one
/// document.
fn model(types: &[(String, String)]) -> Result<Model, Error> {
    let members = types
        .iter()
        .map(|(name, schema)| (name.as_str(), New::Raw(schema)))
        .collect();
    let text = New::Object(vec![("$defs", New::Object(members))]).compact();
    Schema::read(&text)
        .and_then(|schema| schema.model())
        .map_err(|error| Error::schema(&named(error.at()), error))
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
