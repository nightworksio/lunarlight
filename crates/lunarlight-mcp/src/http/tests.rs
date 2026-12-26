use super::*;

const BOTH: &str = "application/json, text/event-stream";

fn headers(pairs: &[(&str, &str)]) -> Headers {
    Headers::received(pairs.iter().copied())
}

fn refusal(judged: Result<Entry, Error>) -> (&'static str, Option<u16>) {
    let error = judged.unwrap_err();
    (error.kind(), error.status())
}

fn named(entry: Entry) -> Named {
    match entry {
        Entry::Post(named) | Entry::End(named) | Entry::Listen { named, .. } => named,
        Entry::Exchange(_) => unreachable!(),
    }
}

fn header(response: &Response, name: &str) -> Option<String> {
    let value = response.headers.get(name)?;
    Some(value.expose().to_string())
}

#[test]
fn a_post_that_accepts_both_answers_is_taken() {
    let gate = Gate::new();
    let entry = gate
        .judge(Method::Post, &headers(&[("Accept", BOTH)]))
        .unwrap();
    assert!(matches!(entry, Entry::Post(_)));
    let bare = named(entry);
    assert_eq!(bare.session(), None);
    assert_eq!(bare.required().unwrap_err().kind(), "no_session");
    assert_eq!(bare.stated(), None);
    assert_eq!(bare.revision(), Revision::March2025);

    let told = headers(&[
        ("accept", BOTH),
        ("mcp-session-id", "abc"),
        ("mcp-protocol-version", "2025-06-18"),
    ]);
    let told = named(gate.judge(Method::Post, &told).unwrap());
    assert_eq!(told.session().map(SessionId::expose), Some("abc"));
    assert_eq!(told.required().unwrap().expose(), "abc");
    assert_eq!(told.stated(), Some(Revision::June2025));
    assert_eq!(told.revision(), Revision::June2025);
    assert_eq!(gate, Gate::default());
}

#[test]
fn an_origin_the_gate_was_not_given_is_refused_first() {
    let from = |origin| headers(&[("Accept", BOTH), ("Origin", origin)]);
    let gate = Gate::new();
    for method in [Method::Post, Method::Get, Method::Delete, Method::Put] {
        let judged = gate.judge(method, &from("https://evil.example"));
        assert_eq!(refusal(judged), ("origin", Some(403)));
    }
    let gate = gate
        .origin("https://app.example")
        .origin("http://localhost:3000");
    assert!(
        gate.judge(Method::Post, &from("https://app.example"))
            .is_ok()
    );
    assert!(
        gate.judge(Method::Post, &from("http://localhost:3000"))
            .is_ok()
    );
    for other in [
        "https://app.example.evil.example",
        "https://app.example:444",
        "http://app.example",
        "HTTPS://APP.EXAMPLE",
        "null",
        "",
    ] {
        let judged = gate.judge(Method::Post, &from(other));
        assert_eq!(refusal(judged), ("origin", Some(403)), "{other}");
    }
}

#[test]
fn the_endpoint_takes_post_get_and_delete() {
    let all = headers(&[("Accept", BOTH), ("Mcp-Session-Id", "abc")]);
    let gate = Gate::new();
    assert!(matches!(gate.judge(Method::Post, &all), Ok(Entry::Post(_))));
    assert!(matches!(
        gate.judge(Method::Get, &all),
        Ok(Entry::Listen { resume: None, .. })
    ));
    assert!(matches!(
        gate.judge(Method::Delete, &all),
        Ok(Entry::End(_))
    ));
    for method in [Method::Put, Method::Patch, Method::Head] {
        assert_eq!(refusal(gate.judge(method, &all)), ("method", Some(405)));
    }
    // A gate that holds no session has nothing to listen on or to end,
    // and reads no session id.
    let stateless = Gate::new().stateless();
    for method in [Method::Get, Method::Delete, Method::Put] {
        assert_eq!(
            refusal(stateless.judge(method, &all)),
            ("method", Some(405))
        );
    }
    let entry = stateless.judge(Method::Post, &all).unwrap();
    assert_eq!(named(entry).session(), None);
    let odd = headers(&[("Accept", BOTH), ("Mcp-Session-Id", "a b")]);
    assert!(stateless.judge(Method::Post, &odd).is_ok());
}

