//! A session on a transport with no headers, which serves clients of both
//! kinds.

use super::*;

const WHO: &str = r#""_meta":{"io.modelcontextprotocol/serverInfo":{"name":"acme","title":"Acme","version":"1.0.0"}}"#;

/// The request `id` of `method` with the members `params`, which states
/// `revision` and what its client can do.
fn stating(revision: &str, id: &str, method: &str, params: &str) -> String {
    let more = if params.is_empty() { "" } else { "," };
    let meta = format!(
        r#""_meta":{{"progressToken":{id},"io.modelcontextprotocol/protocolVersion":"{revision}","io.modelcontextprotocol/clientCapabilities":{{}}}}"#
    );
    call(id, method, &format!("{{{params}{more}{meta}}}"))
}

fn alone(id: &str, method: &str, params: &str) -> String {
    stating("2026-07-28", id, method, params)
}

fn missing(id: &str) -> Vec<Step> {
    error(id, -32601, "Method not found")
}

/// The answer to the request `id` in `2026-07-28` that a tool said `said`.
fn told(id: &str, said: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","result":{{"resultType":"complete","content":[{{"type":"text","text":"{said}"}}],{WHO}}},"id":{id}}}"#
    )
}

#[test]
fn a_request_that_states_its_revision_is_answered_with_no_session() {
    let mut session = Session::on_lines();
    let steps = session.receive(&server(), &alone("1", "tools/call", r#""name":"echo""#));
    let asked = asked(&steps);
    assert!(asked.wants_progress());
    assert_eq!((session.phase(), session.pending()), (Phase::New, 1));
    let progress = session.progress(asked.ticket(), 1.0, None, None);
    assert!(written(progress).contains(r#""progressToken":1,"progress":1"#));
    let reply = session.answer(&server(), asked.ticket(), &text("a"));
    assert_eq!(written(reply), told("1", "a"));
    // The handshake and the ping are of the revisions before it.
    assert_eq!(
        session.receive(&server(), &alone("2", "ping", "")),
        missing("2")
    );
    let discovered = session.receive(&server(), &alone("3", "server/discover", ""));
    let [Step::Reply(discovered)] = discovered.as_slice() else {
        unreachable!("{discovered:?}")
    };
    assert!(discovered.contains(r#""supportedVersions":["2026-07-28","2025-11-25""#));
    assert_eq!(session.phase(), Phase::New);
}

#[test]
fn a_request_that_states_no_revision_is_of_the_session_once_there_is_one() {
    let mut session = Session::on_lines();
    let plain = |id: &str, method: &str| call(id, method, "{}");
    let ping = plain("1", "ping");
    assert_eq!(session.receive(&server(), &ping), result("1", "{}"));
    for method in ["tools/list", "server/discover", "nope"] {
        let refused = session.receive(&server(), &plain("2", method));
        assert_eq!(refused, params("2"), "{method}");
    }
    session.receive(&server(), &init("2025-06-18"));
    assert_eq!(session.phase(), Phase::Greeted);
    let listed = r#"{"prompts":[{"name":"review""#;
    let steps = session.receive(&server(), &plain("3", "prompts/list"));
    assert!(matches!(&steps[..], [Step::Reply(reply)] if reply.contains(listed)));
    assert_eq!(
        session.receive(&server(), &plain("4", "nope")),
        missing("4")
    );
    // No session has this one, so it is asked by itself or not at all.
    let discover = plain("5", "server/discover");
    assert_eq!(session.receive(&server(), &discover), params("5"));
}

#[test]
fn both_kinds_are_served_at_once_each_answered_as_its_own_revision_has_it() {
    let mut session = Session::on_lines();
    let named = r#""name":"echo""#;
    let first = session.receive(&server(), &alone("1", "tools/call", named));
    // The handshake is of the session, whatever its `_meta` states.
    let hello = init("2025-11-25").replace(
        r#""capabilities""#,
        r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"},"capabilities""#,
    );
    let greeting = session.receive(&server(), &hello);
    assert!(matches!(&greeting[..], [Step::Reply(reply)] if reply.contains("2025-11-25")));
    let second = session.receive(&server(), &call("2", "tools/call", r#"{"name":"echo"}"#));
    // An id is one of the two at a time.
    let again = session.receive(&server(), &alone("2", "tools/call", named));
    assert_eq!(again, invalid("2"));
    let (first, second) = (asked(&first).ticket(), asked(&second).ticket());
    let given = session.answer(&server(), second, &text("b"));
    let of_the_session =
        r#"{"jsonrpc":"2.0","result":{"content":[{"type":"text","text":"b"}]},"id":2}"#;
    assert_eq!(written(given), of_the_session);
    let given = session.answer(&server(), first, &text("a"));
    assert_eq!(written(given), told("1", "a"));
    assert_eq!(session.revision(), Revision::November2025);
}

#[test]
fn a_request_by_itself_is_cancelled_by_its_id() {
    let mut session = Session::on_lines();
    let steps = session.receive(&server(), &alone("1", "tools/call", r#""name":"echo""#));
    let ticket = asked(&steps).ticket();
    let cancel = r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#;
    assert_eq!(
        session.receive(&server(), cancel),
        [Step::Cancelled(ticket)]
    );
    assert_eq!(session.pending(), 0);
}

#[test]
fn as_many_are_held_as_the_limits_take_and_one_more_is_an_internal_error() {
    let mut session = Session::on_lines();
    let named = r#""name":"echo""#;
    session.receive(&server(), &alone("1", "tools/call", named));
    session.receive(&server(), &alone("2", "tools/call", named));
    let busy = "Too many requests in flight";
    let more = session.receive(&server(), &alone("3", "tools/call", named));
    assert_eq!(more, error("3", -32603, busy));
    session.receive(&server(), &init("2025-11-25"));
    let more = session.receive(&server(), &call("4", "tools/call", r#"{"name":"echo"}"#));
    assert_eq!(more, error("4", -32000, busy));
}

#[test]
fn a_revision_that_is_not_answered_by_itself_is_told_those_that_are_spoken() {
    let mut session = Session::on_lines();
    for other in ["2025-11-25", "2024-11-05"] {
        let refused = session.receive(&server(), &stating(other, "1", "tools/list", ""));
        let data = format!(
            r#"{{"supported":["2026-07-28","2025-11-25","2025-06-18","2025-03-26"],"requested":"{other}"}}"#
        );
        let expected = format!(
            r#"{{"jsonrpc":"2.0","error":{{"code":-32022,"message":"Unsupported protocol version","data":{data}}},"id":1}}"#
        );
        assert_eq!(refused, [Step::Reply(expected)]);
    }
}

#[test]
fn a_request_that_states_its_revision_is_none_of_a_batch() {
    let mut session = Session::on_lines();
    session.receive(&server(), &init("2025-03-26"));
    let ping = call("2", "ping", "{}");
    let batch = format!("[{},{ping}]", alone("1", "tools/list", ""));
    let refused = r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":1}"#;
    let answered = r#"{"jsonrpc":"2.0","result":{},"id":2}"#;
    assert_eq!(
        session.receive(&server(), &batch),
        [Step::Reply(format!("[{refused},{answered}]"))]
    );
}

#[test]
fn a_session_behind_headers_answers_no_request_by_itself() {
    let mut new = Session::new();
    let list = alone("1", "tools/list", "");
    assert_eq!(new.receive(&server(), &list), invalid("1"));
    let discover = alone("2", "server/discover", "");
    let mut begun = ready("2025-11-25");
    assert_eq!(begun.receive(&server(), &discover), missing("2"));
    let steps = begun.receive(&server(), &list);
    assert!(matches!(&steps[..], [Step::Reply(reply)] if !reply.contains("resultType")));
}
