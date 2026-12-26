use std::time::Duration;

use lunarlight_http::Headers;

use super::*;
use crate::content::{Content, Contents, Prompted, ToolResult};
use crate::limits::Limits;
use crate::server::{Argument, Info, Prompt, Resource, Template, Tool};

const OBJECT: &str = r#"{"type":"object"}"#;
const META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
const WHO: &str =
    r#""_meta":{"io.modelcontextprotocol/serverInfo":{"name":"acme","version":"2.0.0"}}"#;

fn bare() -> Server {
    Server::new(Info::new("acme", "2.0.0"), Limits::new())
}

fn server() -> Server {
    bare()
        .tool(Tool::new("add", r#"{"type":"object","required":["a"]}"#))
        .unwrap()
        .resource(Resource::new("file:///a", "a"))
        .unwrap()
        .template(Template::new("file:///{p}", "files"))
        .unwrap()
        .prompt(Prompt::new("review").argument(Argument::new("code")))
        .unwrap()
}

/// The headers of a request of `method`, of `name` where it has one.
fn said(method: &str, name: Option<&str>) -> Mirrored {
    let mut headers = vec![
        ("MCP-Protocol-Version", "2026-07-28"),
        ("Mcp-Method", method),
    ];
    headers.extend(name.map(|name| ("Mcp-Name", name)));
    Mirrored::of(&Headers::received(headers))
}

/// The request of `method` with the members `params`, which states what it
/// has to.
fn call(method: &str, params: &str) -> String {
    let more = if params.is_empty() { "" } else { "," };
    format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{{{params}{more}{META}}}}}"#)
}

/// The status and the reply of what was answered at once.
fn reply(opened: Opened) -> (u16, String) {
    match opened {
        Opened::Reply { status, reply } => (status, reply),
        other => panic!("not answered at once: {other:?}"),
    }
}

fn asked(opened: Opened) -> Exchange {
    match opened {
        Opened::Ask(exchange) => exchange,
        other => panic!("nothing asked: {other:?}"),
    }
}