#[test]
fn a_post_accepts_json_and_a_stream_and_a_get_a_stream() {
    let gate = Gate::new();
    let with = |accept: &[&str]| {
        let mut pairs = vec![("Mcp-Session-Id", "abc")];
        pairs.extend(accept.iter().map(|value| ("Accept", *value)));
        headers(&pairs)
    };
    let good: [&[&str]; 8] = [
        &[BOTH],
        &["text/event-stream,application/json"],
        &["*/*"],
        &["application/*, text/*"],
        &["application/json", "text/event-stream"],
        &["application/json;q=0.5, text/event-stream;q=1"],
        &["application/json;q=0, */*"],
        &["text/html, application/json, text/event-stream"],
    ];
    for good in good {
        assert!(gate.judge(Method::Post, &with(good)).is_ok(), "{good:?}");
    }
    let bad: [&[&str]; 10] = [
        &[],
        &[""],
        &["application/json"],
        &["text/event-stream"],
        &["application/json, text/plain"],
        &["application/*"],
        &["application/json;q=0, text/event-stream"],
        &["application/json, text/event-stream;q=0.000"],
        &["application/json, text/event-stream;q=0."],
        &["*/*;q=0"],
    ];
    for bad in bad {
        let judged = gate.judge(Method::Post, &with(bad));
        assert_eq!(refusal(judged), ("not_acceptable", Some(406)), "{bad:?}");
    }
    let good: [&[&str]; 4] = [&["text/event-stream"], &["text/*"], &["*/*"], &[BOTH]];
    for good in good {
        assert!(gate.judge(Method::Get, &with(good)).is_ok(), "{good:?}");
    }
    let bad: [&[&str]; 3] = [&[], &["application/json"], &["text/event-stream;q=0"]];
    for bad in bad {
        let judged = gate.judge(Method::Get, &with(bad));
        assert_eq!(refusal(judged), ("not_acceptable", Some(406)), "{bad:?}");
    }
    // The end of a session is answered with no body to accept.
    assert!(gate.judge(Method::Delete, &with(&[])).is_ok());
}

#[test]
fn a_revision_header_names_a_revision_of_a_session_or_an_exchange() {
    let gate = Gate::new();
    let with = |version| headers(&[("Accept", BOTH), ("MCP-Protocol-Version", version)]);
    for revision in [
        Revision::March2025,
        Revision::June2025,
        Revision::November2025,
    ] {
        let entry = gate.judge(Method::Post, &with(revision.name())).unwrap();
        assert_eq!(entry.exchange("{}", Limits::new()), None);
        assert_eq!(named(entry).stated(), Some(revision));
    }
    // One with no session, and those an exchange says are not spoken.
    for other in ["2026-07-28", "2024-11-05", "", "2025-11", "latest"] {
        let entry = gate.judge(Method::Post, &with(other)).unwrap();
        let mirrored = Mirrored::of(&with(other));
        assert_eq!(entry, Entry::Exchange(mirrored.clone()), "{other:?}");
        // Whatever its body is, an exchange answers it.
        assert_eq!(entry.exchange("", Limits::new()), Some(&mirrored));
        for method in [Method::Get, Method::Delete] {
            let judged = gate.judge(method, &with(other));
            assert_eq!(refusal(judged), ("bad_version", Some(400)), "{other:?}");
        }
    }
}

