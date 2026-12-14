//! A client in TypeScript: `client.ts`, the operations sent through
//! `fetch`, beside the types.

use lunarlight_codegen::{Casing, Language, Place, Writer};

use super::{Call, HEADER, Piece, Source, literal, named};

/// What `client.ts` holds before its operations: the shape of `fetch` and
/// the error.
const OPENING: &str = r#"/** What sends a request: `fetch`, or a function of its shape. */
export type Fetch = (input: string, init: RequestInit) => Promise<Response>;

/**
 * An answer whose status is not a success, with its body: a problem, as
 * RFC 9457 writes one.
 */
export class ClientError extends Error {
  /** Its status. */
  readonly status: number;
  /** Its body. */
  readonly body: string;

  constructor(status: number, body: string) {
    super(`the service answered ${status}`);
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

/// The files of the client of `calls`: `client.ts`, and `types/index.ts`
/// where `untyped`, the contract naming no type.
pub(super) fn files(calls: &[Call<'_>], untyped: bool) -> Vec<Source> {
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
    if operation.answer.is_some() {
        writer.line(&format!("return (await _answer.json()) as {answer};"));
    }
    writer.close("}");
}
