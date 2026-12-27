//! A schema of a document of any writer, written again as one the contract
//! reads: in JSON Schema 2020-12, each reference to a component one to a
//! type of the contract, and no keyword 2020-12 does not have.
//!
//! `OpenAPI` 3.0 writes a schema in a dialect of its own, which is
//! translated as the `OpenAPI` Initiative's guide to 3.1 says:
//!
//! - `nullable: true` beside a `type` makes the type a list of it and
//!   `null`; beside none, the schema is any of itself and `null`;
//! - `format: binary` is `contentMediaType: application/octet-stream`, and
//!   `format: byte` is `contentEncoding: base64`;
//! - `exclusiveMinimum: true` beside a `minimum` is `exclusiveMinimum` of
//!   that number, and `exclusiveMaximum` likewise;
//! - what stands beside a `$ref` is passed over, as 3.0 reads it.
//!
//! In every version `example` is `examples` of that one value. In 3.2 a
//! `$schema` that names a dialect of `OpenAPI`'s own is left out, as each
//! word that dialect adds to 2020-12 is.

use lunarlight_json::{Node, Value, quote_into};
use lunarlight_schema::KEYWORDS;
use lunarlight_typed::DEFS;

use super::latest::{Latest, is_dialect, local};
use super::skipped::Reason;
use super::{Skips, token};

/// Where a document names a type: its components' schemas.
pub(super) const COMPONENTS: &str = "#/components/schemas/";

/// The keywords that hold one schema.
const ONE: [&str; 9] = [
    "not",
    "if",
    "then",
    "else",
    "items",
    "contains",
    "additionalProperties",
    "propertyNames",
    "contentSchema",
];

/// The keywords that hold a list of schemas.
const LIST: [&str; 4] = ["allOf", "anyOf", "oneOf", "prefixItems"];

/// The keywords that hold schemas by names of the author's.
const NAMED: [&str; 3] = ["properties", "patternProperties", "dependentSchemas"];

/// The keyword that says what bytes a text holds.
const MEDIA: &str = "contentMediaType";

/// The keyword that says how a text writes its bytes.
const ENCODING: &str = "contentEncoding";

/// The keywords of 2020-12 that a type of a contract has none of: a
/// reference is resolved against the one document every type is read from,
/// which an `$id` would part it from, and a type is named by its component,
/// not by a place in another's `$defs`.
const APART: [&str; 2] = ["$id", "$defs"];

/// What stands beside a keyword in its schema, which a keyword of 3.0 is
/// translated by.
struct Beside<'d> {
    schema: Node<'d>,
    /// Whether the schema takes `null`, as 3.0 says it.
    nullable: bool,
    /// Its `type`, where it is one name.
    typed: Option<&'d str>,
    /// Its `minimum`, where `exclusiveMinimum` is `true` and so it is the
    /// number its values are above, and its `maximum` likewise.
    above: Option<&'d str>,
    below: Option<&'d str>,
}

impl Beside<'_> {
    /// Whether the schema has the keyword `name` of its own.
    fn has(&self, name: &str) -> bool {
        self.schema.get(name.into()).is_some()
    }
}

/// The writer of one schema.
pub(super) struct Writer<'s, 'd> {
    /// Whether the document is of `OpenAPI` 3.0.
    pub(super) old: bool,
    /// What the document says as one of 3.2, where it is one.
    pub(super) latest: Option<Latest<'d>>,
    pub(super) skips: &'s mut Skips,
    /// The name of each component the schema names.
    pub(super) names: Vec<String>,
    /// The first reference that names no component.
    pub(super) broken: Option<Node<'d>>,
}