#[test]
fn a_post_whose_body_states_its_revision_is_an_exchange() {
    let gate = Gate::new();
    let judged = |method, pairs: &[(&str, &str)]| gate.judge(method, &headers(pairs)).unwrap();
    let post = judged(Method::Post, &[("Accept", BOTH), ("Mcp-Method", "ping")]);
    let states = r#"{"params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}"#;
    let mirrored = Mirrored::of(&headers(&[("Mcp-Method", "ping")]));
    assert_eq!(post.exchange(states, Limits::new()), Some(&mirrored));
    for body in [
        r#"{"params":{"_meta":{"progressToken":1}}}"#,
        r#"{"params":{"_meta":[]}}"#,
        r#"{"params":{}}"#,
        r#"{"params":[]}"#,
        "{}",
        "[]",
        "{",
    ] {
        assert_eq!(post.exchange(body, Limits::new()), None, "{body}");
    }
    // A body past the limits is no exchange's: the session refuses it.
    let short = Limits::new().bytes(states.len() - 1);
    assert_eq!(post.exchange(states, short), None);

    let session = ("Mcp-Session-Id", "abc");
    let listens = judged(Method::Get, &[("Accept", BOTH), session]);
    assert_eq!(listens.exchange(states, Limits::new()), None);
    let ends = judged(Method::Delete, &[session]);
    assert_eq!(ends.exchange(states, Limits::new()), None);
}

#[test]
fn an_exchange_is_answered_by_its_status_or_by_events_with_no_id() {
    let reply = replied(404, "{}");
    assert_eq!(reply.status, 404);
    assert_eq!(reply.body.as_deref(), Some(&b"{}"[..]));
    assert_eq!(
        header(&reply, "content-type").as_deref(),
        Some("application/json")
    );
    assert_eq!(reply.headers.iter().count(), 1);
    assert_eq!(event("{}"), "data: {}\n\n");
}

#[test]
fn a_session_id_is_written_as_one_and_there_for_a_get_and_a_delete() {
    let gate = Gate::new();
    let odd = headers(&[("Accept", BOTH), ("Mcp-Session-Id", "a b")]);
    for method in [Method::Post, Method::Get, Method::Delete] {
        assert_eq!(
            refusal(gate.judge(method, &odd)),
            ("bad_session", Some(400))
        );
    }
    let none = headers(&[("Accept", BOTH)]);
    for method in [Method::Get, Method::Delete] {
        assert_eq!(
            refusal(gate.judge(method, &none)),
            ("no_session", Some(400))
        );
    }
}

#[test]
fn a_get_resumes_by_the_last_event_it_saw() {
    let gate = Gate::new();
    let with = |last| {
        headers(&[
            ("Accept", "text/event-stream"),
            ("Mcp-Session-Id", "abc"),
            ("Last-Event-ID", last),
        ])
    };
    let entry = gate.judge(Method::Get, &with("3-7")).unwrap();
    let Entry::Listen { named, resume } = entry else {
        unreachable!()
    };
    assert_eq!(named.required().unwrap().expose(), "abc");
    assert_eq!(resume.map(|id| (id.stream(), id.sequence())), Some((3, 7)));
    for bad in ["x", "", "3", "3-07"] {
        assert_eq!(
            refusal(gate.judge(Method::Get, &with(bad))),
            ("bad_event_id", Some(400))
        );
    }
    // Only a GET resumes.
    assert!(matches!(
        gate.judge(Method::Delete, &with("x")),
        Ok(Entry::End(_))
    ));
    let post = headers(&[("Accept", BOTH), ("Last-Event-ID", "x")]);
    assert!(gate.judge(Method::Post, &post).is_ok());
}

#[test]
fn the_first_thing_wrong_is_the_refusal() {
    let gate = Gate::new();
    let judged = |pairs: &[(&str, &str)]| refusal(gate.judge(Method::Get, &headers(pairs))).0;
    let version = ("MCP-Protocol-Version", "1");
    let session = ("Mcp-Session-Id", "a b");
    let last = ("Last-Event-ID", "x");
    let accept = ("Accept", "text/event-stream");
    assert_eq!(judged(&[("Origin", "x"), version, session, last]), "origin");
    assert_eq!(judged(&[version, session, last]), "not_acceptable");
    assert_eq!(judged(&[accept, version, session, last]), "bad_version");
    assert_eq!(judged(&[accept, session, last]), "bad_session");
    assert_eq!(judged(&[accept, last]), "no_session");
    assert_eq!(
        judged(&[accept, ("Mcp-Session-Id", "abc"), last]),
        "bad_event_id"
    );
    let put = gate.judge(Method::Put, &headers(&[version, session, last]));
    assert_eq!(refusal(put).0, "method");
}

