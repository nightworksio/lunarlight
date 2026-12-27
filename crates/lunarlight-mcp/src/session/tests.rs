use super::*;
use crate::content::{Content, Contents, Prompted, ToolResult};
use crate::server::{Argument, Hints, Info, Prompt, Resource, Template, Tool};

const OBJECT: &str = r#"{"type":"object"}"#;
const ADD: &str = r#"{"type":"object","properties":{"a":{"type":"integer"}},"required":["a"]}"#;
const SUM: &str = r#"{"type":"object","required":["sum"]}"#;
const READY: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

fn limits() -> Limits {
    Limits::new().page(2).pending(2).batch(3).uri(16)
}

fn server() -> Server {
    Server::new(Info::new("acme", "1.0.0").title("Acme"), limits())
        .tool(
            Tool::new("add", ADD)
                .title("Add")
                .description("Adds.")
                .output(SUM),
        )
        .unwrap()
        .tool(Tool::new("echo", OBJECT))
        .unwrap()
        .tool(Tool::new("third", OBJECT))
        .unwrap()
        .resource(
            Resource::new("file:///a", "a")
                .title("A")
                .description("First.")
                .mime("text/plain"),
        )
        .unwrap()
        .template(Template::new("file:///{p}", "files"))
        .unwrap()
        .prompt(
            Prompt::new("review")
                .title("Review")
                .description("Reviews.")
                .argument(Argument::new("code").description("Code.").required())
                .argument(Argument::new("style")),
        )
        .unwrap()
}

fn bare() -> Server {
    Server::new(Info::new("acme", "1.0.0"), limits())
}

fn call(id: &str, method: &str, params: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#)
}

fn init(revision: &str) -> String {
    let params = format!(
        r#"{{"protocolVersion":"{revision}","capabilities":{{}},"clientInfo":{{"name":"c","version":"1"}}}}"#
    );
    call("0", "initialize", &params)
}

fn ready(revision: &str) -> Session {
    let mut session = Session::new();
    assert_eq!(session.receive(&server(), &init(revision)).len(), 1);
    assert_eq!(session.receive(&server(), READY), Vec::new());
    assert_eq!(session.phase(), Phase::Ready);
    session
}

fn result(id: &str, result: &str) -> Vec<Step> {
    vec![Step::Reply(format!(
        r#"{{"jsonrpc":"2.0","result":{result},"id":{id}}}"#
    ))]
}

fn error(id: &str, code: i64, message: &str) -> Vec<Step> {
    vec![Step::Reply(format!(
        r#"{{"jsonrpc":"2.0","error":{{"code":{code},"message":"{message}"}},"id":{id}}}"#
    ))]
}

fn invalid(id: &str) -> Vec<Step> {
    error(id, -32600, "Invalid Request")
}

fn params(id: &str) -> Vec<Step> {
    error(id, -32602, "Invalid params")
}

/// The question the one step of `steps` asks.
fn asked(steps: &[Step]) -> &Asked {
    match steps {
        [Step::Ask(asked)] => asked,
        _ => unreachable!("{steps:?}"),
    }
}

fn written(answer: Result<Option<String>, Error>) -> String {
    answer.unwrap().unwrap()
}

fn kind<T: fmt::Debug>(answer: Result<T, Error>) -> (&'static str, Option<&'static str>) {
    let error = answer.unwrap_err();
    (error.kind(), error.detail())
}

fn text(said: &str) -> Outcome {
    Outcome::Tool(ToolResult::new(vec![Content::text(said)]))
}

