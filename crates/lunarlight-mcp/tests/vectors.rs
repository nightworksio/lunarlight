//! The shared vectors of `vectors/mcp/`, run through this crate.
//!
//! They hold the revision a server settles on, whole sessions message by
//! message, servers that are refused as they are built, the lines of the
//! stdio transport, and the requests, the session ids and the streams of
//! the HTTP transport.
//!
//! # The shapes
//!
//! A `server` is `{ "name", "version", "title", "instructions",
//! "changing", "limits", "tools", "resources", "templates", "prompts" }`,
//! all but the first two left out where it has none. `limits` holds any of
//! the bounds by the name of its setter. A tool is `{ "name", "input",
//! "formats", "output", "title", "description", "hints" }`, its schemas as
//! JSON text, `formats` true where a call is held to those of its input,
//! and its hints as any of `{ "read_only", "destructive", "idempotent",
//! "open_world" }`, each true or false; a resource or a template `{ "uri",
//! "name", "title", "description", "mime" }`; a prompt `{ "name", "title", "description", "arguments" }`
//! with each argument as `{ "name", "description", "required" }`.
//!
//! - `negotiate/…`: `input` is `{ "requested" }`, and `expect` is `{ "ok":
//!   <the revision settled on> }`.
//! - `session/…`: `input` is `{ "server", "resumed", "lines", "steps" }`,
//!   with `resumed` as `{ "revision", "phase" }` where the session is taken up
//!   and not new, and `lines` true where it is on a transport of lines, as
//!   `Session::on_lines` is. Each step is one of `{ "receive": <a message> }`,
//!   `{ "answer": { "ticket", "outcome" } }`, `{ "progress": { "ticket",
//!   "progress", "total", "message" } }` and, with a list's name,
//!   `{ "list_changed" }`, and `expect` is `{ "ok": [...] }` with an
//!   answer for each.
//!   A message received answers `{ "steps", "phase", "pending" }`, each of
//!   its steps as `{ "reply" }`, `{ "ask": { "ticket", "progress", … } }`
//!   with one of `tool` (`{ "name", "arguments" }`), `resource` (`{ "uri"
//!   }`) and `prompt` (`{ "name", "arguments" }`, each argument a pair), or
//!   `{ "cancelled": <a ticket> }`. Every other step answers `{ "reply" }`,
//!   the message to write or `null`, or `{ "error", "detail" }`.
//!   An outcome is `"failed"`, `"not_found"`, `{ "tool": { "content",
//!   "structured", "failed" } }`, `{ "resource": [...] }` or `{ "prompt":
//!   { "description", "messages" } }` with each message as `{ "role",
//!   "content" }`. A block of content is `{ "text" }`, `{ "image", "mime"
//!   }` or `{ "audio", "mime" }` with the bytes in base64, `{ "link": {
//!   "uri", "name", "mime" } }` or `{ "embedded": <contents> }`, and
//!   contents are `{ "uri", "mime", "text" }` or `{ "uri", "mime", "blob" }`
//!   with the bytes in base64.
//! - `exchange/…`: `input` is `{ "server", "headers", "body", "steps" }`,
//!   the server also with `fresh_ms` and `shared`, and each header a pair.
//!   `expect` is `{ "ok": { "passed": true } }`, `{ "ok": { "status",
//!   "reply" } }`, or `{ "ok": { "ask", "steps" } }`: the question as a
//!   session's, without a ticket, and an answer for each step, one of
//!   `{ "answer": <an outcome> }` and `{ "progress": { "progress", "total",
//!   "message" } }`, as a session's steps are answered.
//! - `refused/…`: `input` is `{ "server" }`, and `expect` is `{ "error" }`,
//!   how the server is refused as it is built, with the schema reader's
//!   word beside it as `detail` where the refusal has one.
//! - `stdio/read/…`: `input` is `{ "bytes", "chunks", "finish" }`, the
//!   bound of a line, the input in hexadecimal as it came, and whether it
//!   ended; `expect` is `{ "ok": [...] }`, each line as `{ "line" }` or
//!   `{ "error", "reply" }` with the reply a refused line is answered with.
//! - `stdio/write/…`: `input` is `{ "message" }`, and `expect` is `{ "ok":
//!   <the line> }` or `{ "error" }`.
//! - `http/judge/…`: `input` is `{ "origins", "stateless", "method",
//!   "headers" }`, each header a pair, and `expect` is `{ "ok": { "entry",
//!   "session", "stated", "revision", "resume" } }`, the entry as `post`,
//!   `exchange`, `listen` or `end`, or `{ "ok": { "refused", "status",
//!   "allow", "body" } }`, the kind of the refusal and the answer the gate
//!   gives it.
//! - `http/begins/…`: `input` is `{ "body", "bytes" }`, and `expect` is
//!   `{ "ok": <whether the body begins a session> }`.
//! - `http/exchange/…`: `input` is `{ "headers", "body", "bytes" }`, the
//!   headers of a post, and `expect` is `{ "ok": <whether an exchange
//!   answers it> }`.
//! - `http/session-id/…`: `input` is `{ "draw": <random bytes in
//!   hexadecimal> }` or `{ "read": <a text> }`, and `expect` is `{ "ok":
//!   <the id> }` or `{ "error" }`.
//! - `http/stream/…`: `input` is `{ "number", "limits", "state", "steps"
//!   }`, a stream restored from `state` where that is given, and each step
//!   one of `{ "prime": <a revision> }`, `{ "event": <a message> }`,
//!   `{ "replay": <an event id> }`, `{ "retry_ms" }` and `{ "expose": true
//!   }`. `expect` is `{ "ok": [...] }`, each step's answer as `{ "ok" }`,
//!   what it wrote, or `{ "error" }`, or `{ "error" }` alone where the
//!   state is refused.
//!
//! # Where the cases come from
//!
//! Each message a client sends is written as the published revisions of
//! the Model Context Protocol show it, and each answer was worked out by
//! hand from the revision's text: its lifecycle, its transports and its
//! pages on tools, resources, prompts, pagination, cancellation, progress
//! and ping. Where a revision leaves a choice to the server, the answer is
//! the one this crate documents.

