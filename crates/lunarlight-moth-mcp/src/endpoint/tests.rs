use std::sync::mpsc;
use std::time::Duration;

use http::{Request, StatusCode};
use lunarlight_log::Line;
use lunarlight_mcp::typed::{About, Input, McpError, Structured};
use lunarlight_mcp::{Info, Limits};
use lunarlight_moth::{App, Connection, Fails, Hold, RateLimits, StartError, TestHost, Unheld};
use lunarlight_store::{Limit, Limiter, Rate};
use lunarlight_testkit::{FakeKv, StoppedClock, StoppedTimer, answered};

use super::*;
use crate::testing::{City, Forecast};
use crate::{Anyone, AppMcp};

const META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
const TOLD: &str = r#""_meta":{"progressToken":"t","io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;

/// Who calls, where a header says so: the tests' guard.
struct Caller;

impl<C> Extract<C> for Caller {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        if incoming.headers().contains_key("authorization") {
            Ok(Self)
        } else {
            Err(StatusCode::UNAUTHORIZED)
        }
    }
}

async fn forecast(Input(City { city }): Input<City>) -> Structured<Forecast> {
    Structured(Forecast {
        rain: city == "Utrecht",
    })
}

async fn guarded(_: Caller) -> &'static str {
    "called"
}

async fn hides() -> Result<String, ToolError> {
    Err(ToolError::hidden("the store is down"))
}

async fn shows() -> Result<String, ToolError> {
    Err(ToolError::shown("There is no such city."))
}

async fn counts(progress: Progress) -> &'static str {
    progress.come(1.0, Some(2.0), Some("half"));
    progress.come(1.0, None, None);
    progress.come(2.0, Some(2.0), None);
    "counted"
}

fn bare() -> Mcp<()> {
    Mcp::new(Info::new("acme", "1"), Limits::new(), Listening::here(8080))
}

fn tools() -> Result<Mcp<()>, McpError> {
    bare()
        .origin("https://inspector.example")
        .tool(About::reads("forecast", "Says the weather."), forecast)?
        .tool(About::adds("guarded", "Is called."), guarded)?
        .tool(About::destroys("hides", "Fails."), hides)?
        .tool(About::reads("shows", "Fails."), shows)
}

fn started<K: Hold>(app: App<(), K>) -> TestHost<(), K> {
    answered(TestHost::start(app.any_origin()))
        .unwrap()
        .unwrap()
}

fn host() -> TestHost<(), Unheld> {
    let app = App::new(()).mcp::<Anyone>("/mcp", tools().unwrap());
    started(app.unwrap())
}

/// A post of `body` with `headers`, sent to where the server listens.
fn post(body: &str, headers: &[(&str, &str)]) -> Request<Vec<u8>> {
    let mut request = Request::post("/mcp")
        .header("host", "localhost:8080")
        .header("accept", "application/json, text/event-stream");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(body.as_bytes().to_vec()).unwrap()
}

/// The call of the tool `name` in `2026-07-28`, with `arguments` and `meta`.
fn call(name: &str, arguments: &str, meta: &str) -> Request<Vec<u8>> {
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{arguments},{meta}}}}}"#
    );
    let headers = [
        ("mcp-protocol-version", "2026-07-28"),
        ("mcp-method", "tools/call"),
        ("mcp-name", name),
    ];
    post(&body, &headers)
}

/// The status and the body `host` answers `request` with.
fn said<K: Hold>(host: &TestHost<(), K>, request: Request<Vec<u8>>) -> (u16, String) {
    let response = answered(host.answer(request)).unwrap();
    let body = String::from_utf8(response.body().clone()).unwrap();
    (response.status().as_u16(), body)
}

/// The result of a call whose content is `text`, a failure where `failed`.
fn result(text: &str, failed: bool) -> (u16, String) {
    let failed = if failed { r#","isError":true"# } else { "" };
    let body = format!(
        r#"{{"jsonrpc":"2.0","result":{{"resultType":"complete","content":[{{"type":"text","text":"{text}"}}]{failed},"_meta":{{"io.modelcontextprotocol/serverInfo":{{"name":"acme","version":"1"}}}}}},"id":1}}"#
    );
    (200, body)
}

#[test]
fn a_tool_is_listed_by_its_types_and_what_it_does() {
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{{{META}}}}}"#);
    let headers = [
        ("mcp-protocol-version", "2026-07-28"),
        ("mcp-method", "tools/list"),
    ];
    let (status, listed) = said(&host(), post(&body, &headers));
    assert_eq!(status, 200);
    let (city, rain) = (
        <City as lunarlight_typed::Typed>::SCHEMA,
        <Forecast as lunarlight_typed::Typed>::SCHEMA,
    );
    for tool in [
        format!(
            r#"{{"name":"forecast","description":"Says the weather.","inputSchema":{city},"outputSchema":{rain},"annotations":{{"readOnlyHint":true,"openWorldHint":false}}}}"#
        ),
        r#"{"name":"guarded","description":"Is called.","inputSchema":{"type":"object","additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":false,"openWorldHint":false}}"#.to_owned(),
    ] {
        assert!(listed.contains(&tool), "{listed}");
    }
}