#[test]
fn before_it_is_greeted_a_session_answers_a_ping_and_nothing_else() {
    let mut session = Session::default();
    assert_eq!(session.phase(), Phase::New);
    assert_eq!(session.revision(), Revision::GREETED);
    assert_eq!(session.pending(), 0);
    let ping = r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#;
    assert_eq!(session.receive(&server(), ping), result(r#""p""#, "{}"));
    for method in [
        "tools/list",
        "tools/call",
        "resources/read",
        "prompts/get",
        "nope",
    ] {
        assert_eq!(
            session.receive(&server(), &call("1", method, "{}")),
            invalid("1")
        );
    }
    assert_eq!(session.receive(&server(), READY), Vec::new());
    assert_eq!(session.phase(), Phase::New);
    assert_eq!(
        [
            Phase::New.name(),
            Phase::Greeted.name(),
            Phase::Ready.name()
        ],
        ["new", "greeted", "ready"]
    );
}

#[test]
fn a_session_never_speaks_a_revision_that_has_none() {
    for revision in Revision::ALL {
        let held = match revision {
            Revision::July2026 => Revision::November2025,
            spoken => spoken,
        };
        assert_eq!(Session::resumed(revision, Phase::Ready).revision(), held);
    }
}

#[test]
fn initialize_settles_the_revision_and_says_what_the_server_offers() {
    for (asked, settled, title) in [
        ("2025-11-25", Revision::November2025, r#""title":"Acme","#),
        ("2025-06-18", Revision::June2025, r#""title":"Acme","#),
        ("2025-03-26", Revision::March2025, ""),
        ("1999-01-01", Revision::November2025, r#""title":"Acme","#),
    ] {
        let mut session = Session::new();
        let greeting = format!(
            r#"{{"protocolVersion":"{}","capabilities":{{"prompts":{{}},"resources":{{}},"tools":{{}}}},"serverInfo":{{"name":"acme",{title}"version":"1.0.0"}}}}"#,
            settled.name()
        );
        assert_eq!(
            session.receive(&server(), &init(asked)),
            result("0", &greeting)
        );
        assert_eq!(session.phase(), Phase::Greeted);
        assert_eq!(session.revision(), settled);
        // It is greeted once.
        assert_eq!(session.receive(&server(), &init(asked)), invalid("0"));
        assert_eq!(session.revision(), settled);
    }

    let mut session = Session::new();
    assert_eq!(
        session.receive(&bare(), &init("2025-11-25")),
        result(
            "0",
            r#"{"protocolVersion":"2025-11-25","capabilities":{},"serverInfo":{"name":"acme","version":"1.0.0"}}"#
        )
    );
    let changing = bare().changing().instructions("Be kind.");
    let mut session = Session::new();
    assert_eq!(
        session.receive(&changing, &init("2025-11-25")),
        result(
            "0",
            r#"{"protocolVersion":"2025-11-25","capabilities":{"prompts":{"listChanged":true},"resources":{"listChanged":true},"tools":{"listChanged":true}},"serverInfo":{"name":"acme","version":"1.0.0"},"instructions":"Be kind."}"#
        )
    );
}

#[test]
fn each_kind_the_server_has_is_a_capability_of_its_own() {
    let tools = bare().tool(Tool::new("a", OBJECT)).unwrap();
    let resources = bare().resource(Resource::new("a", "a")).unwrap();
    let templates = bare().template(Template::new("a", "a")).unwrap();
    let prompts = bare().prompt(Prompt::new("a")).unwrap();
    for (server, capability) in [
        (tools, "tools"),
        (resources, "resources"),
        (templates, "resources"),
        (prompts, "prompts"),
    ] {
        let mut session = Session::new();
        let greeting = format!(
            r#"{{"protocolVersion":"2025-11-25","capabilities":{{"{capability}":{{}}}},"serverInfo":{{"name":"acme","version":"1.0.0"}}}}"#
        );
        assert_eq!(
            session.receive(&server, &init("2025-11-25")),
            result("0", &greeting)
        );
        // What it does not have is no method of it.
        for method in [
            "tools/list",
            "tools/call",
            "resources/list",
            "resources/templates/list",
            "resources/read",
            "prompts/list",
            "prompts/get",
        ] {
            let has = method.starts_with(capability);
            let steps = session.receive(&server, &call("1", method, "{}"));
            let missing = error("1", -32601, "Method not found");
            assert_eq!(steps != missing, has, "{capability} {method}");
        }
    }
}

#[test]
fn initialize_needs_a_revision_a_client_and_its_capabilities() {
    let good = r#"{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"c","version":"1"}}"#;
    for bad in [
        r#"{"capabilities":{},"clientInfo":{"name":"c","version":"1"}}"#,
        r#"{"protocolVersion":1,"capabilities":{},"clientInfo":{"name":"c","version":"1"}}"#,
        r#"{"protocolVersion":"2025-11-25","clientInfo":{"name":"c","version":"1"}}"#,
        r#"{"protocolVersion":"2025-11-25","capabilities":[],"clientInfo":{"name":"c","version":"1"}}"#,
        r#"{"protocolVersion":"2025-11-25","capabilities":{}}"#,
        r#"{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":"c"}"#,
        r#"{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"version":"1"}}"#,
        r#"{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"c"}}"#,
        r#"{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"c","version":1}}"#,
        "[1]",
    ] {
        let mut session = Session::new();
        assert_eq!(
            session.receive(&server(), &call("0", "initialize", bad)),
            params("0"),
            "{bad}"
        );
        assert_eq!(session.phase(), Phase::New);
    }
    let mut session = Session::new();
    let bare = r#"{"jsonrpc":"2.0","id":0,"method":"initialize"}"#;
    assert_eq!(session.receive(&server(), bare), params("0"));
    assert_eq!(
        session
            .receive(&server(), &call("0", "initialize", good))
            .len(),
        1
    );
    assert_eq!(session.phase(), Phase::Greeted);
}

#[test]
fn a_greeted_session_takes_requests_and_is_ready_once_told() {
    let mut session = Session::new();
    session.receive(&server(), &init("2025-11-25"));
    assert_ne!(
        session.receive(&server(), &call("1", "tools/list", "{}")),
        invalid("1")
    );
    assert_eq!(session.phase(), Phase::Greeted);
    assert_eq!(session.receive(&server(), READY), Vec::new());
    assert_eq!(session.phase(), Phase::Ready);
    assert_eq!(session.receive(&server(), READY), Vec::new());
    assert_eq!(session.phase(), Phase::Ready);
    let resumed = Session::resumed(Revision::March2025, Phase::Ready);
    assert_eq!(resumed.phase(), Phase::Ready);
    assert_eq!(resumed.revision(), Revision::March2025);
    assert_eq!(resumed.pending(), 0);
}

#[test]
fn what_is_no_request_of_the_protocol_is_refused_by_its_id() {
    let mut session = ready("2025-11-25");
    let server = server();
    let unreadable = error("null", -32700, "Parse error");
    assert_eq!(session.receive(&server, "{"), unreadable);
    assert_eq!(session.receive(&server, ""), unreadable);
    // JSON that is too deep, too long or names a member twice is JSON.
    let deep = "[".repeat(200) + &"]".repeat(200);
    assert_eq!(session.receive(&server, &deep), invalid("null"));
    let small = Server::new(Info::new("a", "1"), Limits::new().bytes(8));
    assert_eq!(
        session.receive(&small, r#"{"jsonrpc":"2.0"}"#),
        invalid("null")
    );
    let twice = r#"{"jsonrpc":"2.0","id":1,"id":2,"method":"ping"}"#;
    assert_eq!(session.receive(&server, twice), invalid("null"));

    assert_eq!(session.receive(&server, "[]"), invalid("null"));
    assert_eq!(session.receive(&server, "1"), invalid("null"));
    assert_eq!(
        session.receive(&server, r#"{"jsonrpc":"2.0","id":3}"#),
        invalid("3")
    );
    for id in ["null", "1.5"] {
        let message = format!(r#"{{"jsonrpc":"2.0","id":{id}}}"#);
        assert_eq!(session.receive(&server, &message), invalid("null"), "{id}");
    }
    // An id is a string or an integer, never null.
    for id in ["null", "1.5", "1e2", "1E2"] {
        assert_eq!(
            session.receive(&server, &call(id, "ping", "{}")),
            invalid("null"),
            "{id}"
        );
    }
    for id in ["1", "-7", "0", r#""a""#, r#""""#] {
        assert_eq!(
            session.receive(&server, &call(id, "ping", "{}")),
            result(id, "{}"),
            "{id}"
        );
    }
    // An envelope of JSON-RPC 1.0 is no request of the protocol.
    let old = r#"{"method":"ping","params":[],"id":1}"#;
    assert_eq!(session.receive(&server, old), invalid("1"));
    let old = r#"{"method":"ping","params":[],"id":1.5}"#;
    assert_eq!(session.receive(&server, old), invalid("null"));
    let old = r#"{"method":"notifications/initialized","params":[],"id":null}"#;
    let mut greeted = Session::resumed(Revision::GREETED, Phase::Greeted);
    assert_eq!(greeted.receive(&server, old), Vec::new());
    assert_eq!(greeted.phase(), Phase::Greeted);

    assert_eq!(
        session.receive(&server, &call("1", "nope", "{}")),
        error("1", -32601, "Method not found")
    );
    assert_eq!(
        session.receive(&server, &call("1", "tools/list", "[]")),
        params("1")
    );
}

#[test]
fn a_reply_and_an_unknown_notification_are_passed_over() {
    let mut session = ready("2025-11-25");
    for message in [
        r#"{"jsonrpc":"2.0","result":{},"id":9}"#,
        r#"{"jsonrpc":"2.0","error":{"code":-1,"message":"no"},"id":9}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/nope"}"#,
        r#"{"jsonrpc":"2.0","method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled"}"#,
    ] {
        assert_eq!(session.receive(&server(), message), Vec::new(), "{message}");
    }
    assert!(is_reply(
        lunarlight_json::parse(r#"{"result":1}"#, &Options::new())
            .unwrap()
            .root()
    ));
    for not in [r#"{"result":1,"method":"a"}"#, r#"{"id":1}"#, "[]"] {
        let document = lunarlight_json::parse(not, &Options::new()).unwrap();
        assert!(!is_reply(document.root()), "{not}");
    }
}

#[test]
fn the_tools_are_listed_a_page_at_a_time() {
    let mut session = ready("2025-11-25");
    let add = format!(
        r#"{{"name":"add","title":"Add","description":"Adds.","inputSchema":{ADD},"outputSchema":{SUM}}}"#
    );
    let echo = format!(r#"{{"name":"echo","inputSchema":{OBJECT}}}"#);
    let third = format!(r#"{{"name":"third","inputSchema":{OBJECT}}}"#);
    let first = format!(r#"{{"tools":[{add},{echo}],"nextCursor":"2"}}"#);
    assert_eq!(
        session.receive(&server(), &call("1", "tools/list", "{}")),
        result("1", &first)
    );
    let plain = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    assert_eq!(session.receive(&server(), plain), result("1", &first));
    let second = format!(r#"{{"tools":[{third}]}}"#);
    assert_eq!(
        session.receive(&server(), &call("1", "tools/list", r#"{"cursor":"2"}"#)),
        result("1", &second)
    );
    let one = format!(r#"{{"tools":[{echo},{third}]}}"#);
    assert_eq!(
        session.receive(&server(), &call("1", "tools/list", r#"{"cursor":"1"}"#)),
        result("1", &one)
    );
    for cursor in [
        r#""3""#, r#""0""#, r#""02""#, r#""+2""#, r#""x""#, r#""""#, "2", "null", r#""-1""#,
    ] {
        let params_of = format!(r#"{{"cursor":{cursor}}}"#);
        assert_eq!(
            session.receive(&server(), &call("1", "tools/list", &params_of)),
            params("1"),
            "{cursor}"
        );
    }
    // A title and an output schema have a form from 2025-06-18 on.
    let mut old = ready("2025-03-26");
    let add = format!(r#"{{"name":"add","description":"Adds.","inputSchema":{ADD}}}"#);
    let first = format!(r#"{{"tools":[{add},{echo}],"nextCursor":"2"}}"#);
    assert_eq!(
        old.receive(&server(), &call("1", "tools/list", "{}")),
        result("1", &first)
    );
    let mut middle = ready("2025-06-18");
    let steps = middle.receive(&server(), &call("1", "tools/list", "{}"));
    assert!(matches!(steps.as_slice(), [Step::Reply(reply)] if reply.contains("outputSchema")));
    // A page as long as the list has no next.
    let wide = Server::new(Info::new("a", "1"), Limits::new().page(1))
        .tool(Tool::new("echo", OBJECT))
        .unwrap();
    let whole = format!(r#"{{"tools":[{echo}]}}"#);
    assert_eq!(
        old.receive(&wide, &call("1", "tools/list", "{}")),
        result("1", &whole)
    );
    assert_eq!(
        old.receive(&bare().changing(), &call("1", "tools/list", "{}")),
        result("1", r#"{"tools":[]}"#)
    );
}

#[test]
fn a_tool_is_listed_with_the_hints_it_was_given_and_no_other() {
    let listed = |hints: Option<Hints>| {
        let tool = Tool::new("t", OBJECT);
        let tool = hints.map_or(tool.clone(), |hints| tool.hints(hints));
        let server = bare().tool(tool).unwrap();
        let mut session = Session::resumed(Revision::March2025, Phase::Ready);
        session.receive(&server, &call("1", "tools/list", "{}"))
    };
    let said = |annotations: &str| {
        result(
            "1",
            &format!(r#"{{"tools":[{{"name":"t","inputSchema":{OBJECT}{annotations}}}]}}"#),
        )
    };
    assert_eq!(listed(None), said(""));
    assert_eq!(listed(Some(Hints::new())), said(""));
    assert_eq!(
        listed(Some(Hints::new().read_only(true))),
        said(r#","annotations":{"readOnlyHint":true}"#)
    );
    let all = Hints::new()
        .read_only(false)
        .destructive(true)
        .idempotent(false)
        .open_world(true);
    let all_said = r#"{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":true}"#;
    assert_eq!(
        listed(Some(all)),
        said(&format!(r#","annotations":{all_said}"#))
    );
}

#[test]
fn a_call_of_a_tool_asks_the_application_and_writes_what_it_gave() {
    let mut session = ready("2025-11-25");
    let server = server();
    let steps = session.receive(
        &server,
        &call("1", "tools/call", r#"{"name":"add","arguments":{"a": 1}}"#),
    );
    let question = asked(&steps);
    assert_eq!(question.ticket(), Ticket::of(1));
    assert_eq!(question.ticket().number(), 1);
    assert!(!question.wants_progress());
    let ask = Ask::Tool {
        name: "add".to_owned(),
        arguments: r#"{"a": 1}"#.to_owned(),
    };
    assert_eq!(question.ask(), &ask);
    assert_eq!(session.pending(), 1);
    let given = ToolResult::new(vec![Content::text("3")]).structured("{ \"sum\": 3 }");
    let reply = session.answer(&server, Ticket::of(1), &Outcome::Tool(given));
    assert_eq!(
        vec![Step::Reply(written(reply))],
        result(
            "1",
            r#"{"content":[{"type":"text","text":"3"}],"structuredContent":{"sum":3}}"#
        )
    );
    assert_eq!(session.pending(), 0);
    assert_eq!(
        kind(session.answer(&server, Ticket::of(1), &text("a"))),
        ("unasked", None)
    );

    // A call without arguments has none, and the next ticket is the next.
    let steps = session.receive(&server, &call(r#""b""#, "tools/call", r#"{"name":"echo"}"#));
    let ask = Ask::Tool {
        name: "echo".to_owned(),
        arguments: "{}".to_owned(),
    };
    assert_eq!(asked(&steps).ask(), &ask);
    assert_eq!(asked(&steps).ticket(), Ticket::of(2));
    let reply = session.answer(&server, Ticket::of(2), &text("hi"));
    assert_eq!(
        vec![Step::Reply(written(reply))],
        result(r#""b""#, r#"{"content":[{"type":"text","text":"hi"}]}"#)
    );

    for bad in [
        r#"{"name":"nope"}"#,
        r#"{"name":1}"#,
        r#"{"arguments":{}}"#,
        r#"{"name":"echo","arguments":[]}"#,
        r#"{"name":"echo","arguments":null}"#,
        r#"{"name":"echo","_meta":1}"#,
        r#"{"name":"echo","_meta":{"progressToken":1.5}}"#,
        r#"{"name":"echo","_meta":{"progressToken":true}}"#,
    ] {
        assert_eq!(
            session.receive(&server, &call("1", "tools/call", bad)),
            params("1"),
            "{bad}"
        );
    }
    let bare = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call"}"#;
    assert_eq!(session.receive(&server, bare), params("1"));
    assert_eq!(session.pending(), 0);
}

#[test]
fn arguments_off_the_schema_are_the_tools_failure_from_november_2025_on() {
    let server = server();
    for (arguments, said) in [
        ("{}", r#"\"/a\" (required)"#),
        (r#"{"a":"x"}"#, r#"\"/a\" (type)"#),
    ] {
        let message = call(
            "1",
            "tools/call",
            &format!(r#"{{"name":"add","arguments":{arguments}}}"#),
        );
        let mut session = ready("2025-11-25");
        let off = format!(
            r#"{{"content":[{{"type":"text","text":"The arguments do not meet the tool's input schema at {said}."}}],"isError":true}}"#
        );
        assert_eq!(session.receive(&server, &message), result("1", &off));
        assert_eq!(session.pending(), 0);
        for revision in ["2025-06-18", "2025-03-26"] {
            let mut session = ready(revision);
            assert_eq!(session.receive(&server, &message), params("1"));
        }
    }
}

/// What a session of `2025-11-25` answers a call of `tool`, the tool `t`,
/// with `arguments` with.
fn called(tool: Tool, arguments: &str) -> Vec<Step> {
    let server = bare().tool(tool).unwrap();
    let params = format!(r#"{{"name":"t","arguments":{arguments}}}"#);
    ready("2025-11-25").receive(&server, &call("1", "tools/call", &params))
}

/// The tool's own failure that says its arguments are off `at`.
fn off(at: &str) -> Vec<Step> {
    result(
        "1",
        &format!(
            r#"{{"content":[{{"type":"text","text":"The arguments do not meet the tool's input schema at {at}."}}],"isError":true}}"#
        ),
    )
}

#[test]
fn each_place_that_is_off_is_named_up_to_a_bound() {
    let numbers = r#"{"type":"object","additionalProperties":{"type":"integer"}}"#;
    let texts = |count: usize| {
        let members: Vec<String> = (0..count).map(|at| format!(r#""m{at}":"x""#)).collect();
        called(
            Tool::new("t", numbers),
            &format!("{{{}}}", members.join(",")),
        )
    };
    let named = |count: usize| {
        let places: Vec<String> = (0..count)
            .map(|at| format!(r#"\"/m{at}\" (type)"#))
            .collect();
        places.join(", ")
    };
    assert_eq!(texts(2), off(&named(2)));
    assert_eq!(texts(16), off(&named(16)));
    let more = format!("{} and elsewhere", named(16));
    assert_eq!(texts(17), off(&more));
}

#[test]
fn a_format_holds_a_call_where_the_tool_asserts_it() {
    let input = r#"{"type":"object","properties":{"mail":{"format":"email"}}}"#;
    let arguments = r#"{"mail":"hunter2"}"#;
    let asks = called(Tool::new("t", input), arguments);
    assert!(matches!(asks.as_slice(), [Step::Ask(_)]), "{asks:?}");
    let asserting = || Tool::new("t", input).asserting_formats();
    assert_eq!(called(asserting(), arguments), off(r#"\"/mail\" (format)"#));
    let asks = called(asserting(), r#"{"mail":"ada@example.com"}"#);
    assert!(matches!(asks.as_slice(), [Step::Ask(_)]), "{asks:?}");
}

#[test]
fn arguments_the_schema_reader_cannot_read_are_refused_as_parameters() {
    // A schema reads a value within a mebibyte, and a session a message
    // within four.
    let pad = "x".repeat(1024 * 1024);
    let refused = called(Tool::new("t", OBJECT), &format!(r#"{{"pad":"{pad}"}}"#));
    assert_eq!(refused, params("1"));
}

#[test]
fn an_answer_that_does_not_fit_leaves_the_question_open() {
    let server = server();
    let mut session = ready("2025-11-25");
    session.receive(
        &server,
        &call("1", "tools/call", r#"{"name":"add","arguments":{"a":1}}"#),
    );
    let ticket = Ticket::of(1);
    let given =
        |structured: &str| Outcome::Tool(ToolResult::new(Vec::new()).structured(structured));
    assert_eq!(
        kind(session.answer(&server, Ticket::of(2), &text("a"))),
        ("unasked", None)
    );
    assert_eq!(
        kind(session.answer(&server, Ticket::of(0), &text("a"))),
        ("unasked", None)
    );
    for outcome in [
        Outcome::Resource(Vec::new()),
        Outcome::Prompt(Prompted::new()),
        Outcome::NotFound,
    ] {
        assert_eq!(
            kind(session.answer(&server, ticket, &outcome)),
            ("mismatched", None)
        );
    }
    for bad in ["{", "[]", "1", r#"{"sum":1,"sum":2}"#, ""] {
        assert_eq!(
            kind(session.answer(&server, ticket, &given(bad))),
            ("bad_structured", None)
        );
    }
    // The tool promises an object with a sum.
    assert_eq!(
        kind(session.answer(&server, ticket, &text("3"))),
        ("off_schema", None)
    );
    assert_eq!(
        kind(session.answer(&server, ticket, &given("{}"))),
        ("off_schema", Some("required"))
    );
    assert_eq!(session.pending(), 1);
    // Its own failure promises nothing.
    let failed = Outcome::Tool(ToolResult::new(vec![Content::text("no")]).failed());
    assert_eq!(
        vec![Step::Reply(written(
            session.answer(&server, ticket, &failed)
        ))],
        result(
            "1",
            r#"{"content":[{"type":"text","text":"no"}],"isError":true}"#
        )
    );
    assert_eq!(session.pending(), 0);

    // The application's failure says no more than that.
    session.receive(&server, &call("2", "tools/call", r#"{"name":"echo"}"#));
    assert_eq!(
        vec![Step::Reply(written(session.answer(
            &server,
            Ticket::of(2),
            &Outcome::Failed
        )))],
        error("2", -32603, "Internal error")
    );
    // A tool the server has no more is held to no schema.
    session.receive(
        &server,
        &call("3", "tools/call", r#"{"name":"add","arguments":{"a":1}}"#),
    );
    assert_eq!(
        vec![Step::Reply(written(session.answer(
            &bare(),
            Ticket::of(3),
            &text("3")
        )))],
        result("3", r#"{"content":[{"type":"text","text":"3"}]}"#)
    );
}

#[test]
fn a_result_is_written_as_its_revision_has_it() {
    let server = server();
    let link = Outcome::Tool(ToolResult::new(vec![Content::link("file:///a", "a", None)]));
    let structured = Outcome::Tool(ToolResult::new(Vec::new()).structured("{\"sum\":\n3}"));
    let mut old = ready("2025-03-26");
    old.receive(
        &server,
        &call("1", "tools/call", r#"{"name":"add","arguments":{"a":1}}"#),
    );
    assert_eq!(
        kind(old.answer(&server, Ticket::of(1), &link)),
        ("unsupported", None)
    );
    assert_eq!(
        kind(old.answer(
            &server,
            Ticket::of(1),
            &Outcome::Tool(ToolResult::new(Vec::new()).structured("{}"))
        )),
        ("off_schema", Some("required"))
    );
    assert_eq!(
        vec![Step::Reply(written(old.answer(
            &server,
            Ticket::of(1),
            &structured
        )))],
        result("1", r#"{"content":[]}"#)
    );
    let mut middle = ready("2025-06-18");
    middle.receive(
        &server,
        &call("1", "tools/call", r#"{"name":"add","arguments":{"a":1}}"#),
    );
    assert_eq!(
        vec![Step::Reply(written(middle.answer(
            &server,
            Ticket::of(1),
            &structured
        )))],
        result("1", r#"{"content":[],"structuredContent":{"sum":3}}"#)
    );
    middle.receive(&server, &call("2", "tools/call", r#"{"name":"echo"}"#));
    assert_eq!(
        vec![Step::Reply(written(middle.answer(
            &server,
            Ticket::of(2),
            &link
        )))],
        result(
            "2",
            r#"{"content":[{"type":"resource_link","uri":"file:///a","name":"a"}]}"#
        )
    );
}

#[test]
fn resources_are_listed_and_read() {
    let server = server();
    let mut session = ready("2025-11-25");
    assert_eq!(
        session.receive(&server, &call("1", "resources/list", "{}")),
        result(
            "1",
            r#"{"resources":[{"uri":"file:///a","name":"a","title":"A","description":"First.","mimeType":"text/plain"}]}"#
        )
    );
    assert_eq!(
        session.receive(&server, &call("1", "resources/templates/list", "{}")),
        result(
            "1",
            r#"{"resourceTemplates":[{"uriTemplate":"file:///{p}","name":"files"}]}"#
        )
    );
    let mut old = ready("2025-03-26");
    assert_eq!(
        old.receive(&server, &call("1", "resources/list", "{}")),
        result(
            "1",
            r#"{"resources":[{"uri":"file:///a","name":"a","description":"First.","mimeType":"text/plain"}]}"#
        )
    );
    assert_eq!(
        session.receive(&server, &call("1", "resources/list", r#"{"cursor":"1"}"#)),
        params("1")
    );

    let steps = session.receive(
        &server,
        &call("1", "resources/read", r#"{"uri":"file:///a"}"#),
    );
    let ask = Ask::Resource {
        uri: "file:///a".to_owned(),
    };
    assert_eq!(asked(&steps).ask(), &ask);
    let contents = Outcome::Resource(vec![
        Contents::text("file:///a", Some("text/plain"), "hi"),
        Contents::blob("file:///a", None, b"foo"),
    ]);
    assert_eq!(
        kind(session.answer(&server, Ticket::of(1), &text("a"))),
        ("mismatched", None)
    );
    assert_eq!(
        vec![Step::Reply(written(session.answer(
            &server,
            Ticket::of(1),
            &contents
        )))],
        result(
            "1",
            r#"{"contents":[{"uri":"file:///a","mimeType":"text/plain","text":"hi"},{"uri":"file:///a","blob":"Zm9v"}]}"#
        )
    );
    // Any URI within the limits is asked for, and may not be there.
    let sixteen = r#"{"uri":"file:///abcdefgh"}"#;
    let steps = session.receive(&server, &call("2", "resources/read", sixteen));
    assert_eq!(asked(&steps).ticket(), Ticket::of(2));
    let reply = written(session.answer(&server, Ticket::of(2), &Outcome::NotFound));
    assert_eq!(
        reply,
        r#"{"jsonrpc":"2.0","error":{"code":-32002,"message":"Resource not found","data":{"uri":"file:///abcdefgh"}},"id":2}"#
    );
    for bad in [
        r#"{"uri":"file:///abcdefghi"}"#,
        r#"{"uri":""}"#,
        r#"{"uri":1}"#,
        "{}",
        r#"{"uri":"a","_meta":[]}"#,
    ] {
        assert_eq!(
            session.receive(&server, &call("3", "resources/read", bad)),
            params("3"),
            "{bad}"
        );
    }
    let bare = r#"{"jsonrpc":"2.0","id":3,"method":"resources/read"}"#;
    assert_eq!(session.receive(&server, bare), params("3"));
    assert_eq!(session.pending(), 0);
}

#[test]
fn prompts_are_listed_and_given_their_arguments_in_order() {
    let server = server();
    let mut session = ready("2025-11-25");
    assert_eq!(
        session.receive(&server, &call("1", "prompts/list", "{}")),
        result(
            "1",
            r#"{"prompts":[{"name":"review","title":"Review","description":"Reviews.","arguments":[{"name":"code","description":"Code.","required":true},{"name":"style"}]}]}"#
        )
    );
    let plain = bare().prompt(Prompt::new("plain")).unwrap();
    assert_eq!(
        session.receive(&plain, &call("1", "prompts/list", "{}")),
        result("1", r#"{"prompts":[{"name":"plain"}]}"#)
    );
    let steps = session.receive(&plain, &call("1", "prompts/get", r#"{"name":"plain"}"#));
    let ask = Ask::Prompt {
        name: "plain".to_owned(),
        arguments: Vec::new(),
    };
    assert_eq!(asked(&steps).ask(), &ask);
    session
        .answer(&plain, Ticket::of(1), &Outcome::Failed)
        .unwrap();

    let given = r#"{"name":"review","arguments":{"style":"terse","code":"fn"}}"#;
    let steps = session.receive(&server, &call("2", "prompts/get", given));
    let ask = Ask::Prompt {
        name: "review".to_owned(),
        arguments: vec![
            ("code".to_owned(), "fn".to_owned()),
            ("style".to_owned(), "terse".to_owned()),
        ],
    };
    assert_eq!(asked(&steps).ask(), &ask);
    assert_eq!(
        kind(session.answer(&server, Ticket::of(2), &text("a"))),
        ("mismatched", None)
    );
    let prompted = Prompted::new()
        .description("d")
        .user(Content::text("u"))
        .assistant(Content::text("a"));
    assert_eq!(
        vec![Step::Reply(written(session.answer(
            &server,
            Ticket::of(2),
            &Outcome::Prompt(prompted)
        )))],
        result(
            "2",
            r#"{"description":"d","messages":[{"role":"user","content":{"type":"text","text":"u"}},{"role":"assistant","content":{"type":"text","text":"a"}}]}"#
        )
    );
    let only = r#"{"name":"review","arguments":{"code":"fn"}}"#;
    let steps = session.receive(&server, &call("3", "prompts/get", only));
    let ask = Ask::Prompt {
        name: "review".to_owned(),
        arguments: vec![("code".to_owned(), "fn".to_owned())],
    };
    assert_eq!(asked(&steps).ask(), &ask);
    assert_eq!(
        vec![Step::Reply(written(session.answer(
            &server,
            Ticket::of(3),
            &Outcome::Prompt(Prompted::new())
        )))],
        result("3", r#"{"messages":[]}"#)
    );
}

#[test]
fn a_prompt_takes_the_arguments_it_names_and_needs_those_it_requires() {
    let server = server();
    let mut session = ready("2025-11-25");
    let only = r#"{"name":"review","arguments":{"code":"fn"}}"#;
    for bad in [
        r#"{"name":"nope"}"#,
        r#"{"name":1}"#,
        "{}",
        r#"{"name":"review"}"#,
        r#"{"name":"review","arguments":{"style":"terse"}}"#,
        r#"{"name":"review","arguments":{"code":"fn","other":"x"}}"#,
        r#"{"name":"review","arguments":{"code":1}}"#,
        r#"{"name":"review","arguments":{"code":"fn","style":null}}"#,
        r#"{"name":"review","arguments":[]}"#,
        r#"{"name":"review","arguments":{"code":"fn"},"_meta":{"progressToken":[]}}"#,
    ] {
        assert_eq!(
            session.receive(&server, &call("4", "prompts/get", bad)),
            params("4"),
            "{bad}"
        );
    }
    let bare = r#"{"jsonrpc":"2.0","id":4,"method":"prompts/get"}"#;
    assert_eq!(session.receive(&server, bare), params("4"));

    let mut old = ready("2025-03-26");
    old.receive(&server, &call("1", "prompts/get", only));
    let link = Prompted::new().user(Content::link("file:///a", "a", None));
    assert_eq!(
        kind(old.answer(&server, Ticket::of(1), &Outcome::Prompt(link))),
        ("unsupported", None)
    );
    assert_eq!(
        old.receive(&server, &call("2", "prompts/list", "{}")),
        result(
            "2",
            r#"{"prompts":[{"name":"review","description":"Reviews.","arguments":[{"name":"code","description":"Code.","required":true},{"name":"style"}]}]}"#
        )
    );
}

mod flow;
mod lines;