#[test]
fn a_refusal_is_answered_with_its_status_and_an_error_that_names_no_request() {
    let gate = Gate::new();
    let unknown = gate.refused(&Error::new(Reason::UnknownSession));
    assert_eq!(unknown.status, 404);
    assert_eq!(
        header(&unknown, "content-type").as_deref(),
        Some("application/json")
    );
    assert_eq!(header(&unknown, "allow"), None);
    assert_eq!(
        String::from_utf8(unknown.body.unwrap()).unwrap(),
        r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"the request names a session that is not held"},"id":null}"#
    );
    let missing = gate.refused(&Error::new(Reason::NoSession));
    assert_eq!(missing.status, 400);
    assert_eq!(
        String::from_utf8(missing.body.unwrap()).unwrap(),
        r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"the request names no session"},"id":null}"#
    );
    let method = gate.refused(&Error::new(Reason::Method));
    assert_eq!(method.status, 405);
    assert_eq!(
        header(&method, "allow").as_deref(),
        Some("GET, POST, DELETE")
    );
    let method = Gate::new().stateless().refused(&Error::new(Reason::Method));
    assert_eq!(header(&method, "allow").as_deref(), Some("POST"));
    assert_eq!(gate.refused(&Error::new(Reason::Origin)).status, 403);
    assert_eq!(gate.refused(&Error::new(Reason::Accept)).status, 406);
    // A reason no request is refused for has no status of its own.
    assert_eq!(gate.refused(&Error::new(Reason::Unasked)).status, 400);
}

#[test]
fn an_answer_names_the_session_a_post_began() {
    let id = SessionId::read("hunter2-hunter2").unwrap();
    let nothing = accepted();
    assert_eq!(nothing.status, 202);
    assert_eq!(nothing.body.map(|body| body.len()), Some(0));
    assert_eq!(nothing.headers.iter().count(), 0);

    let reply = answered("{}", Some(&id));
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body.as_deref(), Some(&b"{}"[..]));
    assert_eq!(
        header(&reply, "content-type").as_deref(),
        Some("application/json")
    );
    assert_eq!(
        header(&reply, "mcp-session-id").as_deref(),
        Some("hunter2-hunter2")
    );
    assert_eq!(
        reply
            .headers
            .get(SESSION_HEADER)
            .map(SecretText::holds_secret),
        Some(true)
    );
    assert_eq!(header(&answered("{}", None), "mcp-session-id"), None);

    let stream = streaming(Some(&id));
    let of = |name| stream.get(name).map(|value| value.expose().to_string());
    assert_eq!(of("content-type").as_deref(), Some("text/event-stream"));
    assert_eq!(of("cache-control").as_deref(), Some("no-cache"));
    assert_eq!(of("mcp-session-id").as_deref(), Some("hunter2-hunter2"));
    assert_eq!(of("x-accel-buffering").as_deref(), Some("no"));
    assert_eq!(streaming(None).iter().count(), 3);

    let done = ended();
    assert_eq!(done.status, 200);
    assert_eq!(done.headers.iter().count(), 0);

    let named = Named {
        session: Some(id),
        revision: None,
        mirrored: Mirrored::default(),
    };
    let shown = format!("{:?}", Entry::Post(named));
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[test]
fn a_post_begins_a_session_where_it_is_initialize_alone() {
    let limits = Limits::new();
    let init = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{}}"#;
    assert!(begins(init, limits));
    assert!(begins(
        r#"{"jsonrpc":"2.0","id":"a","method":"initialize"}"#,
        limits
    ));
    for not in [
        r#"{"jsonrpc":"2.0","method":"initialize"}"#,
        r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":0,"result":{}}"#,
        r#"[{"jsonrpc":"2.0","id":0,"method":"initialize","params":{}}]"#,
        "{",
        "",
    ] {
        assert!(!begins(not, limits), "{not}");
    }
    assert!(!begins(init, Limits::new().bytes(8)));
}
