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
//! - `session/…`: `input` is `{ "server", "resumed", "steps" }`, with
//!   `resumed` as `{ "revision", "phase" }` where the session is taken up
//!   and not new. Each step is one of `{ "receive": <a message> }`,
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
mod runner {
    use std::time::Duration;

    use lunarlight_encoding::decode_base64 as unbase64;
    use lunarlight_http::{Headers, Method};
    use lunarlight_mcp::http::{self, Entry, EventId, Gate, Mirrored, SessionId, Stream};
    use lunarlight_mcp::{
        Argument, Ask, Content, Contents, Error, Exchange, Hints, Info, Limits, List, Opened,
        Outcome, Phase, Prompt, Prompted, Resource, Revision, Server, Session, Step, Template,
        Ticket, Tool, ToolResult, stdio,
    };
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::vectors::{Vector, unhex};
    use serde_json::{Value as Json, json};

    fn text<'j>(given: &'j Json, key: &str) -> Option<&'j str> {
        given.get(key).and_then(Json::as_str)
    }

    fn word<'j>(given: &'j Json, key: &str) -> &'j str {
        text(given, key).unwrap_or_else(|| panic!("no `{key}` in {given}"))
    }

    fn count(given: &Json, key: &str) -> Option<usize> {
        let number = given.get(key).and_then(Json::as_u64)?;
        Some(usize::try_from(number).unwrap())
    }

    fn each<'j>(given: &'j Json, key: &str) -> impl Iterator<Item = &'j Json> {
        given
            .get(key)
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
    }

    type Setter = fn(Limits, usize) -> Limits;

    fn limits(given: Option<&Json>) -> Limits {
        let mut limits = Limits::new();
        let Some(given) = given else {
            return limits;
        };
        let setters: [(&str, Setter); 10] = [
            ("bytes", Limits::bytes),
            ("depth", Limits::depth),
            ("entries", Limits::entries),
            ("page", Limits::page),
            ("name", Limits::name),
            ("uri", Limits::uri),
            ("pending", Limits::pending),
            ("batch", Limits::batch),
            ("events", Limits::events),
            ("held", Limits::held),
        ];
        for (key, set) in setters {
            if let Some(bound) = count(given, key) {
                limits = set(limits, bound);
            }
        }
        limits
    }

    fn resource(given: &Json) -> Resource {
        let mut resource = Resource::new(word(given, "uri"), word(given, "name"));
        if let Some(title) = text(given, "title") {
            resource = resource.title(title);
        }
        if let Some(description) = text(given, "description") {
            resource = resource.description(description);
        }
        if let Some(mime) = text(given, "mime") {
            resource = resource.mime(mime);
        }
        resource
    }

    fn template(given: &Json) -> Template {
        let mut template = Template::new(word(given, "uri"), word(given, "name"));
        if let Some(title) = text(given, "title") {
            template = template.title(title);
        }
        if let Some(description) = text(given, "description") {
            template = template.description(description);
        }
        if let Some(mime) = text(given, "mime") {
            template = template.mime(mime);
        }
        template
    }

    fn hints(given: &Json) -> Hints {
        type Say = fn(Hints, bool) -> Hints;
        let each: [(&str, Say); 4] = [
            ("read_only", Hints::read_only),
            ("destructive", Hints::destructive),
            ("idempotent", Hints::idempotent),
            ("open_world", Hints::open_world),
        ];
        each.into_iter().fold(Hints::new(), |hints, (key, say)| {
            match given.get(key).and_then(Json::as_bool) {
                Some(so) => say(hints, so),
                None => hints,
            }
        })
    }

    fn tool(given: &Json) -> Tool {
        let mut tool = Tool::new(word(given, "name"), word(given, "input"));
        if let Some(title) = text(given, "title") {
            tool = tool.title(title);
        }
        if let Some(description) = text(given, "description") {
            tool = tool.description(description);
        }
        if given.get("formats") == Some(&json!(true)) {
            tool = tool.asserting_formats();
        }
        if let Some(output) = text(given, "output") {
            tool = tool.output(output);
        }
        if let Some(given) = given.get("hints") {
            tool = tool.hints(hints(given));
        }
        tool
    }

    fn prompt(given: &Json) -> Prompt {
        let mut prompt = Prompt::new(word(given, "name"));
        if let Some(title) = text(given, "title") {
            prompt = prompt.title(title);
        }
        if let Some(description) = text(given, "description") {
            prompt = prompt.description(description);
        }
        for given in each(given, "arguments") {
            let mut argument = Argument::new(word(given, "name"));
            if let Some(description) = text(given, "description") {
                argument = argument.description(description);
            }
            if given.get("required") == Some(&json!(true)) {
                argument = argument.required();
            }
            prompt = prompt.argument(argument);
        }
        prompt
    }

    fn server(given: &Json) -> Result<Server, Error> {
        let mut info = Info::new(word(given, "name"), word(given, "version"));
        if let Some(title) = text(given, "title") {
            info = info.title(title);
        }
        let mut server = Server::new(info, limits(given.get("limits")));
        if let Some(instructions) = text(given, "instructions") {
            server = server.instructions(instructions);
        }
        if given.get("changing") == Some(&json!(true)) {
            server = server.changing();
        }
        if let Some(fresh) = given.get("fresh_ms").and_then(Json::as_u64) {
            server = server.fresh_for(Duration::from_millis(fresh));
        }
        if given.get("shared") == Some(&json!(true)) {
            server = server.shared();
        }
        for given in each(given, "tools") {
            server = server.tool(tool(given))?;
        }
        for given in each(given, "resources") {
            server = server.resource(resource(given))?;
        }
        for given in each(given, "templates") {
            server = server.template(template(given))?;
        }
        for given in each(given, "prompts") {
            server = server.prompt(prompt(given))?;
        }
        Ok(server)
    }

    fn revision(name: &str) -> Revision {
        Revision::named(name).unwrap_or_else(|| panic!("{name}: no revision"))
    }

    fn contents(given: &Json) -> Contents {
        let (uri, mime) = (word(given, "uri"), text(given, "mime"));
        match text(given, "blob") {
            Some(blob) => Contents::blob(uri, mime, &unbase64(blob).unwrap()),
            None => Contents::text(uri, mime, word(given, "text")),
        }
    }

    fn content(given: &Json) -> Content {
        if let Some(said) = text(given, "text") {
            Content::text(said)
        } else if let Some(image) = text(given, "image") {
            Content::image(&unbase64(image).unwrap(), word(given, "mime"))
        } else if let Some(audio) = text(given, "audio") {
            Content::audio(&unbase64(audio).unwrap(), word(given, "mime"))
        } else if let Some(link) = given.get("link") {
            Content::link(word(link, "uri"), word(link, "name"), text(link, "mime"))
        } else {
            Content::embedded(contents(&given["embedded"]))
        }
    }

    fn outcome(given: &Json) -> Outcome {
        if let Some(tool) = given.get("tool") {
            let mut result = ToolResult::new(each(tool, "content").map(content).collect());
            if let Some(structured) = text(tool, "structured") {
                result = result.structured(structured);
            }
            if tool.get("failed") == Some(&json!(true)) {
                result = result.failed();
            }
            Outcome::Tool(result)
        } else if given.get("resource").is_some() {
            Outcome::Resource(each(given, "resource").map(contents).collect())
        } else if let Some(prompt) = given.get("prompt") {
            let mut prompted = Prompted::new();
            if let Some(description) = text(prompt, "description") {
                prompted = prompted.description(description);
            }
            for message in each(prompt, "messages") {
                let block = content(&message["content"]);
                prompted = match word(message, "role") {
                    "assistant" => prompted.assistant(block),
                    _ => prompted.user(block),
                };
            }
            Outcome::Prompt(prompted)
        } else if given == &json!("not_found") {
            Outcome::NotFound
        } else {
            Outcome::Failed
        }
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
            _ => panic!("a step this runner does not know"),
        }
    }

    fn question(ask: &Ask, progress: bool) -> Json {
        let (kind, what) = match ask {
            Ask::Tool { name, arguments } => {
                ("tool", json!({ "name": name, "arguments": arguments }))
            }
            Ask::Resource { uri } => ("resource", json!({ "uri": uri })),
            Ask::Prompt { name, arguments } => {
                ("prompt", json!({ "name": name, "arguments": arguments }))
            }
            _ => panic!("a question this runner does not know"),
        };
        let mut asked = json!({ "progress": progress });
        asked[kind] = what;
        asked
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
