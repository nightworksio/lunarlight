//! A client in TypeScript: `client.ts`, the operations sent through
//! `fetch`, beside the types.

use lunarlight_codegen::{Casing, Language, Place, Writer};
use lunarlight_json::{Indent, LineEnd, New};
use lunarlight_schema::{Constant, Model, Rest, Shape, Struct, Type};

use super::{Call, HEADER, Piece, Source, literal, named};

/// What `client.ts` holds before its operations: the shape of `fetch` and
/// the error.
const OPENING: &str = r#"/** What sends a request: `fetch`, or a function of its shape. */
export type Fetch = (input: string, init: RequestInit) => Promise<Response>;

/**
 * An answer whose status is not a success, or whose body is not of its
 * type, with its status and its body: a problem, as RFC 9457 writes one,
 * where it is not a success.
 */
export class ClientError extends Error {
  /** Its status. */
  readonly status: number;
  /** Its body. */
  readonly body: string;

  constructor(status: number, body: string, message = `the service answered ${status}`) {
    super(message);
    this.name = "ClientError";
    this.status = status;
    this.body = body;
  }
}

/** The service's operations, each sent with its `fetch` to its address. */
export class Client {
  readonly #base: string;
  readonly #fetch: Fetch;

  /**
   * A client of the service at `base`, which sends each request with
   * `fetch`.
   */
  constructor(base: string, fetch: Fetch = (input, init) => globalThis.fetch(input, init)) {
    this.#base = base.replace(/\/+$/u, "");
    this.#fetch = fetch;
  }"#;

/// The function that writes a value of a path or a query.
const ENCODED: &str = r#"/**
 * `value` as a path's segment or a query's value holds it as itself: every
 * byte of it but a letter, a digit and `-._~` escaped.
 */
function _encoded(value: string): string {
  return encodeURIComponent(value).replace(
    /[!'()*]/gu,
    (mark) => "%" + mark.charCodeAt(0).toString(16).toUpperCase(),
  );
}"#;

/// The function that writes a query.
const QUERY: &str = r#"/** The query of each value of `pairs` that is given. */
function _query(pairs: [string, string | undefined][]): string {
  const given: string[] = [];
  for (const [name, value] of pairs) {
    if (value !== undefined) {
      given.push(_encoded(name) + "=" + _encoded(value));
    }
  }
  return given.length === 0 ? "" : "?" + given.join("&");
}"#;

/// The shapes of the table of the contract's types.
const SHAPES: &str = r#"/** A type of the contract, as `_holds` checks a value of it. */
type _Type =
  | "any"
  | "null"
  | "boolean"
  | "integer"
  | "number"
  | "string"
  | { enum: unknown[] }
  | { list: _Type }
  | { tuple: _Type[] }
  | { map: _Type }
  | { nullable: _Type }
  | { ref: string }
  | { shape: _Shape };

/** What a type is made of: fields by name, a tagged union, one of several types, or another type. */
type _Shape =
  | { fields: [string, _Type, boolean][]; rest?: _Type }
  | { tag: string; variants: Record<string, _Shape> }
  | { anyOf: _Type[] }
  | { alias: _Type };"#;

/// The functions that check an answer against the table of the contract's
/// types, as the other clients check it against the types themselves:
/// TypeScript keeps no type when it runs.
const CHECKS: &str = r#"/** Whether `value` is a JSON object. */
function _isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Whether `value`, read from JSON, is of `type`. */
function _holds(type: _Type, value: unknown): boolean {
  if (typeof type === "string") {
    switch (type) {
      case "any":
        return true;
      case "null":
        return value === null;
      case "boolean":
        return typeof value === "boolean";
      case "integer":
        // Past this a number no longer holds each integer exactly, so the
        // answer is not the integer it was sent as.
        return Number.isSafeInteger(value);
      case "number":
        return typeof value === "number";
      default:
        return typeof value === "string";
    }
  }
  if ("enum" in type) {
    return type.enum.some((option) => option === value);
  }
  if ("list" in type) {
    return Array.isArray(value) && value.every((item) => _holds(type.list, item));
  }
  if ("tuple" in type) {
    return (
      Array.isArray(value) &&
      value.length === type.tuple.length &&
      type.tuple.every((item, at) => _holds(item, value[at]))
    );
  }
  if ("map" in type) {
    return _isObject(value) && Object.values(value).every((member) => _holds(type.map, member));
  }
  if ("nullable" in type) {
    return value === null || _holds(type.nullable, value);
  }
  if ("ref" in type) {
    const shape = Object.hasOwn(_TYPES, type.ref) ? _TYPES[type.ref] : undefined;
    return shape !== undefined && _fits(shape, value);
  }
  return _fits(type.shape, value);
}

/**
 * Whether `value`, read from JSON, is made as `shape` says: each field it
 * requires there and each it holds of its type, and each other member of
 * the type its rest gives, but `tag`, a variant's tag.
 */
function _fits(shape: _Shape, value: unknown, tag?: string): boolean {
  if ("fields" in shape) {
    if (!_isObject(value)) {
      return false;
    }
    const named = new Set<string>(tag === undefined ? [] : [tag]);
    for (const [name, type, required] of shape.fields) {
      named.add(name);
      if (Object.hasOwn(value, name) ? !_holds(type, value[name]) : required) {
        return false;
      }
    }
    const rest = shape.rest;
    return (
      rest === undefined ||
      Object.entries(value).every(([name, member]) => named.has(name) || _holds(rest, member))
    );
  }
  if ("tag" in shape) {
    if (!_isObject(value)) {
      return false;
    }
    const chosen = value[shape.tag];
    const variant =
      typeof chosen === "string" && Object.hasOwn(shape.variants, chosen)
        ? shape.variants[chosen]
        : undefined;
    return variant !== undefined && _fits(variant, value, shape.tag);
  }
  if ("anyOf" in shape) {
    return shape.anyOf.some((type) => _holds(type, value));
  }
  return _holds(shape.alias, value);
}

/**
 * The body of `answer` read as JSON of the type `name`, or a
 * `ClientError` where it is not one.
 */
async function _answered(answer: Response, name: string): Promise<unknown> {
  const text = await answer.text();
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    value = undefined;
  }
  if (value === undefined || !_holds({ ref: name }, value)) {
    throw new ClientError(answer.status, text, "the answer is not of its type");
  }
  return value;
}"#;

/// The function that writes a body.
const WRITE: &str = r#"/**
 * `value` as JSON, refusing a number that is not finite, which JSON has no
 * way to write and `JSON.stringify` writes as `null`.
 */
function _json(value: unknown): string {
  return JSON.stringify(value, (_name: string, member: unknown) => {
    if (typeof member === "number" && !Number.isFinite(member)) {
      throw new TypeError("a number of the body is not finite");
    }
    return member;
  });
}"#;

/// The files of the client of `calls`, whose types `model` holds:
/// `client.ts`, and `types/index.ts` where `untyped`, the contract naming
/// no type.
pub(super) fn files(calls: &[Call<'_>], model: Option<&Model>, untyped: bool) -> Vec<Source> {
    let mut client = Writer::new(Language::TypeScript);
    client.comment(HEADER);
    client.blank();
    client.line(r#"import type * as _types from "./types/index.js";"#);
    client.blank();
    client.line(OPENING);
    client.indent();
    for call in calls {
        client.blank();
        operation(&mut client, call);
    }
    client.close("}");
    if calls
        .iter()
        .any(|call| call.queried() || !call.path.is_empty())
    {
        client.blank();
        client.line(ENCODED);
    }
    if calls.iter().any(Call::queried) {
        client.blank();
        client.line(QUERY);
    }
    if calls.iter().any(|call| call.operation.body.is_some()) {
        client.blank();
        client.line(WRITE);
    }
    if let Some(model) = model
        && calls.iter().any(|call| call.operation.answer.is_some())
    {
        client.blank();
        client.line(SHAPES);
        client.blank();
        client.doc("Each type of the contract, by its name.");
        client.line(&format!(
            "const _TYPES: Record<string, _Shape> = {};",
            table(model)
        ));
        client.blank();
        client.line(CHECKS);
    }
    let mut files = vec![Source {
        path: "client.ts".to_owned(),
        text: client.finish(),
    }];
    if untyped {
        let mut types = Writer::new(Language::TypeScript);
        types.comment(HEADER);
        types.blank();
        types.line("export {};");
        files.push(Source {
            path: "types/index.ts".to_owned(),
            text: types.finish(),
        });
    }
    files
}

/// A name of the contract as a TypeScript variable.
fn variable(name: &str) -> String {
    named(Language::TypeScript, name, Casing::Camel, Place::Variable)
}

/// Writes the method of `call`.
fn operation(writer: &mut Writer, call: &Call<'_>) {
    let operation = call.operation;
    if let Some(doc) = &operation.doc {
        writer.doc(doc);
    }
    let mut parameters: Vec<String> = call
        .path
        .iter()
        .chain(&call.required)
        .map(|name| format!("{}: string", variable(name)))
        .collect();
    if let Some(body) = &operation.body {
        parameters.push(format!("body: _types.{body}"));
    }
    parameters.extend(
        call.optional
            .iter()
            .map(|name| format!("{}?: string", variable(name))),
    );
    let answer = operation
        .answer
        .as_ref()
        .map_or_else(|| "void".to_owned(), |answer| format!("_types.{answer}"));
    let name = named(
        Language::TypeScript,
        &operation.name,
        Casing::Camel,
        Place::Member,
    );
    writer.open(&format!(
        "async {name}({}): Promise<{answer}> {{",
        parameters.join(", ")
    ));
    let mut target: Vec<String> = call
        .pieces
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => literal(Language::TypeScript, text),
            Piece::Parameter(name) => format!("_encoded({})", variable(name)),
        })
        .collect();
    if call.queried() {
        let pairs: Vec<String> = call
            .queries()
            .map(|name| {
                format!(
                    "[{}, {}]",
                    literal(Language::TypeScript, name),
                    variable(name)
                )
            })
            .collect();
        target.push(format!("_query([{}])", pairs.join(", ")));
    }
    writer.line(&format!("const _target = {};", target.join(" + ")));
    writer.open("const _answer = await this.#fetch(this.#base + _target, {");
    writer.line(&format!(
        "method: {},",
        literal(Language::TypeScript, operation.method.as_str())
    ));
    if operation.body.is_some() {
        writer.line(
            r#"headers: { accept: "application/json", "content-type": "application/json" },"#,
        );
        writer.line("body: _json(body),");
    } else {
        writer.line(r#"headers: { accept: "application/json" },"#);
    }
    writer.close("});");
    writer.open("if (!_answer.ok) {");
    writer.line("throw new ClientError(_answer.status, await _answer.text());");
    writer.close("}");
    if let Some(type_name) = &operation.answer {
        writer.line(&format!(
            "return (await _answered(_answer, {})) as {answer};",
            literal(Language::TypeScript, type_name)
        ));
    }
    writer.close("}");
}

/// The table of `model`'s types, each by its name, as `_holds` and
/// `_fits` read it: TypeScript keeps no type when it runs, so the client
/// carries what each is made of.
fn table(model: &Model) -> String {
    let types = model
        .definitions()
        .iter()
        .map(|definition| (definition.name.as_str(), shape(&definition.shape)))
        .collect();
    New::Object(types).indented(Indent::Spaces(2), LineEnd::Lf)
}

/// `made` as the table writes it.
///
/// The model was read within the limits of a document's depth, so the
/// calls are as deep as the limits let a schema be.
fn shape(made: &Shape) -> New<'_> {
    match made {
        Shape::Struct(fields) => object(fields),
        Shape::Tagged(tagged) => New::Object(vec![
            ("tag", New::String(&tagged.tag)),
            (
                "variants",
                New::Object(
                    tagged
                        .variants
                        .iter()
                        .map(|variant| (variant.value.as_str(), object(&variant.fields)))
                        .collect(),
                ),
            ),
        ]),
        Shape::Untagged(types) => one("anyOf", New::Array(types.iter().map(ty).collect())),
        Shape::Alias(aliased) => one("alias", ty(aliased)),
    }
}

/// The fields of `fields`, each its name in the JSON, its type and
/// whether it is required, and the type of every other member where its
/// rest gives one.
fn object(fields: &Struct) -> New<'_> {
    let written = fields
        .fields
        .iter()
        .map(|field| {
            New::Array(vec![
                New::String(&field.name),
                ty(&field.ty),
                New::Bool(field.required),
            ])
        })
        .collect();
    let mut members = vec![("fields", New::Array(written))];
    if let Rest::Typed(rest) = &fields.rest {
        members.push(("rest", ty(rest)));
    }
    New::Object(members)
}

