//! A client in TypeScript: `client.ts`, the operations sent through
//! `fetch`, beside the types.

use lunarlight_codegen::{Casing, Language, Opened, Place, Writer};
use lunarlight_json::{Indent, LineEnd, New};
use lunarlight_schema::{Constant, Model, Rest, Shape, Struct, Type};

use super::{Answered, Call, HEADER, Piece, Source, doc, literal, named};
use crate::carrier::Carrier;
use crate::operation::{Held, Refusal};

/// What `client.ts` holds before its operations: the shape of `fetch` and
/// the error.
const OPENING: &str = r#"/** What sends a request: `fetch`, or a function of its shape. */
export type Fetch = (input: string, init: RequestInit) => Promise<Response>;

/** One place of a request's body that is off its type. */
export interface InvalidPlace {
  /** Its JSON Pointer in the body. */
  readonly pointer: string;
  /** The keyword of the type's schema it does not meet there. */
  readonly reason: string;
}

/**
 * The places of a request's body that are off its type, as the problem of
 * a `422` names them.
 */
export interface Invalid {
  /** Each place the answer names. */
  readonly errors: readonly InvalidPlace[];
  /** Whether the body is off at more places than the answer names. */
  readonly cut: boolean;
}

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

  /**
   * The places of the request's body that are off its type, where the
   * answer's body is a problem that names them in `errors` and
   * `errors_cut`, and `undefined` where it is not.
   */
  invalid(): Invalid | undefined {
    let problem: unknown;
    try {
      problem = JSON.parse(this.body);
    } catch {
      return undefined;
    }
    if (typeof problem !== "object" || problem === null) {
      return undefined;
    }
    const { errors, errors_cut: cut } = problem as { errors?: unknown; errors_cut?: unknown };
    if (!Array.isArray(errors) || typeof cut !== "boolean") {
      return undefined;
    }
    const places: InvalidPlace[] = [];
    for (const place of errors as unknown[]) {
      if (typeof place !== "object" || place === null) {
        return undefined;
      }
      const { pointer, reason } = place as { pointer?: unknown; reason?: unknown };
      if (typeof pointer !== "string" || typeof reason !== "string") {
        return undefined;
      }
      places.push({ pointer, reason });
    }
    return { errors: places, cut };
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

/// The client of a guarded contract, which holds the credential in a
/// private field, which nothing prints.
const GUARDED: &str = r#"/**
 * The service's operations, each sent with its `fetch` to its address, and
 * each but a public one with its credential.
 */
export class Client {
  readonly #base: string;
  readonly #fetch: Fetch;
  readonly #credential: string | undefined;

  /**
   * A client of the service at `base`, which sends each request with
   * `fetch`, and each but a public one with `credential`, where it is
   * given.
   */
  constructor(
    base: string,
    fetch: Fetch = (input, init) => globalThis.fetch(input, init),
    credential?: string,
  ) {
    this.#base = base.replace(/\/+$/u, "");
    this.#fetch = fetch;
    this.#credential = credential;
  }

  /** The header of the credential, where the client holds one. */
  #credentialed(): Record<string, string> {
    if (this.#credential === undefined) {
      return {};
    }"#;

/// Writes what `client.ts` holds before its operations: the shape of
/// `fetch`, the error, of a refusal among `refused` where the contract
/// names any, and the client's fields and constructor, of a credential
/// sent as `carrier` says where the contract has one; and leaves the
/// client's class open.
fn opening(writer: &mut Writer, carrier: Option<&Carrier>, refused: &[&Refusal]) {
    let opening = if refused.is_empty() {
        OPENING.to_owned()
    } else {
        let codes: Vec<String> = refused
            .iter()
            .map(|refusal| literal(Language::TypeScript, &refusal.code))
            .collect();
        let union = format!(
            "{REFUSAL_DOC}\nexport type Refusal = {};\n\n{REFUSED_ERROR}",
            codes.join(" | ")
        );
        OPENING.replace(CLIENT_ERROR, &union)
    };
    let Some(carrier) = carrier else {
        writer.line(&opening);
        writer.indent();
        return;
    };
    let (start, _) = opening.split_at(opening.find(CLASS).unwrap_or(opening.len()));
    writer.line(start.trim_end());
    writer.blank();
    writer.line(GUARDED);
    writer.indent().indent();
    let name = carrier.header_name();
    let bare = !name.starts_with(|first: char| first.is_ascii_digit())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let key = if bare {
        name.to_owned()
    } else {
        literal(Language::TypeScript, name)
    };
    let value = if carrier.is_bearer() {
        "`Bearer ${this.#credential}`"
    } else {
        "this.#credential"
    };
    writer.line(&format!("return {{ {key}: {value} }};"));
    writer.close("}");
}

/// What a client of an operation that hands its answer over unread
/// writes: the answer, and how one is made.
const STREAMED: &str = r#"/** An answer whose body is handed over unread, as `fetch` streams it. */
export interface Opened {
  /** Its status, a success. */
  readonly status: number;
  /** Its headers. */
  readonly headers: Headers;
  /** Its content type, where the answer says it. */
  readonly contentType: string | undefined;
  /** The name of the file its body is, as its `content-disposition` gives it, where it does. */
  readonly fileName: string | undefined;
  /** Its body, as `fetch` streams it. */
  readonly body: ReadableStream<Uint8Array> | null;
}

/** The answer `answer`, its body unread. */
function _opened(answer: Response): Opened {
  return {
    status: answer.status,
    headers: answer.headers,
    contentType: answer.headers.get("content-type") ?? undefined,
    fileName: _fileName(answer.headers),
    body: answer.body,
  };
}"#;

/// What a client of an operation that answers with a stream of events
/// writes: the stream, and how one is made.
const EVENTS: &str = r#"/**
 * A stream of server-sent events, each one's data JSON of `E`, handed over
 * unread: how heartbeats and resuming are read is the caller's own.
 */
export interface Events<E> {
  /** The answer, whose body is the stream. */
  readonly opened: Opened;
  /** The data of one event, read as JSON of its type, or a `ClientError` where it is not one. */
  read(data: string): E;
}

/** The stream of events of `answer`, each one's data of the type `name`. */
function _events<E>(answer: Response, name: string): Events<E> {
  return {
    opened: _opened(answer),
    read(data: string): E {
      let value: unknown;
      try {
        value = JSON.parse(data);
      } catch {
        value = undefined;
      }
      if (value === undefined || !_holds({ ref: name }, value)) {
        throw new ClientError(answer.status, data, "the event is not of its type");
      }
      return value as E;
    },
  };
}"#;

/// What a client of an operation that answers with a file in memory
/// writes: the file, and how one is read.
const DOWNLOAD: &str = r#"/** A file the service answered with, held in memory. */
export interface Download {
  /** Its name, as its `content-disposition` gives it, where it does. */
  readonly name: string | undefined;
  /** Its content type, where the answer says it. */
  readonly contentType: string | undefined;
  /** Its bytes. */
  readonly bytes: Uint8Array;
}

/** The file of `answer`, read whole. */
async function _download(answer: Response): Promise<Download> {
  return {
    name: _fileName(answer.headers),
    contentType: answer.headers.get("content-type") ?? undefined,
    bytes: new Uint8Array(await answer.arrayBuffer()),
  };
}"#;

/// What a client of an operation that answers with a file, or hands its
/// answer over unread, writes: how it reads the name of a file.
const FILE_NAME: &str = r#"/**
 * The name of a file, as the header `content-disposition` among `headers`
 * gives it: `filename*`, in UTF-8 and escaped as RFC 8187 writes it, before
 * `filename`.
 */
function _fileName(headers: Headers): string | undefined {
  const disposition = headers.get("content-disposition");
  if (disposition === null) {
    return undefined;
  }
  const parameter = (key: string): string | undefined => {
    for (const part of disposition.split(";")) {
      const at = part.indexOf("=");
      if (at !== -1 && part.slice(0, at).trim().toLowerCase() === key) {
        return part.slice(at + 1).trim();
      }
    }
    return undefined;
  };
  const extended = parameter("filename*");
  const at = extended?.indexOf("''") ?? -1;
  if (extended !== undefined && at !== -1 && extended.slice(0, at).toLowerCase() === "utf-8") {
    try {
      return decodeURIComponent(extended.slice(at + 2));
    } catch {
      // An escape that is not UTF-8 leaves the plain name to say it.
    }
  }
  return parameter("filename")?.replace(/^"+|"+$/g, "");
}"#;

/// What the function of `call` throws where the service does not answer
/// with a success it names: an error of the refusal its problem says,
/// where the operation names any, and of the status otherwise.
fn failed(call: &Call<'_>) -> String {
    let refusals = &call.operation.refusals;
    if refusals.is_empty() {
        return "throw new ClientError(_answer.status, await _answer.text());".to_owned();
    }
    let codes: Vec<String> = refusals
        .iter()
        .map(|refusal| literal(Language::TypeScript, &refusal.code))
        .collect();
    format!("throw await _refused(_answer, [{}]);", codes.join(", "))
}

/// The error of [`OPENING`], to the end of its constructor, which a
/// contract that names a refusal writes as [`REFUSED_ERROR`].
const CLIENT_ERROR: &str = r#"/**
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
  }"#;

/// The doc of the union of every code of a refusal.
const REFUSAL_DOC: &str = "/** Each problem an operation of the service names, by its code. */";

/// The error of a contract that names a refusal, to the end of its
/// constructor, which holds the one its problem says.
const REFUSED_ERROR: &str = r#"/**
 * An answer whose status is not a success, or whose body is not of its
 * type, with its status and its body: a problem, as RFC 9457 writes one,
 * where it is not a success, and the refusal its `code` says, where the
 * operation names it.
 */
export class ClientError extends Error {
  /** Its status. */
  readonly status: number;
  /** Its body. */
  readonly body: string;
  /** The refusal its problem's `code` says, where the operation names it. */
  readonly refusal: Refusal | undefined;

  constructor(
    status: number,
    body: string,
    message = `the service answered ${status}`,
    refusal?: Refusal,
  ) {
    super(message);
    this.name = "ClientError";
    this.status = status;
    this.body = body;
    this.refusal = refusal;
  }"#;

/// The function that tells a refusal an operation names from any other
/// error.
const REFUSED: &str = r"/**
 * The error of `answer`, which is not a success the operation names: of the
 * refusal among `named` its problem's `code` says, where its status is an
 * error's.
 */
async function _refused(answer: Response, named: readonly Refusal[]): Promise<ClientError> {
  const body = await answer.text();
  let code: unknown;
  try {
    code = (JSON.parse(body) as { code?: unknown }).code;
  } catch {
    code = undefined;
  }
  const refusal = answer.status >= 400 ? named.find((each) => each === code) : undefined;
  return refusal === undefined
    ? new ClientError(answer.status, body)
    : new ClientError(answer.status, body, `the service refused the request: ${refusal}`, refusal);
}";

/// Where the client's class starts in [`OPENING`], which a guarded
/// contract's client writes otherwise.
const CLASS: &str = "/** The service's operations";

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
const QUERY: &str = r#"/** The query of each value of `pairs` that is given, each a pair of its own. */
function _query(pairs: [string, string | readonly string[] | undefined][]): string {
  const given: string[] = [];
  for (const [name, value] of pairs) {
    const values = typeof value === "string" ? [value] : (value ?? []);
    for (const each of values) {
      given.push(_encoded(name) + "=" + _encoded(each));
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
  | { tag: string; variants: Record<string, _Shape>@OPEN@ }
  | { anyOf: _Type[]@KNOWN@ }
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
@TAGGED@
  }
  if ("anyOf" in shape) {
@UNTAGGED@
  }
  return _holds(shape.alias, value);
}

/**
 * The body of `answer` read as JSON of the type `name`, or of a list of
 * it where it is `listed`, or a `ClientError` where it is not one.
 */
async function _answered(answer: Response, name: string, listed = false): Promise<unknown> {
  const text = await answer.text();
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    value = undefined;
  }
  const type: _Type = listed ? { list: { ref: name } } : { ref: name };
  if (value === undefined || !_holds(type, value)) {
    throw new ClientError(answer.status, text, "the answer is not of its type");
  }
  return value;
}"#;

/// What a shape and its check say of a union that is open, beside what they
/// say where none is: each a place in [`SHAPES`] and [`CHECKS`], its text in
/// a client whose types are closed, and in one whose types are open.
const OPENED: [(&str, &str, &str); 4] = [
    ("@OPEN@", "", "; open?: true"),
    ("@KNOWN@", "", "; known?: string[]"),
    (
        "@TAGGED@",
        "    return variant !== undefined && _fits(variant, value, shape.tag);",
        r#"    return variant === undefined
      ? shape.open === true && typeof chosen === "string"
      : _fits(variant, value, shape.tag);"#,
    ),
    (
        "@UNTAGGED@",
        "    return shape.anyOf.some((type) => _holds(type, value));",
        r#"    const members = _isObject(value) ? Object.keys(value) : [value];
    const key = members.length === 1 ? members[0] : undefined;
    const other = shape.known !== undefined && typeof key === "string" && !shape.known.includes(key);
    return other || shape.anyOf.some((type) => _holds(type, value));"#,
    ),
];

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
/// no type. `opened` is which of the types are open, where any may be.
pub(super) fn files(
    calls: &[Call<'_>],
    model: Option<&Model>,
    opened: Option<&Opened<'_>>,
    untyped: bool,
    carrier: Option<&Carrier>,
    refused: &[&Refusal],
) -> Vec<Source> {
    let said = |text: &str| {
        OPENED
            .iter()
            .fold(text.to_owned(), |text, (at, closed, open)| {
                text.replace(at, if opened.is_some() { open } else { closed })
            })
    };
    let mut client = Writer::new(Language::TypeScript);
    client.comment(HEADER);
    client.blank();
    client.line(r#"import type * as _types from "./types/index.js";"#);
    client.blank();
    opening(&mut client, carrier, refused);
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
    if !refused.is_empty() {
        client.blank();
        client.line(REFUSED);
    }
    if calls.iter().any(|call| call.operation.body.is_some()) {
        client.blank();
        client.line(WRITE);
    }
    if let Some(model) = model
        && calls.iter().any(Call::answered)
    {
        client.blank();
        client.line(&said(SHAPES));
        client.blank();
        client.doc("Each type of the contract, by its name.");
        client.line(&format!(
            "const _TYPES: Record<string, _Shape> = {};",
            Table { opened }.of(model)
        ));
        client.blank();
        client.line(&said(CHECKS));
    }
    if calls.iter().any(Call::streamed) {
        client.blank();
        client.line(STREAMED);
    }
    if calls.iter().any(|call| call.events().is_some()) {
        client.blank();
        client.line(EVENTS);
    }
    if calls.iter().any(|call| call.file() == Some(Held::Memory)) {
        client.blank();
        client.line(DOWNLOAD);
    }
    if calls
        .iter()
        .any(|call| call.file().is_some() || call.streamed())
    {
        client.blank();
        client.line(FILE_NAME);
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
    if let Some(doc) = doc(operation, |said| format!("@deprecated {said}")) {
        writer.doc(&doc);
    }
    let typed = |name: &str, mark: &str| {
        let ty = if call.repeated(name) {
            "readonly string[]"
        } else {
            "string"
        };
        format!("{}{mark}: {ty}", variable(name))
    };
    let mut parameters: Vec<String> = call
        .path
        .iter()
        .chain(&call.required)
        .map(|name| typed(name, ""))
        .collect();
    if let Some(body) = &call.body {
        parameters.push(if call.body_listed {
            format!("body: readonly _types.{body}[]")
        } else {
            format!("body: _types.{body}")
        });
    }
    parameters.extend(call.optional.iter().map(|name| typed(name, "?")));
    let answer = answer_type(call);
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
    let accept = format!("accept: {}", literal(Language::TypeScript, call.accept()));
    let mut headers = vec![accept.as_str()];
    if operation.body.is_some() {
        headers.push(r#""content-type": "application/json""#);
    }
    if call.guarded {
        headers.push("...this.#credentialed()");
    }
    writer.line(&format!("headers: {{ {} }},", headers.join(", ")));
    if operation.body.is_some() {
        writer.line("body: _json(body),");
    }
    writer.close("});");
    writer.open("if (!_answer.ok) {");
    writer.line(&failed(call));
    writer.close("}");
    returned(writer, call);
    writer.close("}");
}

/// The type the method of `call` answers with: the type of its one
/// success, or an object of the status and the body of each of several.
fn answer_type(call: &Call<'_>) -> String {
    if let Some((_, event)) = call.events() {
        return format!("Events<_types.{event}>");
    }
    match call.file() {
        Some(Held::Memory) => return "Download".to_owned(),
        Some(Held::Stream) => return "Opened".to_owned(),
        None => {}
    }
    if let Some(single) = call.single() {
        return typed(single).unwrap_or_else(|| "void".to_owned());
    }
    let each: Vec<String> = call
        .answers
        .iter()
        .map(|answered| match typed(answered) {
            Some(body) => format!("{{ status: {}; body: {body} }}", answered.status),
            None => format!("{{ status: {} }}", answered.status),
        })
        .collect();
    each.join(" | ")
}

/// The type of the body `answered` answers with, where it answers with
/// one of a type: the type, or an array of it where it answers with a list.
fn typed(answered: &Answered<'_>) -> Option<String> {
    let (_, answer) = answered.answer.as_ref()?;
    let listed = if answered.listed { "[]" } else { "" };
    Some(format!("_types.{answer}{listed}"))
}

/// What reads the body of `_answer` as `answered` answers with it, where
/// it answers with one of a type: checked against the table of the types,
/// as a list of its type where it answers with one.
fn read(answered: &Answered<'_>) -> Option<String> {
    let (name, _) = answered.answer.as_ref()?;
    let listed = if answered.listed { ", true" } else { "" };
    Some(format!(
        "(await _answered(_answer, {}{listed})) as {}",
        literal(Language::TypeScript, name),
        typed(answered)?
    ))
}

/// Writes what the method of `call` returns, from `_answer`.
fn returned(writer: &mut Writer, call: &Call<'_>) {
    if let Some((name, written)) = call.events() {
        writer.line(&format!(
            "return _events<_types.{written}>(_answer, {});",
            literal(Language::TypeScript, name)
        ));
        return;
    }
    match call.file() {
        Some(Held::Memory) => {
            writer.line("return await _download(_answer);");
            return;
        }
        Some(Held::Stream) => {
            writer.line("return _opened(_answer);");
            return;
        }
        None => {}
    }
    if let Some(single) = call.single() {
        if let Some(read) = read(single) {
            writer.line(&format!("return {read};"));
        }
        return;
    }
    writer.open("switch (_answer.status) {");
    for answered in &call.answers {
        let status = answered.status;
        writer.line(&format!("case {status}:"));
        writer.indent();
        let line = match read(answered) {
            Some(read) => format!("return {{ status: {status}, body: {read} }};"),
            None => format!("return {{ status: {status} }};"),
        };
        writer.line(&line);
        writer.dedent();
    }
    writer.line("default:");
    writer.indent();
    writer.line(&failed(call));
    writer.dedent();
    writer.close("}");
}

/// The table of a model's types, which says of each that is open what it
/// holds beside what the model says.
struct Table<'a> {
    opened: Option<&'a Opened<'a>>,
}

impl Table<'_> {
    /// The table of `model`'s types, each by its name, as `_holds` and
    /// `_fits` read it: TypeScript keeps no type when it runs, so the client
    /// carries what each is made of.
    fn of(&self, model: &Model) -> String {
        let types = model
            .definitions()
            .iter()
            .map(|definition| (definition.name.as_str(), self.shape(&definition.shape)))
            .collect();
        New::Object(types).indented(Indent::Spaces(2), LineEnd::Lf)
    }

    /// `made` as the table writes it.
    ///
    /// The model was read within the limits of a document's depth, so the
    /// calls are as deep as the limits let a schema be.
    fn shape<'s>(&'s self, made: &'s Shape) -> New<'s> {
        let known = self.opened.and_then(|opened| opened.known(made));
        match made {
            Shape::Struct(fields) => self.object(fields),
            Shape::Tagged(tagged) => {
                let variants = tagged
                    .variants
                    .iter()
                    .map(|variant| (variant.value.as_str(), self.object(&variant.fields)))
                    .collect();
                let mut members = vec![
                    ("tag", New::String(&tagged.tag)),
                    ("variants", New::Object(variants)),
                ];
                members.extend(known.map(|_| ("open", New::Bool(true))));
                New::Object(members)
            }
            Shape::Untagged(types) => {
                let options = types.iter().map(|ty| self.ty(ty)).collect();
                let mut members = vec![("anyOf", New::Array(options))];
                members.extend(known.map(|keys| {
                    let keys = keys.iter().map(|key| New::String(key)).collect();
                    ("known", New::Array(keys))
                }));
                New::Object(members)
            }
            Shape::Alias(aliased) => one("alias", self.ty(aliased)),
        }
    }

    /// The fields of `fields`, each its name in the JSON, its type and
    /// whether it is required, and the type of every other member where its
    /// rest gives one.
    fn object<'s>(&'s self, fields: &'s Struct) -> New<'s> {
        let written = fields
            .fields
            .iter()
            .map(|field| {
                New::Array(vec![
                    New::String(&field.name),
                    self.ty(&field.ty),
                    New::Bool(field.required),
                ])
            })
            .collect();
        let mut members = vec![("fields", New::Array(written))];
        if let Rest::Typed(rest) = &fields.rest {
            members.push(("rest", self.ty(rest)));
        }
        New::Object(members)
    }

    /// `written` as the table writes it, a closed set of strings that is
    /// opened as any string.
    fn ty<'s>(&'s self, written: &'s Type) -> New<'s> {
        match written {
            Type::Any => New::String("any"),
            Type::Null => New::String("null"),
            Type::Boolean => New::String("boolean"),
            Type::Integer(_) => New::String("integer"),
            Type::Number(_) => New::String("number"),
            Type::String(_) => New::String("string"),
            Type::Enum(values) if self.opened.is_some_and(|opened| opened.holds_any(written)) => {
                let string = New::String("string");
                if values.contains(&Constant::Null) {
                    one("nullable", string)
                } else {
                    string
                }
            }
            Type::Enum(values) => one("enum", New::Array(values.iter().map(constant).collect())),
            Type::List(item) => one("list", self.ty(item)),
            Type::Tuple(items) => one(
                "tuple",
                New::Array(items.iter().map(|item| self.ty(item)).collect()),
            ),
            Type::Map(member) => one("map", self.ty(member)),
            Type::Nullable(inner) => one("nullable", self.ty(inner)),
            Type::Named(name) => one("ref", New::String(name)),
            Type::Inline(inline) => one("shape", self.shape(inline)),
        }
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