#[test]
fn a_server_says_how_it_is_used_and_how_long_its_list_is_kept() {
    let told = bare()
        .instructions("Ask by city.")
        .fresh_for(Duration::from_secs(9))
        .tool(About::reads("shows", "Fails.").titled("Shows"), shows);
    let app = App::new(()).mcp::<Anyone>("/mcp", told.unwrap());
    let host = started(app.unwrap());
    let asked = |method: &str| {
        let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{{{META}}}}}"#);
        let headers = [
            ("mcp-protocol-version", "2026-07-28"),
            ("mcp-method", method),
        ];
        said(&host, post(&body, &headers)).1
    };
    let discovered = asked("server/discover");
    for member in [r#""instructions":"Ask by city.""#, r#""ttlMs":9000"#] {
        assert!(discovered.contains(member), "{discovered}");
    }
    let listed = asked("tools/list");
    assert!(
        listed.contains(r#"{"name":"shows","title":"Shows","description":"Fails.""#),
        "{listed}"
    );
}

#[test]
fn a_call_is_answered_with_what_its_tool_gives() {
    let (status, body) = said(&host(), call("forecast", r#"{"city":"Utrecht"}"#, META));
    assert_eq!(status, 200);
    let given =
        r#""content":[{"type":"text","text":"{\"rain\":true}"}],"structuredContent":{"rain":true}"#;
    assert!(body.contains(given), "{body}");
}

#[test]
fn arguments_off_their_schema_are_told_by_place_and_never_reach_the_tool() {
    let host = host();
    let (_, short) = said(&host, call("forecast", r#"{"city":""}"#, META));
    assert!(short.contains("minLength"), "{short}");
    assert!(short.contains(r#""isError":true"#), "{short}");
    let mail = r#"{"city":"Utrecht","mail":"hunter2"}"#;
    assert_eq!(
        said(&host, call("forecast", mail, META)),
        result(
            r#"The arguments do not meet the tool's input schema at \"/mail\" (format)."#,
            true
        )
    );
}

#[test]
fn a_failure_says_why_only_where_the_application_does_and_its_log_says_the_rest() {
    let (sent, lines) = mpsc::channel();
    let app = App::new(())
        .log(move |line: &Line| {
            sent.send(line.clone()).ok();
        })
        .mcp::<Anyone>("/mcp", tools().unwrap());
    let host = started(app.unwrap());
    let shown = said(&host, call("shows", "{}", META));
    assert_eq!(shown, result("There is no such city.", true));
    assert!(lines.try_iter().all(|line| line.text() != "a tool failed"));

    let hidden = said(&host, call("hides", "{}", META));
    assert_eq!(hidden, result("The tool failed.", true));
    let failed = lines
        .try_iter()
        .find(|line| line.text() == "a tool failed")
        .unwrap();
    let said = |name: &str| failed.field(name).unwrap().json();
    assert_eq!(said("gen_ai.tool.name"), r#""hides""#);
    assert_eq!(said("exception.message"), r#""the store is down""#);
}

#[test]
fn what_the_protocol_does_not_take_of_a_tool_is_a_fault_the_log_names() {
    let (sent, lines) = mpsc::channel();
    // A structure that is no object is none a tool gives.
    let off = || async { ToolResult::new(Vec::new()).structured("1") };
    let mcp = bare().tool(About::reads("off", ""), off).unwrap();
    let app = App::new(())
        .log(move |line: &Line| {
            sent.send(line.text().to_owned()).ok();
        })
        .mcp::<Anyone>("/mcp", mcp);
    let (status, body) = said(&started(app.unwrap()), call("off", "{}", META));
    assert_eq!(status, 200);
    assert!(body.contains(r#""code":-32603"#), "{body}");
    let logged = "what a tool gave could not be answered with";
    assert!(lines.try_iter().any(|line| line == logged));
}

#[test]
fn a_post_sent_elsewhere_or_from_another_page_reaches_no_guard() {
    let mcp = tools().unwrap();
    let host = started(App::new(()).mcp::<Caller>("/mcp", mcp).unwrap());
    let sent = |name: &'static str, value: &str| {
        let mut request = call("shows", "{}", META);
        request.headers_mut().insert(name, value.parse().unwrap());
        said(&host, request).0
    };
    assert_eq!(sent("host", "attacker.example:8080"), 421);
    assert_eq!(sent("host", "localhost:8081"), 421);
    assert_eq!(sent("origin", "http://attacker.example:8080"), 403);
    assert_eq!(sent("origin", "null"), 403);
    // Each of these is past it, and the guard is asked.
    assert_eq!(sent("origin", "http://localhost:8080"), 401);
    assert_eq!(sent("origin", "https://inspector.example"), 401);
    assert_eq!(sent("authorization", "any"), 200);

    // Of two origins, which one sent it cannot be told.
    let mut twice = call("shows", "{}", META);
    for origin in ["https://inspector.example", "https://inspector.example"] {
        twice
            .headers_mut()
            .append("origin", origin.parse().unwrap());
    }
    assert_eq!(said(&host, twice).0, 403);
}

#[test]
fn a_tool_s_own_extractor_answers_for_it() {
    let host = host();
    assert_eq!(said(&host, call("guarded", "{}", META)).0, 401);
    let mut let_in = call("guarded", "{}", META);
    let_in
        .headers_mut()
        .insert("authorization", "any".parse().unwrap());
    assert_eq!(said(&host, let_in), result("called", false));
}

#[test]
fn a_post_the_protocol_does_not_take_is_refused_as_it_says() {
    let host = host();
    let mut deaf = call("shows", "{}", META);
    deaf.headers_mut()
        .insert("accept", "application/json".parse().unwrap());
    assert_eq!(said(&host, deaf).0, 406);
    let mut binary = call("shows", "{}", META);
    *binary.body_mut() = vec![0xff];
    assert_eq!(said(&host, binary).0, 400);
    let mut get = post("", &[]);
    *get.method_mut() = http::Method::GET;
    assert_eq!(said(&host, get).0, 405);
    let (status, body) = said(&host, call("none", "{}", META));
    assert_eq!(status, 400);
    assert!(body.contains(r#""code":-32602"#), "{body}");
    let told = post(
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled"}"#,
        &[("mcp-protocol-version", "2026-07-28")],
    );
    assert_eq!(said(&host, told), (202, String::new()));
}

#[test]
fn a_client_of_an_older_revision_is_served_without_a_session() {
    let host = host();
    let hello = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"c","version":"1"}}}"#;
    let greeted = answered(host.answer(post(hello, &[]))).unwrap();
    assert_eq!(greeted.status(), 200);
    assert_eq!(greeted.headers().get("mcp-session-id"), None);
    let greeting = String::from_utf8(greeted.body().clone()).unwrap();
    assert!(
        greeting.contains(r#""protocolVersion":"2025-06-18""#),
        "{greeting}"
    );
    let ready = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let version = ("mcp-protocol-version", "2025-06-18");
    assert_eq!(said(&host, post(ready, &[version])), (202, String::new()));
    let shows = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"shows"}}"#;
    let answer = |id: u8| {
        format!(
            r#"{{"jsonrpc":"2.0","result":{{"content":[{{"type":"text","text":"There is no such city."}}],"isError":true}},"id":{id}}}"#
        )
    };
    assert_eq!(said(&host, post(shows, &[version])), (200, answer(1)));

    // With no header, the revision that takes a batch: one answer for all.
    let batch = format!("[{shows},{}]", shows.replace(r#""id":1"#, r#""id":2"#));
    assert_eq!(
        said(&host, post(&batch, &[])),
        (200, format!("[{},{}]", answer(1), answer(2)))
    );
    assert_eq!(said(&host, post(&batch, &[version])).0, 200);

    // A call its own batch cancels is not made, and is answered with nothing.
    let cancels =
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#;
    let one = format!(
        "[{shows},{},{cancels}]",
        shows.replace(r#""id":1"#, r#""id":2"#)
    );
    assert_eq!(
        said(&host, post(&one, &[])),
        (200, format!("[{}]", answer(2)))
    );
    let none = format!("[{shows},{cancels}]");
    assert_eq!(said(&host, post(&none, &[])), (202, String::new()));
}

/// The batch of a call of each of `tools`, in turn, as `2025-03-26` takes one.
fn batch(tools: &[&str]) -> Request<Vec<u8>> {
    let call = |(id, name): (usize, &&str)| {
        format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{name}","_meta":{{"progressToken":"t"}}}}}}"#
        )
    };
    let calls: Vec<String> = tools.iter().enumerate().map(call).collect();
    post(&format!("[{}]", calls.join(",")), &[])
}

/// A server whose tool `counted` says to the receiver that it was called, by
/// what it does before it answers a future, and whose tool `guarded` takes a
/// caller.
fn counting() -> (Mcp<()>, mpsc::Receiver<()>) {
    let (sent, calls) = mpsc::channel();
    let sent = Mutex::new(sent);
    let counted = move || {
        sent.lock().unwrap().send(()).ok();
        async { "counted" }
    };
    let mcp = bare().tool(About::reads("counted", ""), counted).unwrap();
    let mcp = mcp.tool(About::reads("guarded", ""), guarded).unwrap();
    (mcp, calls)
}

#[test]
fn no_tool_of_a_post_is_called_where_an_extractor_of_one_refuses_it() {
    let (mcp, calls) = counting();
    let host = started(App::new(()).mcp::<Anyone>("/mcp", mcp).unwrap());
    assert_eq!(said(&host, batch(&["counted", "guarded"])).0, 401);
    assert_eq!(calls.try_iter().count(), 0);
    assert_eq!(said(&host, batch(&["counted", "counted"])).0, 200);
    assert_eq!(calls.try_iter().count(), 2);
}

#[test]
fn a_batch_is_of_eight_calls_unless_the_limits_say() {
    let (mcp, calls) = counting();
    let host = started(App::new(()).mcp::<Anyone>("/mcp", mcp).unwrap());
    assert_eq!(said(&host, batch(&["counted"; 8])).0, 200);
    assert_eq!(calls.try_iter().count(), 8);
    let (_, refused) = said(&host, batch(&["counted"; 9]));
    assert!(refused.contains("-32600"), "{refused}");
    assert_eq!(calls.try_iter().count(), 0);
}

#[test]
fn each_call_of_a_post_is_counted_by_the_rate_limit_and_none_past_it_is_made() {
    let bounded = || {
        let limiter = Limiter::new(FakeKv::default(), StoppedClock::default(), Vec::new());
        let each = Limit::new("each", Rate::every(Duration::from_secs(1)).burst(4));
        let limits = RateLimits::new(limiter);
        App::new(()).rate_limits(limits.limit(each, Fails::Closed, |_| Some(String::new())))
    };
    let (mcp, calls) = counting();
    let host = started(bounded().mcp::<Anyone>("/mcp", mcp).unwrap());
    assert_eq!(said(&host, batch(&["counted"; 3])).0, 200);
    assert_eq!(calls.try_iter().count(), 3);
    // One is left, which the post itself takes.
    assert_eq!(said(&host, batch(&["counted"; 2])).0, 429);
    assert_eq!(calls.try_iter().count(), 0);

    // A stream is not opened for a batch past the limit either.
    let (mcp, calls) = counting();
    let host = started(bounded().mcp_streamed::<Anyone>("/mcp", mcp).unwrap());
    assert!(streamed(&host, batch(&["counted"; 3])).contains("counted"));
    assert_eq!(calls.try_iter().count(), 3);
    assert_eq!(said(&host, batch(&["counted"; 2])).0, 429);
    assert_eq!(calls.try_iter().count(), 0);
}

/// The events `host` answers `request` with, as they are written.
fn streamed(host: &TestHost<(), lunarlight_moth::Held>, request: Request<Vec<u8>>) -> String {
    let mut response = answered(host.answer(request)).unwrap();
    assert_eq!(response.status(), 200);
    let Some(Connection::Events(events)) = Connection::taken(&mut response) else {
        panic!("no stream");
    };
    let mut writing = events.writing(StoppedTimer::default());
    let mut wrote = String::new();
    while let Some(piece) = answered(writing.piece()).unwrap() {
        wrote.push_str(std::str::from_utf8(&piece).unwrap());
    }
    wrote
}

#[test]
fn a_client_that_asks_is_told_how_far_its_call_has_come_and_then_its_answer() {
    let mcp = tools()
        .unwrap()
        .tool(About::reads("counts", "Counts."), counts);
    let app = App::new(()).mcp_streamed::<Anyone>("/mcp", mcp.unwrap());
    let host = started(app.unwrap());
    let come = |rest: &str| {
        format!(
            "data: {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\",\"params\":{{\"progressToken\":\"t\",{rest}}}}}\n\n"
        )
    };
    let answer = result("counted", false).1;
    assert_eq!(
        streamed(&host, call("counts", "{}", TOLD)),
        format!(
            "{}{}data: {answer}\n\n",
            come(r#""progress":1,"total":2,"message":"half""#),
            come(r#""progress":2,"total":2"#)
        )
    );
    // One of a revision that holds a session is told alike.
    let held = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"counts","_meta":{"progressToken":"t"}}}"#;
    let wrote = streamed(&host, post(held, &[]));
    assert_eq!(wrote.matches("notifications/progress").count(), 2);
    assert!(wrote.contains("counted"), "{wrote}");
    // One that asks for none is answered with JSON, and the tool runs alike.
    assert_eq!(said(&host, call("counts", "{}", META)), (200, answer));
    // A tool that tells nothing answers on the stream alone.
    let shown = result("There is no such city.", true).1;
    let one = streamed(&host, call("shows", "{}", TOLD));
    assert_eq!(one, format!("data: {shown}\n\n"));
    // One an extractor refuses opens no stream.
    assert_eq!(said(&host, call("guarded", "{}", TOLD)).0, 401);
}

#[test]
fn a_client_that_asks_where_there_is_no_stream_is_answered_with_json() {
    let shown = result("There is no such city.", true);
    assert_eq!(said(&host(), call("shows", "{}", TOLD)), shown);
}

#[test]
fn an_answer_no_event_takes_is_a_failure() {
    let long = || async { "a".repeat(lunarlight_moth::MOST_EVENT) };
    let mcp = bare().tool(About::reads("long", ""), long).unwrap();
    let app = App::new(()).mcp_streamed::<Anyone>("/mcp", mcp).unwrap();
    let host = started(app);
    let failed = r#""error":{"code":-32603,"message":"Internal error"}"#;
    let wrote = streamed(&host, call("long", "{}", TOLD));
    assert_eq!(
        wrote,
        format!("data: {{\"jsonrpc\":\"2.0\",{failed},\"id\":1}}\n\n")
    );
    // Each request of a batch is said to have failed, whatever one gave.
    let long = |id: u8| {
        format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"long","_meta":{{"progressToken":"t"}}}}}}"#
        )
    };
    let failure = |id: u8| format!(r#"{{"jsonrpc":"2.0",{failed},"id":{id}}}"#);
    let batch = post(&format!("[{},{}]", long(1), long(2)), &[]);
    assert_eq!(
        streamed(&host, batch),
        format!("data: [{},{}]\n\n", failure(1), failure(2))
    );
}

#[test]
fn a_tool_that_tells_its_progress_is_mounted_where_there_is_a_stream() {
    let mcp = bare().tool(About::reads("counts", ""), counts).unwrap();
    let app = App::new(()).mcp::<Anyone>("/mcp", mcp).unwrap();
    let Err(refused) = answered(TestHost::start(app)).unwrap() else {
        panic!("it started");
    };
    assert!(matches!(refused, StartError::Unwired { .. }));
    assert!(
        refused.to_string().ends_with(
            "POST /mcp takes a tool's progress to tell, which `AppMcp::mcp_streamed` gives"
        ),
        "{refused}"
    );
}

#[test]
fn a_progress_kept_past_its_call_tells_nothing() {
    let (sent, kept) = mpsc::channel();
    let sent = Mutex::new(sent);
    let keeps = move |progress: Progress| {
        assert_eq!(format!("{progress:?}"), "Progress { told: true }");
        sent.lock().unwrap().send(progress).ok();
        async {}
    };
    let mcp = bare().tool(About::reads("keeps", ""), keeps).unwrap();
    let app = App::new(()).mcp_streamed::<Anyone>("/mcp", mcp).unwrap();
    // The stream ends with the call, though what it told through is kept.
    let wrote = streamed(&started(app), call("keeps", "{}", TOLD));
    assert!(wrote.starts_with("data: ") && wrote.contains(r#""content":[]"#));
    kept.recv().unwrap().come(1.0, None, None);
}

/// A guard that takes the body piece by piece, which leaves none of it.
struct Reads;

impl<C> Extract<C> for Reads {
    type Refused = lunarlight_moth::Refusal;

    fn wiring() -> Wiring {
        <lunarlight_moth::BodyStream as Extract<C>>::wiring()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, Self::Refused> {
        lunarlight_moth::BodyStream::extract(incoming, context).map(|_| Self)
    }
}

#[test]
fn a_guard_that_reads_the_body_itself_never_starts() {
    let app = App::new(()).mcp::<Reads>("/mcp", tools().unwrap()).unwrap();
    let Err(StartError::Unwired { unwired }) = answered(TestHost::start(app)).unwrap() else {
        panic!("a message is read whole");
    };
    let said: Vec<String> = unwired.iter().map(ToString::to_string).collect();
    let whole = "a message of the protocol, which needs it whole";
    assert!(said.iter().all(|said| said.contains(whole)), "{said:?}");
}