fn result(result: &str) -> (u16, String) {
    let reply = format!(r#"{{"jsonrpc":"2.0","result":{result},"id":1}}"#);
    (200, reply)
}

fn error(status: u16, id: &str, error: &str) -> (u16, String) {
    let reply = format!(r#"{{"jsonrpc":"2.0","error":{{{error}}},"id":{id}}}"#);
    (status, reply)
}

fn invalid_params() -> (u16, String) {
    error(400, "1", r#""code":-32602,"message":"Invalid params""#)
}

fn invalid_request(id: &str) -> (u16, String) {
    error(400, id, r#""code":-32600,"message":"Invalid Request""#)
}

fn mismatch() -> (u16, String) {
    error(400, "1", r#""code":-32020,"message":"Header mismatch""#)
}

fn not_found() -> (u16, String) {
    error(404, "1", r#""code":-32601,"message":"Method not found""#)
}

#[test]
fn a_server_is_discovered_with_every_revision_it_speaks() {
    let discovered = |server: &Server| {
        let mirrored = said("server/discover", None);
        reply(Exchange::open(
            server,
            &mirrored,
            &call("server/discover", ""),
        ))
    };
    let versions = r#"["2026-07-28","2025-11-25","2025-06-18","2025-03-26"]"#;
    assert_eq!(
        discovered(&bare()),
        result(&format!(
            r#"{{"resultType":"complete","supportedVersions":{versions},"capabilities":{{}},"ttlMs":0,"cacheScope":"private",{WHO}}}"#
        ))
    );
    // A list that changes is not said to: a client is told of none.
    let told = server()
        .instructions("Add.")
        .changing()
        .fresh_for(Duration::from_millis(1500))
        .shared();
    assert_eq!(
        discovered(&told),
        result(&format!(
            r#"{{"resultType":"complete","supportedVersions":{versions},"capabilities":{{"prompts":{{}},"resources":{{}},"tools":{{}}}},"instructions":"Add.","ttlMs":1500,"cacheScope":"public",{WHO}}}"#
        ))
    );
}

#[test]
fn a_time_no_host_counts_is_cut_to_the_longest_that_each_does() {
    assert_eq!(
        bare().fresh_for(Duration::MAX).fresh(),
        9_007_199_254_740_991
    );
    // One that a count of 64 bits holds, and a double does not.
    assert_eq!(
        bare().fresh_for(Duration::from_secs(1 << 53)).fresh(),
        9_007_199_254_740_991
    );
}

#[test]
fn a_list_says_it_is_whole_and_how_long_it_may_be_kept() {
    for (method, key, item) in [
        (
            "tools/list",
            "tools",
            r#"{"name":"add","inputSchema":{"type":"object","required":["a"]}}"#,
        ),
        (
            "resources/list",
            "resources",
            r#"{"uri":"file:///a","name":"a"}"#,
        ),
        (
            "resources/templates/list",
            "resourceTemplates",
            r#"{"uriTemplate":"file:///{p}","name":"files"}"#,
        ),
        (
            "prompts/list",
            "prompts",
            r#"{"name":"review","arguments":[{"name":"code"}]}"#,
        ),
    ] {
        let opened = Exchange::open(&server(), &said(method, None), &call(method, ""));
        assert_eq!(
            reply(opened),
            result(&format!(
                r#"{{"resultType":"complete","{key}":[{item}],"ttlMs":0,"cacheScope":"private",{WHO}}}"#
            ))
        );
        // A method the server has nothing for is none it has.
        let none = Exchange::open(&bare(), &said(method, None), &call(method, ""));
        assert_eq!(reply(none), not_found());
    }
}

#[test]
fn a_call_asks_the_application_and_is_answered_with_what_it_gave() {
    let mirrored = said("tools/call", Some("add"));
    let body = call("tools/call", r#""name":"add","arguments":{"a":1}"#);
    let exchange = asked(Exchange::open(&server(), &mirrored, &body));
    assert_eq!(
        exchange.ask(),
        &Ask::Tool {
            name: "add".to_owned(),
            arguments: r#"{"a":1}"#.to_owned(),
        }
    );
    assert!(!exchange.wants_progress());
    let answer = |outcome: &Outcome| exchange.answer(&server(), outcome);
    let given = ToolResult::new(vec![Content::text("3")]).structured(r#"{"sum":3}"#);
    assert_eq!(
        answer(&Outcome::Tool(given)).unwrap(),
        result(&format!(
            r#"{{"resultType":"complete","content":[{{"type":"text","text":"3"}}],"structuredContent":{{"sum":3}},{WHO}}}"#
        ))
        .1
    );
    assert_eq!(
        answer(&Outcome::Failed).unwrap(),
        error(200, "1", r#""code":-32603,"message":"Internal error""#).1
    );
    let other = answer(&Outcome::Prompt(Prompted::new())).unwrap_err();
    assert_eq!(other.kind(), "mismatched");
}

#[test]
fn arguments_off_the_schema_are_the_tools_own_failure() {
    let mirrored = said("tools/call", Some("add"));
    let opened = Exchange::open(&server(), &mirrored, &call("tools/call", r#""name":"add""#));
    let (status, reply) = reply(opened);
    assert_eq!(status, 200);
    assert!(
        reply.contains(r#""result":{"resultType":"complete","content":[{"type":"text""#),
        "{reply}"
    );
    assert!(reply.contains(r#""isError":true,"_meta":"#), "{reply}");
}

#[test]
fn a_resource_is_read_for_its_client_alone_and_one_not_there_is_invalid() {
    let uri = "file:///b";
    let body = call("resources/read", r#""uri":"file:///b""#);
    let shared = server().fresh_for(Duration::from_secs(9)).shared();
    let opened = Exchange::open(&shared, &said("resources/read", Some(uri)), &body);
    let exchange = asked(opened);
    let contents = Outcome::Resource(vec![Contents::text(uri, None, "b")]);
    assert_eq!(
        exchange.answer(&shared, &contents).unwrap(),
        result(&format!(
            r#"{{"resultType":"complete","contents":[{{"uri":"file:///b","text":"b"}}],"ttlMs":0,"cacheScope":"private",{WHO}}}"#
        ))
        .1
    );
    assert_eq!(
        exchange.answer(&shared, &Outcome::NotFound).unwrap(),
        error(
            200,
            "1",
            r#""code":-32602,"message":"Resource not found","data":{"uri":"file:///b"}"#
        )
        .1
    );
}

#[test]
fn a_prompt_is_given_its_messages() {
    let mirrored = said("prompts/get", Some("review"));
    let body = call("prompts/get", r#""name":"review""#);
    let exchange = asked(Exchange::open(&server(), &mirrored, &body));
    let prompted = Outcome::Prompt(Prompted::new().user(Content::text("Look.")));
    assert_eq!(
        exchange.answer(&server(), &prompted).unwrap(),
        result(&format!(
            r#"{{"resultType":"complete","messages":[{{"role":"user","content":{{"type":"text","text":"Look."}}}}],{WHO}}}"#
        ))
        .1
    );
}

#[test]
fn a_client_that_gave_a_token_is_told_how_far_its_request_has_come() {
    let mirrored = said("tools/call", Some("add"));
    let token = r#""progressToken":"t","io.modelcontextprotocol/protocolVersion""#;
    let body = call("tools/call", r#""name":"add","arguments":{"a":1}"#)
        .replace(r#""io.modelcontextprotocol/protocolVersion""#, token);
    let mut exchange = asked(Exchange::open(&server(), &mirrored, &body));
    assert!(exchange.wants_progress());
    assert_eq!(
        exchange
            .progress(1.0, Some(2.0), Some("half"))
            .unwrap()
            .as_deref(),
        Some(
            r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":"t","progress":1,"total":2,"message":"half"}}"#
        )
    );
    let again = exchange.progress(1.0, None, None).unwrap_err();
    assert_eq!(again.kind(), "bad_progress");
}

#[test]
fn a_request_states_its_revision_and_what_its_client_can_do() {
    let mirrored = said("tools/list", None);
    let opened = |params: &str| {
        let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/list"{params}}}"#);
        reply(Exchange::open(&server(), &mirrored, &body))
    };
    let version = r#""io.modelcontextprotocol/protocolVersion""#;
    let can = r#""io.modelcontextprotocol/clientCapabilities""#;
    for params in [
        String::new(),
        r#","params":[]"#.to_owned(),
        r#","params":{}"#.to_owned(),
        r#","params":{"_meta":1}"#.to_owned(),
        format!(r#","params":{{"_meta":{{{can}:{{}}}}}}"#),
        format!(r#","params":{{"_meta":{{{version}:1,{can}:{{}}}}}}"#),
        format!(r#","params":{{"_meta":{{{version}:"2026-07-28"}}}}"#),
        format!(r#","params":{{"_meta":{{{version}:"2026-07-28",{can}:[]}}}}"#),
    ] {
        assert_eq!(opened(&params), invalid_params(), "{params}");
    }
}

#[test]
fn a_revision_this_server_answers_no_request_of_is_told_those_it_speaks() {
    for other in ["1900-01-01", "2025-11-25"] {
        let headers = Headers::received([("MCP-Protocol-Version", other)]);
        let body = call("tools/list", "").replace("2026-07-28", other);
        let opened = Exchange::open(&server(), &Mirrored::of(&headers), &body);
        assert_eq!(
            reply(opened),
            error(
                400,
                "1",
                &format!(
                    r#""code":-32022,"message":"Unsupported protocol version","data":{{"supported":["2026-07-28","2025-11-25","2025-06-18","2025-03-26"],"requested":"{other}"}}"#
                )
            )
        );
    }
}

#[test]
fn headers_that_do_not_say_what_the_body_says_are_refused() {
    let opened = |headers: &[(&str, &str)], body: &str| {
        let mirrored = Mirrored::of(&Headers::received(headers.iter().copied()));
        Exchange::open(&server(), &mirrored, body)
    };
    let version = ("MCP-Protocol-Version", "2026-07-28");
    let tool = call("tools/call", r#""name":"add","arguments":{"a":1}"#);
    let method = ("Mcp-Method", "tools/call");
    let name = ("Mcp-Name", "add");
    assert_eq!(
        asked(opened(&[version, method, name], &tool)).ask(),
        &Ask::Tool {
            name: "add".to_owned(),
            arguments: r#"{"a":1}"#.to_owned(),
        }
    );
    let encoded = ("Mcp-Name", "=?base64?YWRk?=");
    asked(opened(&[version, method, encoded], &tool));
    for headers in [
        &[method, name][..],
        &[("MCP-Protocol-Version", "2025-11-25"), method, name],
        &[version, name],
        &[version, ("Mcp-Method", "tools/list"), name],
        &[version, method],
        &[version, method, ("Mcp-Name", "sub")],
        &[version, method, ("Mcp-Name", "=?base64?YWR?=")],
    ] {
        assert_eq!(reply(opened(headers, &tool)), mismatch(), "{headers:?}");
    }
    let read = call("resources/read", r#""uri":"file:///a""#);
    let reads = ("Mcp-Method", "resources/read");
    assert_eq!(reply(opened(&[version, reads, name], &read)), mismatch());
    let prompt = call("prompts/get", r#""name":"review""#);
    let gets = ("Mcp-Method", "prompts/get");
    assert_eq!(reply(opened(&[version, gets, name], &prompt)), mismatch());
    // A request that names nothing is off its parameters, whatever a header
    // says.
    let nameless = call("tools/call", r#""name":1"#);
    let refused = reply(opened(&[version, method, name], &nameless));
    assert_eq!(refused, invalid_params());
}

#[test]
fn a_method_of_a_session_is_none_of_an_exchange() {
    for method in ["initialize", "ping", "subscriptions/listen", "tools/none"] {
        let opened = Exchange::open(&server(), &said(method, None), &call(method, ""));
        assert_eq!(reply(opened), not_found(), "{method}");
    }
}

#[test]
fn what_is_no_request_is_refused_and_a_notification_is_passed_over() {
    let opened = |body: &str| Exchange::open(&bare(), &said("tools/list", None), body);
    assert_eq!(
        reply(opened("{")),
        error(400, "null", r#""code":-32700,"message":"Parse error""#)
    );
    assert_eq!(reply(opened(r#"{"a":1,"a":1}"#)), invalid_request("null"));
    assert_eq!(reply(opened("[]")), invalid_request("null"));
    let batch = format!("[{}]", call("tools/list", ""));
    assert_eq!(reply(opened(&batch)), invalid_request("null"));
    // A reply is no request, and this revision takes none.
    let answers = r#"{"jsonrpc":"2.0","id":3,"result":{}}"#;
    assert_eq!(reply(opened(answers)).0, 400);
    let old = r#"{"id":3,"method":"tools/list","params":[]}"#;
    assert_eq!(reply(opened(old)), invalid_request("3"));
    for id in ["null", "1.5"] {
        let body = call("tools/list", "").replace(r#""id":1"#, &format!(r#""id":{id}"#));
        assert_eq!(reply(opened(&body)), invalid_request("null"), "{id}");
    }
    let cancelled = r#"{"jsonrpc":"2.0","method":"notifications/cancelled"}"#;
    assert!(matches!(opened(cancelled), Opened::Passed));
}

#[test]
fn it_prints_nothing_of_a_request() {
    let mirrored = said("tools/call", Some("add"));
    let body = call("tools/call", r#""name":"add","arguments":{"a":"hunter2"}"#);
    let opened = Exchange::open(&server(), &mirrored, &body);
    assert_eq!(
        format!("{opened:?}"),
        r#"Ask(Exchange { revision: July2026, ask: Tool { name: "add", arguments_bytes: 15 }, .. })"#
    );
    let replied = Opened::Reply {
        status: 200,
        reply: "hunter2".to_owned(),
    };
    assert_eq!(format!("{replied:?}"), "Reply { status: 200, bytes: 7 }");
    assert_eq!(format!("{:?}", Opened::Passed), "Passed");
}

#[test]
fn a_tool_with_a_schema_of_no_members_is_listed_whole() {
    let one = bare().tool(Tool::new("t", OBJECT)).unwrap();
    let opened = Exchange::open(&one, &said("tools/list", None), &call("tools/list", ""));
    assert!(
        reply(opened)
            .1
            .contains(&format!(r#""inputSchema":{OBJECT}"#))
    );
}