#[cfg(test)]
#[path = "vectors/given.rs"]
mod given;

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_http::{Headers, Method};
    use lunarlight_mcp::http::{self, Entry, EventId, Gate, Mirrored, SessionId, Stream};
    use lunarlight_mcp::{
        Error, Exchange, List, Opened, Phase, Revision, Session, Step, Ticket, stdio,
    };
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::vectors::{Vector, unhex};
    use serde_json::{Value as Json, json};

    use super::given::{each, limits, outcome, question, server, text, word};

    fn revision(name: &str) -> Revision {
        Revision::named(name).unwrap_or_else(|| panic!("{name}: no revision"))
    }

    fn refusal(error: &Error) -> Json {
        json!({ "error": error.kind(), "detail": error.detail() })
    }

    fn replied(answer: Result<Option<String>, Error>) -> Json {
        match answer {
            Ok(reply) => json!({ "reply": reply }),
            Err(error) => refusal(&error),
        }
    }

    fn stepped(step: &Step) -> Json {
        match step {
            Step::Reply(reply) => json!({ "reply": reply }),
            Step::Cancelled(ticket) => json!({ "cancelled": ticket.number() }),
            Step::Ask(asked) => {
                let mut ask = question(asked.ask(), asked.wants_progress());
                ask["ticket"] = json!(asked.ticket().number());
                json!({ "ask": ask })
            }
        }
    }

    fn pairs(given: &Json) -> Headers {
        Headers::received(each(given, "headers").map(|pair| {
            (
                pair[0].as_str().unwrap().to_owned(),
                pair[1].as_str().unwrap().to_owned(),
            )
        }))
    }

    fn exchange(given: &Json) -> Json {
        let server = server(&given["server"]).unwrap();
        let mirrored = Mirrored::of(&pairs(given));
        let mut exchange = match Exchange::open(&server, &mirrored, word(given, "body")) {
            Opened::Passed => return json!({ "ok": { "passed": true } }),
            Opened::Reply { status, reply } => {
                return json!({ "ok": { "status": status, "reply": reply } });
            }
            Opened::Ask(exchange) => exchange,
            _ => panic!("what a post comes to that this runner does not know"),
        };
        let ask = question(exchange.ask(), exchange.wants_progress());
        let steps: Vec<Json> = each(given, "steps")
            .map(|step| {
                if let Some(given) = step.get("answer") {
                    replied(exchange.answer(&server, &outcome(given)).map(Some))
                } else {
                    let told = &step["progress"];
                    let total = told.get("total").and_then(Json::as_f64);
                    let came = told["progress"].as_f64().unwrap();
                    replied(exchange.progress(came, total, text(told, "message")))
                }
            })
            .collect();
        json!({ "ok": { "ask": ask, "steps": steps } })
    }

    fn exchanges(given: &Json) -> Json {
        let entry = Gate::new().judge(Method::Post, &pairs(given)).unwrap();
        let exchange = entry.exchange(word(given, "body"), limits(Some(given)));
        json!({ "ok": exchange.is_some() })
    }

    fn session(given: &Json) -> Json {
        let server = server(&given["server"]).unwrap();
        let mut session = match given.get("resumed") {
            Some(resumed) => {
                let phase = match word(resumed, "phase") {
                    "ready" => Phase::Ready,
                    "greeted" => Phase::Greeted,
                    _ => Phase::New,
                };
                Session::resumed(revision(word(resumed, "revision")), phase)
            }
            None if given.get("lines") == Some(&json!(true)) => Session::on_lines(),
            None => Session::new(),
        };
        let ticket = |given: &Json| Ticket::of(given["ticket"].as_u64().unwrap());
        let answers: Vec<Json> = each(given, "steps")
            .map(|step| {
                if let Some(message) = text(step, "receive") {
                    let steps: Vec<Json> = session
                        .receive(&server, message)
                        .iter()
                        .map(stepped)
                        .collect();
                    json!({
                        "steps": steps,
                        "phase": session.phase().name(),
                        "pending": session.pending(),
                    })
                } else if let Some(answer) = step.get("answer") {
                    let outcome = outcome(&answer["outcome"]);
                    replied(session.answer(&server, ticket(answer), &outcome))
                } else if let Some(told) = step.get("progress") {
                    let total = told.get("total").and_then(Json::as_f64);
                    let came = told["progress"].as_f64().unwrap();
                    replied(session.progress(ticket(told), came, total, text(told, "message")))
                } else {
                    let name = word(step, "list_changed");
                    let list = List::ALL.into_iter().find(|list| list.name() == name);
                    json!({ "reply": session.list_changed(&server, list.unwrap()) })
                }
            })
            .collect();
        json!({ "ok": answers })
    }

    fn read(given: &Json) -> Json {
        let mut lines = stdio::Lines::new(limits(Some(given)));
        let mut read = Vec::new();
        for chunk in each(given, "chunks") {
            read.extend(lines.feed(&unhex(chunk.as_str().unwrap()).unwrap()));
        }
        if given["finish"] == json!(true) {
            read.extend(lines.finish());
        }
        let read: Vec<Json> = read
            .into_iter()
            .map(|line| match line {
                Ok(line) => json!({ "line": line }),
                Err(error) => json!({ "error": error.kind(), "reply": stdio::refused(&error) }),
            })
            .collect();
        json!({ "ok": read })
    }

    fn judge(given: &Json) -> Json {
        let mut gate = Gate::new();
        for origin in each(given, "origins") {
            gate = gate.origin(origin.as_str().unwrap());
        }
        if given.get("stateless") == Some(&json!(true)) {
            gate = gate.stateless();
        }
        let method = match word(given, "method") {
            "GET" => Method::Get,
            "POST" => Method::Post,
            "DELETE" => Method::Delete,
            "PUT" => Method::Put,
            "PATCH" => Method::Patch,
            _ => Method::Head,
        };
        match gate.judge(method, &pairs(given)) {
            Ok(Entry::Exchange(_)) => json!({ "ok": {
                "entry": "exchange",
                "session": null,
                "stated": null,
                "revision": null,
                "resume": null,
            } }),
            Ok(entry) => {
                let (kind, named, resume) = match &entry {
                    Entry::Post(named) => ("post", named, None),
                    Entry::Listen { named, resume } => ("listen", named, *resume),
                    Entry::End(named) => ("end", named, None),
                    _ => panic!("an entry this runner does not know"),
                };
                json!({ "ok": {
                    "entry": kind,
                    "session": named.session().map(SessionId::expose),
                    "stated": named.stated().map(Revision::name),
                    "revision": named.revision().name(),
                    "resume": resume.map(|id| id.to_string()),
                } })
            }
            Err(error) => {
                let answer = gate.refused(&error);
                let allow = answer
                    .headers
                    .get("allow")
                    .map(|allow| allow.expose().to_string());
                json!({ "ok": {
                    "refused": error.kind(),
                    "status": answer.status,
                    "allow": allow,
                    "body": String::from_utf8(answer.body.unwrap()).unwrap(),
                } })
            }
        }
    }

    fn stream(given: &Json) -> Json {
        let limits = limits(given.get("limits"));
        let mut stream = match text(given, "state") {
            Some(state) => match Stream::restore(state, limits) {
                Ok(stream) => stream,
                Err(error) => return json!({ "error": error.kind() }),
            },
            None => Stream::new(
                u32::try_from(given["number"].as_u64().unwrap()).unwrap(),
                limits,
            ),
        };
        let answered = |answer: Result<Json, Error>| match answer {
            Ok(wrote) => json!({ "ok": wrote }),
            Err(error) => json!({ "error": error.kind() }),
        };
        let answers: Vec<Json> = each(given, "steps")
            .map(|step| {
                if let Some(name) = text(step, "prime") {
                    answered(stream.prime(revision(name)).map(|wrote| json!(wrote)))
                } else if let Some(message) = text(step, "event") {
                    answered(stream.event(message).map(|wrote| json!(wrote)))
                } else if let Some(last) = text(step, "replay") {
                    let last = EventId::read(last);
                    answered(
                        last.and_then(|last| stream.replay(last))
                            .map(|wrote| json!(wrote)),
                    )
                } else if let Some(wait) = step.get("retry_ms").and_then(Json::as_u64) {
                    answered(http::retry(Duration::from_millis(wait)).map(|wrote| json!(wrote)))
                } else {
                    json!({ "ok": stream.expose() })
                }
            })
            .collect();
        json!({ "ok": answers })
    }

    fn session_id(given: &Json) -> Json {
        let id = match text(given, "draw") {
            Some(bytes) => SessionId::draw(&FakeRandom::of(unhex(bytes).unwrap())),
            None => SessionId::read(word(given, "read")),
        };
        match id {
            Ok(id) => json!({ "ok": id.expose() }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn answer(case: &str, given: &Json) -> Json {
        let kinds = [
            "negotiate/",
            "session/",
            "exchange/",
            "refused/",
            "stdio/read/",
            "stdio/write/",
            "http/judge/",
            "http/begins/",
            "http/exchange/",
            "http/session-id/",
            "http/stream/",
        ];
        let kind = kinds
            .into_iter()
            .find(|kind| case.starts_with(kind))
            .unwrap_or_else(|| panic!("{case}: no such kind of case"));
        match kind {
            "negotiate/" => json!({ "ok": Revision::negotiate(word(given, "requested")).name() }),
            "session/" => session(given),
            "exchange/" => exchange(given),
            "refused/" => match server(&given["server"]) {
                Ok(_) => json!({ "ok": null }),
                Err(error) => {
                    let mut refused = json!({ "error": error.kind() });
                    if let Some(detail) = error.detail() {
                        refused["detail"] = json!(detail);
                    }
                    refused
                }
            },
            "stdio/read/" => read(given),
            "stdio/write/" => match stdio::line(word(given, "message")) {
                Ok(line) => json!({ "ok": line }),
                Err(error) => json!({ "error": error.kind() }),
            },
            "http/judge/" => judge(given),
            "http/begins/" => {
                json!({ "ok": http::begins(word(given, "body"), limits(Some(given))) })
            }
            "http/exchange/" => exchanges(given),
            "http/session-id/" => session_id(given),
            _ => stream(given),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/mcp"),
            "mcp",
            |vector: Vector| (vector.expect, answer(&vector.case, &vector.input)),
        );
        if let Err(failures) = answered {
            panic!("{failures}");
        }
    }
}