impl<'d> Writer<'_, 'd> {
    /// `node`, a schema, written onto `out`.
    pub(super) fn schema(&mut self, node: Node<'d>, out: &mut String) {
        let Value::Object(object) = node.value() else {
            // `true` and `false` are schemas, and anything else is for the
            // reader of schemas to refuse at its place.
            data(node, out);
            return;
        };
        let reference = object.members().find(|member| member.name() == "$ref");
        if let Some(reference) = reference.filter(|_| self.old) {
            for member in object.members().filter(|member| member.name() != "$ref") {
                self.skips.push(Reason::Keyword, member);
            }
            out.push('{');
            self.reference(reference, out);
            out.push('}');
            return;
        }
        let beside = self.beside(node);
        let wrapped = beside.nullable && beside.typed.is_none();
        if wrapped {
            out.push_str("{\"anyOf\":[");
        }
        out.push('{');
        let mut first = true;
        for member in object.members() {
            let from = out.len();
            if !first {
                out.push(',');
            }
            let written = out.len();
            self.member(member, &beside, out);
            if out.len() == written {
                out.truncate(from);
            } else {
                first = false;
            }
        }
        out.push('}');
        if wrapped {
            out.push_str(",{\"type\":\"null\"}]}");
        }
    }

    /// What stands in the schema `node` that its keywords are translated
    /// by.
    fn beside(&self, node: Node<'d>) -> Beside<'d> {
        let yes = |key: &str| {
            let flag = node.get(key.into()).map(|member| member.value());
            self.old && matches!(flag, Some(Value::Bool(true)))
        };
        let number = |key: &str| match node.get(key.into()).map(|member| member.value()) {
            Some(Value::Number(written)) => Some(written),
            _ => None,
        };
        Beside {
            schema: node,
            nullable: yes("nullable"),
            typed: node.get("type".into()).and_then(|member| member.as_str()),
            above: number("minimum").filter(|_| yes("exclusiveMinimum")),
            below: number("maximum").filter(|_| yes("exclusiveMaximum")),
        }
    }

    /// `member` of a schema written onto `out`, as its key and its value,
    /// or not at all where it is left out.
    fn member(&mut self, member: Node<'d>, beside: &Beside<'d>, out: &mut String) {
        let name = member.name();
        let value = member.value();
        let flag = matches!(value, Value::Bool(_));
        match name {
            "$ref" => self.reference(member, out),
            "nullable" if self.old && flag => {}
            "example" if !beside.has("examples") => {
                out.push_str("\"examples\":[");
                data(member, out);
                out.push(']');
            }
            "type" if beside.nullable => {
                if let Some(typed) = beside.typed {
                    out.push_str("\"type\":[");
                    quote_into(out, typed);
                    out.push_str(",\"null\"]");
                } else {
                    quote_into(out, name);
                    out.push(':');
                    data(member, out);
                }
            }
            "format" if self.old && member.as_str() == Some("binary") && !beside.has(MEDIA) => {
                pair(out, MEDIA, "\"application/octet-stream\"");
            }
            "format" if self.old && member.as_str() == Some("byte") && !beside.has(ENCODING) => {
                pair(out, ENCODING, "\"base64\"");
            }
            "exclusiveMinimum" if self.old && flag => {
                if let Some(above) = beside.above {
                    pair(out, name, above);
                }
            }
            "exclusiveMaximum" if self.old && flag => {
                if let Some(below) = beside.below {
                    pair(out, name, below);
                }
            }
            "minimum" if beside.above.is_some() => {}
            "maximum" if beside.below.is_some() => {}
            _ if self.left_out(member) => self.skips.push(Reason::Keyword, member),
            _ => {
                quote_into(out, name);
                out.push(':');
                self.held(member, out);
            }
        }
    }

    /// Whether the keyword `member` is left out: one 2020-12 does not have,
    /// or that no type of a contract has.
    fn left_out(&self, member: Node<'_>) -> bool {
        let name = member.name();
        !KEYWORDS.contains(&name)
            || APART.contains(&name)
            || (self.latest.is_some() && is_dialect(member))
    }

    /// The value of the keyword `member` written onto `out`: each schema
    /// it holds written again, and anything else as it is.
    fn held(&mut self, member: Node<'d>, out: &mut String) {
        let name = member.name();
        match member.value() {
            _ if ONE.contains(&name) => self.schema(member, out),
            Value::Array(array) if LIST.contains(&name) => {
                out.push('[');
                for (at, item) in array.items().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    self.schema(item, out);
                }
                out.push(']');
            }
            Value::Object(object) if NAMED.contains(&name) => {
                out.push('{');
                for (at, schema) in object.members().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    quote_into(out, schema.name());
                    out.push(':');
                    self.schema(schema, out);
                }
                out.push('}');
            }
            _ => data(member, out),
        }
    }

    /// The `$ref` `member` written onto `out`: to the type of the contract
    /// that its component is, or as it is where it names none.
    fn reference(&mut self, member: Node<'d>, out: &mut String) {
        let rest = member
            .as_str()
            .and_then(|to| local(self.latest, to).strip_prefix(COMPONENTS))
            .filter(|rest| !rest.is_empty());
        let Some(rest) = rest else {
            if self.broken.is_none() {
                self.broken = Some(member);
            }
            out.push_str("\"$ref\":");
            data(member, out);
            return;
        };
        let name = rest.split('/').next().unwrap_or(rest);
        self.names.push(token(name));
        out.push_str("\"$ref\":");
        quote_into(out, &format!("{DEFS}{rest}"));
    }
}

/// `node`, a value that holds no schema, written onto `out` as compact
/// JSON: its numbers as they are written, and its strings as
/// `lunarlight-json` quotes one, so that one value is one text however its
/// document lays it out.
fn data(node: Node<'_>, out: &mut String) {
    match node.value() {
        Value::String(text) => quote_into(out, text),
        Value::Array(array) => {
            out.push('[');
            for (at, item) in array.items().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                data(item, out);
            }
            out.push(']');
        }
        Value::Object(object) => {
            out.push('{');
            for (at, member) in object.members().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                quote_into(out, member.name());
                out.push(':');
                data(member, out);
            }
            out.push('}');
        }
        _ => out.push_str(node.raw()),
    }
}

/// The member `name` of the value `raw`, JSON already, written onto `out`.
fn pair(out: &mut String, name: &str, raw: &str) {
    quote_into(out, name);
    out.push(':');
    out.push_str(raw);
}

#[cfg(test)]
mod tests;
