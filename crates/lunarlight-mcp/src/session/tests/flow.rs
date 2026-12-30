use super::*;

#[test]
fn a_session_holds_as_many_questions_as_its_limits_take_each_by_its_own_id() {
    let server = server();
    let mut session = ready("2025-11-25");
    let echo = r#"{"name":"echo"}"#;
    assert_eq!(
        asked(&session.receive(&server, &call("1", "tools/call", echo))).ticket(),
        Ticket::of(1)
    );
    // An id that is open is not taken again, and a string is no number.
    assert_eq!(
        session.receive(&server, &call("1", "tools/call", echo)),
        invalid("1")
    );
    assert_eq!(
        session.receive(&server, &call("1", "ping", "{}")),
        invalid("1")
    );
    let steps = session.receive(&server, &call(r#""1""#, "tools/call", echo));
    assert_eq!(asked(&steps).ticket(), Ticket::of(2));
    assert_eq!(session.pending(), 2);
    assert_eq!(
        session.receive(&server, &call("3", "tools/call", echo)),
        error("3", -32000, "Too many requests in flight")
    );
    // What is answered at once needs no room.
    assert_eq!(
        session.receive(&server, &call("3", "ping", "{}")),
        result("3", "{}")
    );
    session.answer(&server, Ticket::of(1), &text("a")).unwrap();
    let steps = session.receive(&server, &call("1", "tools/call", echo));
    assert_eq!(asked(&steps).ticket(), Ticket::of(3));
}

#[test]
fn a_batch_is_taken_in_march_2025_alone_and_answered_as_one() {
    let server = server();
    let ping = |id: &str| call(id, "ping", "{}");
    let echo = |id: &str| call(id, "tools/call", r#"{"name":"echo"}"#);
    let empty = |id: &str| format!(r#"{{"jsonrpc":"2.0","result":{{}},"id":{id}}}"#);
    let said = |id: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","result":{{"content":[{{"type":"text","text":"a"}}]}},"id":{id}}}"#
        )
    };
    let batch = format!("[{},{}]", ping("1"), ping("2"));
    for revision in ["2025-11-25", "2025-06-18"] {
        assert_eq!(ready(revision).receive(&server, &batch), invalid("null"));
    }
    assert_eq!(Session::new().receive(&server, &batch), invalid("null"));

    let mut session = ready("2025-03-26");
    let both = format!("[{},{}]", empty("1"), empty("2"));
    assert_eq!(session.receive(&server, &batch), vec![Step::Reply(both)]);
    // As many as the limits take, and no more.
    let three = format!("[{},{},{}]", ping("1"), ping("2"), ping("3"));
    assert_eq!(session.receive(&server, &three).len(), 1);
    assert_ne!(session.receive(&server, &three), invalid("null"));
    let four = format!("[{},{},{},{}]", ping("1"), ping("2"), ping("3"), ping("4"));
    assert_eq!(session.receive(&server, &four), invalid("null"));
    // Notifications alone are answered with nothing.
    assert_eq!(
        session.receive(&server, &format!("[{READY},{READY}]")),
        Vec::new()
    );
    // Each envelope is answered on its own, and initialize not here.
    let mixed = format!("[1,{},{}]", init("2025-03-26"), ping("5"));
    let answers = format!(
        r#"[{{"jsonrpc":"2.0","error":{{"code":-32600,"message":"Invalid Request"}},"id":null}},{{"jsonrpc":"2.0","error":{{"code":-32600,"message":"Invalid Request"}},"id":0}},{}]"#,
        empty("5")
    );
    assert_eq!(session.receive(&server, &mixed), vec![Step::Reply(answers)]);

    // The batch is written once its last question is answered, in the
    // order its replies came.
    let asking = format!("[{},{},{}]", echo("1"), ping("2"), echo("3"));
    let steps = session.receive(&server, &asking);
    let tickets: Vec<u64> = steps
        .iter()
        .map(|step| match step {
            Step::Ask(asked) => asked.ticket().number(),
            _ => 0,
        })
        .collect();
    // The batches before took a number each: five of them, and this one.
    assert_eq!(tickets, [7, 8]);
    assert_eq!(
        session.answer(&server, Ticket::of(8), &text("a")).unwrap(),
        None
    );
    // A request outside the batch is answered on its own meanwhile.
    assert_eq!(session.receive(&server, &ping("9")), result("9", "{}"));
    let whole = format!("[{},{},{}]", empty("2"), said("3"), said("1"));
    assert_eq!(
        written(session.answer(&server, Ticket::of(7), &text("a"))),
        whole
    );
    assert_eq!(session.pending(), 0);
    assert_eq!(session.batches.len(), 0);
}

#[test]
fn a_batch_is_written_while_a_question_of_another_or_of_none_is_open() {
    let server = server();
    let mut session = ready("2025-03-26");
    let echo = |id: &str| call(id, "tools/call", r#"{"name":"echo"}"#);
    let said = |id: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","result":{{"content":[{{"type":"text","text":"a"}}]}},"id":{id}}}"#
        )
    };
    // Each batch takes a number before its questions do.
    session.receive(&server, &format!("[{}]", echo("1")));
    let mixed = format!("[{},{}]", echo("2"), call("3", "ping", "{}"));
    session.receive(&server, &mixed);
    assert_eq!(session.pending(), 2);
    assert_eq!(
        written(session.answer(&server, Ticket::of(2), &text("a"))),
        format!("[{}]", said("1"))
    );
    session.receive(&server, &echo("4"));
    assert_eq!(session.pending(), 2);
    assert_eq!(
        written(session.answer(&server, Ticket::of(4), &text("a"))),
        format!(
            r#"[{{"jsonrpc":"2.0","result":{{}},"id":3}},{}]"#,
            said("2")
        )
    );
    assert_eq!(
        written(session.answer(&server, Ticket::of(5), &text("a"))),
        said("4")
    );
}

#[test]
fn a_notification_that_is_no_cancellation_cancels_nothing() {
    let server = server();
    let mut session = ready("2025-11-25");
    session.receive(&server, &call("1", "tools/call", r#"{"name":"echo"}"#));
    for method in ["notifications/progress", "notifications/initialized"] {
        let naming =
            format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{{"requestId":1}}}}"#);
        assert_eq!(session.receive(&server, &naming), Vec::new(), "{method}");
        assert_eq!(session.pending(), 1, "{method}");
    }
}

#[test]
fn a_prompt_is_found_by_its_name_among_the_others() {
    let get = |name: &str| call("1", "prompts/get", &format!(r#"{{"name":"{name}"}}"#));
    let both = server().prompt(Prompt::new("plain")).unwrap();
    let ask = Ask::Prompt {
        name: "plain".to_owned(),
        arguments: Vec::new(),
    };
    let steps = ready("2025-11-25").receive(&both, &get("plain"));
    assert_eq!(asked(&steps).ask(), &ask);
    // A name no prompt has is refused, also where the prompt there is
    // would take what is given.
    let plain = bare().prompt(Prompt::new("plain")).unwrap();
    assert_eq!(
        ready("2025-11-25").receive(&plain, &get("nope")),
        params("1")
    );
}

#[test]
fn a_cancelled_request_is_answered_no_more() {
    let server = server();
    let mut session = ready("2025-03-26");
    let echo = |id: &str| call(id, "tools/call", r#"{"name":"echo"}"#);
    let cancel = |id: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","method":"notifications/cancelled","params":{{"requestId":{id},"reason":"late"}}}}"#
        )
    };
    session.receive(&server, &echo("1"));
    session.receive(&server, &echo(r#""1""#));
    // An id that names no open request is passed over.
    for id in ["2", r#""2""#, "null", "[1]", "1.0"] {
        assert_eq!(session.receive(&server, &cancel(id)), Vec::new(), "{id}");
    }
    assert_eq!(session.pending(), 2);
    assert_eq!(
        session.receive(&server, &cancel(r#""1""#)),
        vec![Step::Cancelled(Ticket::of(2))]
    );
    assert_eq!(
        session.receive(&server, &cancel("1")),
        vec![Step::Cancelled(Ticket::of(1))]
    );
    assert_eq!(session.pending(), 0);
    assert_eq!(
        kind(session.answer(&server, Ticket::of(1), &text("a"))),
        ("unasked", None)
    );
    assert_eq!(session.receive(&server, &cancel("1")), Vec::new());

    // Within a batch, what is left of it is written.
    let batch = format!("[{},{}]", echo("5"), call("6", "ping", "{}"));
    assert_eq!(session.receive(&server, &batch).len(), 1);
    assert_eq!(
        session.receive(&server, &cancel("5")),
        vec![
            Step::Cancelled(Ticket::of(4)),
            Step::Reply(r#"[{"jsonrpc":"2.0","result":{},"id":6}]"#.to_owned()),
        ]
    );
    // And nothing where nothing is left.
    session.receive(&server, &format!("[{}]", echo("7")));
    assert_eq!(
        session.receive(&server, &cancel("7")),
        vec![Step::Cancelled(Ticket::of(6))]
    );
    assert_eq!(session.batches.len(), 0);
    // A batch that cancels its own request leaves the rest.
    let own = format!(
        "[{},{},{}]",
        echo("8"),
        cancel("8"),
        call("9", "ping", "{}")
    );
    assert_eq!(
        session.receive(&server, &own),
        vec![
            Step::Ask(Asked {
                ticket: Ticket::of(8),
                ask: Ask::Tool {
                    name: "echo".to_owned(),
                    arguments: "{}".to_owned(),
                },
                progress: false,
            }),
            Step::Cancelled(Ticket::of(8)),
            Step::Reply(r#"[{"jsonrpc":"2.0","result":{},"id":9}]"#.to_owned()),
        ]
    );
    assert_eq!(session.batches.len(), 0);
}

#[test]
fn progress_is_written_by_the_clients_token_and_rises() {
    let server = server();
    let mut session = ready("2025-11-25");
    let with = |id: &str, token: &str| {
        let params_of = format!(r#"{{"name":"echo","_meta":{{"progressToken":{token}}}}}"#);
        call(id, "tools/call", &params_of)
    };
    let steps = session.receive(&server, &with("1", r#""t""#));
    assert!(asked(&steps).wants_progress());
    let one = Ticket::of(1);
    assert_eq!(
        written(session.progress(one, 0.5, Some(1.0), Some("half"))),
        r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":"t","progress":0.5,"total":1,"message":"half"}}"#
    );
    assert_eq!(
        kind(session.progress(one, 0.5, None, None)),
        ("bad_progress", None)
    );
    assert_eq!(
        kind(session.progress(one, 0.25, None, None)),
        ("bad_progress", None)
    );
    assert_eq!(
        kind(session.progress(one, f64::NAN, None, None)),
        ("bad_progress", None)
    );
    assert_eq!(
        kind(session.progress(one, f64::INFINITY, None, None)),
        ("bad_progress", None)
    );
    assert_eq!(
        kind(session.progress(one, 0.75, Some(f64::NAN), None)),
        ("bad_progress", None)
    );
    // A refused one is not the last.
    assert_eq!(
        written(session.progress(one, 0.75, None, None)),
        r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":"t","progress":0.75}}"#
    );
    assert_eq!(
        kind(session.progress(Ticket::of(2), 1.0, None, None)),
        ("unasked", None)
    );

    let steps = session.receive(&server, &with("2", "-7"));
    assert!(asked(&steps).wants_progress());
    assert_eq!(
        written(session.progress(Ticket::of(2), -1.0, None, None)),
        r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":-7,"progress":-1}}"#
    );
    session.answer(&server, Ticket::of(2), &text("a")).unwrap();
    assert_eq!(
        kind(session.progress(Ticket::of(2), 2.0, None, None)),
        ("unasked", None)
    );

    // A client that gave no token is told nothing, and the rise is kept.
    let steps = session.receive(
        &server,
        &call("3", "tools/call", r#"{"name":"echo","_meta":{}}"#),
    );
    assert!(!asked(&steps).wants_progress());
    assert_eq!(
        session.progress(Ticket::of(3), 1.0, None, None).unwrap(),
        None
    );
    assert_eq!(
        kind(session.progress(Ticket::of(3), 1.0, None, None)),
        ("bad_progress", None)
    );

    assert!(calls::whole("12"));
    assert!(calls::whole("-12"));
    for not in ["1.5", "1e2", "1E2", "1.0"] {
        assert!(!calls::whole(not), "{not}");
    }
}

#[test]
fn a_changed_list_is_told_to_a_ready_client_of_a_server_that_says_so() {
    let changing = server().changing();
    let ready_one = ready("2025-11-25");
    let told: Vec<Option<String>> = List::ALL
        .iter()
        .map(|list| ready_one.list_changed(&changing, *list))
        .collect();
    assert_eq!(
        told,
        [
            Some(r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#.to_owned()),
            Some(r#"{"jsonrpc":"2.0","method":"notifications/resources/list_changed"}"#.to_owned()),
            Some(r#"{"jsonrpc":"2.0","method":"notifications/prompts/list_changed"}"#.to_owned()),
        ]
    );
    assert_eq!(ready_one.list_changed(&server(), List::Tools), None);
    for phase in [Phase::New, Phase::Greeted] {
        let session = Session::resumed(Revision::LATEST, phase);
        assert_eq!(session.list_changed(&changing, List::Tools), None);
    }
    let names: Vec<&str> = List::ALL.iter().map(|list| list.name()).collect();
    assert_eq!(names, ["tools", "resources", "prompts"]);
}

#[test]
fn nothing_prints_what_a_client_sent() {
    let server = server();
    let mut session = ready("2025-11-25");
    let secret = "hunter2-hunter2";
    let tool = call(
        &format!(r#""{secret}""#),
        "tools/call",
        &format!(r#"{{"name":"echo","arguments":{{"k":"{secret}"}}}}"#),
    );
    let read = call("2", "resources/read", r#"{"uri":"hunter2-hunter2"}"#);
    let mut steps = session.receive(&server, &tool);
    steps.extend(session.receive(&server, &read));
    let prompt = call("3", "ping", "{}");
    steps.extend(session.receive(&server, &prompt));
    let ask = Ask::Prompt {
        name: "review".to_owned(),
        arguments: vec![("code".to_owned(), secret.to_owned())],
    };
    let shown = format!("{steps:?} {session:?} {ask:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert_eq!(
        format!("{session:?}"),
        "Session { phase: Ready, revision: November2025, pending: 2, .. }"
    );
    assert_eq!(
        format!("{ask:?}"),
        r#"Prompt { name: "review", arguments: 1 }"#
    );
    assert_eq!(
        format!("{:?}", steps.first().unwrap()),
        r#"Ask(Asked { ticket: Ticket(1), ask: Tool { name: "echo", arguments_bytes: 23 }, progress: false })"#
    );
    assert_eq!(
        format!("{:?}", steps.get(1).unwrap()),
        r"Ask(Asked { ticket: Ticket(2), ask: Resource { uri_bytes: 15 }, progress: false })"
    );
    assert_eq!(
        format!("{:?}", steps.get(2).unwrap()),
        "Reply { bytes: 36 }"
    );
    assert_eq!(
        format!("{:?}", Step::Cancelled(Ticket::of(4))),
        "Cancelled(Ticket(4))"
    );
}

#[test]
fn a_value_the_schema_reader_cannot_read_is_refused() {
    let server = server();
    // A schema reads a value within a mebibyte, and a session a message
    // within four.
    let long = "x".repeat(1024 * 1024);
    let padded = format!(r#"{{"name":"echo","arguments":{{"pad":"{long}"}}}}"#);
    let message = call("1", "tools/call", &padded);
    for revision in ["2025-11-25", "2025-06-18", "2025-03-26"] {
        let mut session = ready(revision);
        assert_eq!(session.receive(&server, &message), params("1"));
        assert_eq!(session.pending(), 0);
    }
    let mut session = ready("2025-11-25");
    session.receive(
        &server,
        &call("1", "tools/call", r#"{"name":"add","arguments":{"a":1}}"#),
    );
    let sum = format!(r#"{{"sum":"{long}"}}"#);
    let given = Outcome::Tool(ToolResult::new(Vec::new()).structured(&sum));
    assert_eq!(
        kind(session.answer(&server, Ticket::of(1), &given)),
        ("off_schema", Some("too_large"))
    );
    assert_eq!(session.pending(), 1);
}