/// `written` as the table writes it.
fn ty(written: &Type) -> New<'_> {
    match written {
        Type::Any => New::String("any"),
        Type::Null => New::String("null"),
        Type::Boolean => New::String("boolean"),
        Type::Integer(_) => New::String("integer"),
        Type::Number(_) => New::String("number"),
        Type::String(_) => New::String("string"),
        Type::Enum(values) => one("enum", New::Array(values.iter().map(constant).collect())),
        Type::List(item) => one("list", ty(item)),
        Type::Tuple(items) => one("tuple", New::Array(items.iter().map(ty).collect())),
        Type::Map(member) => one("map", ty(member)),
        Type::Nullable(inner) => one("nullable", ty(inner)),
        Type::Named(name) => one("ref", New::String(name)),
        Type::Inline(inline) => one("shape", shape(inline)),
    }
}

/// `value` as JSON writes it.
fn constant(value: &Constant) -> New<'_> {
    match value {
        Constant::Null => New::Null,
        Constant::Bool(value) => New::Bool(*value),
        Constant::Number(written) => New::Number(written),
        Constant::String(text) => New::String(text),
    }
}

/// An object of the one member `name`, of `value`.
fn one<'a>(name: &'a str, value: New<'a>) -> New<'a> {
    New::Object(vec![(name, value)])
}
