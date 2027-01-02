use lunarlight_said::Says;

use super::*;
use crate::{Document, Options, parse};

fn read(text: &str) -> Document<'_> {
    parse(text, &Options::new()).unwrap()
}

/// The one request `document` holds.
fn one_request<'d>(document: &'d Document<'_>) -> Result<Request<'d>, Invalid<'d>> {
    match requests(document) {
        Batched::One(one) => one,
        Batched::Batch(_) => panic!("a batch where one request was"),
    }
}

/// The one answer `document` holds.
fn one_answer<'d>(document: &'d Document<'_>) -> Result<Answer<'d>, Invalid<'d>> {
    match answers(document) {
        Batched::One(one) => one,
        Batched::Batch(_) => panic!("a batch where one answer was"),
    }
}

/// The flaw and the byte the one request of `text` is refused at.
fn refused_request(text: &str) -> (&'static str, usize) {
    let document = read(text);
    let invalid = one_request(&document).unwrap_err();
    (invalid.kind(), invalid.at())
}

/// The flaw and the byte the one answer of `text` is refused at.
fn refused_answer(text: &str) -> (&'static str, usize) {
    let document = read(text);
    let invalid = one_answer(&document).unwrap_err();
    (invalid.kind(), invalid.at())
}

#[test]
fn a_call_of_2_0_writes_what_it_has_in_the_specifications_order() {
    let call = Call::new(Version::Two, "subtract")
        .params(Params::Positional(vec![
            New::number("42").unwrap(),
            New::number("23").unwrap(),
        ]))
        .id(Id::number("1").unwrap());
    assert_eq!(
        call.compact(),
        r#"{"jsonrpc":"2.0","method":"subtract","params":[42,23],"id":1}"#
    );
    assert!(!call.is_notification());
    let named = Call::new(Version::Two, "subtract")
        .params(Params::Named(vec![("minuend", New::number("42").unwrap())]))
        .id(Id::String("a\"b"));
    assert_eq!(
        named.compact(),
        r#"{"jsonrpc":"2.0","method":"subtract","params":{"minuend":42},"id":"a\"b"}"#
    );
    let notification = Call::new(Version::Two, "update");
    assert_eq!(
        notification.compact(),
        r#"{"jsonrpc":"2.0","method":"update"}"#
    );
    assert!(notification.is_notification());
    let null = Call::new(Version::Two, "update").id(Id::Null);
    assert_eq!(
        null.compact(),
        r#"{"jsonrpc":"2.0","method":"update","id":null}"#
    );
    assert!(!null.is_notification(), "in 2.0 a null id is answered");
}

#[test]
fn a_call_of_1_0_always_has_its_params_and_its_id() {
    let call = Call::new(Version::One, "version");
    assert_eq!(
        call.compact(),
        r#"{"method":"version","params":[],"id":null}"#
    );
    assert!(call.is_notification());
    let call = Call::new(Version::One, "echo")
        .params(Params::Positional(vec![New::from("Hello")]))
        .id(Id::number("1").unwrap());
    assert_eq!(
        call.compact(),
        r#"{"method":"echo","params":["Hello"],"id":1}"#
    );
    assert!(!call.is_notification());
    assert!(Call::new(Version::One, "x").id(Id::Null).is_notification());
}

#[test]
fn a_reply_writes_a_result_or_an_error_and_the_id() {
    let result = Reply::result(
        Version::Two,
        Id::number("1").unwrap(),
        New::number("19").unwrap(),
    );
    assert_eq!(result.compact(), r#"{"jsonrpc":"2.0","result":19,"id":1}"#);
    let error = Reply::error(Version::Two, Id::String("1"), Failure::METHOD_NOT_FOUND);
    assert_eq!(
        error.compact(),
        r#"{"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found"},"id":"1"}"#
    );
    let data = Failure::new(-32_000, "Busy").data(New::Array(vec![New::Bool(true)]));
    assert_eq!(
        Reply::error(Version::Two, Id::Null, data).compact(),
        r#"{"jsonrpc":"2.0","error":{"code":-32000,"message":"Busy","data":[true]},"id":null}"#
    );
    let old = Reply::result(Version::One, Id::number("1").unwrap(), New::from("Hello"));
    assert_eq!(old.compact(), r#"{"result":"Hello","error":null,"id":1}"#);
    let old = Reply::error(
        Version::One,
        Id::number("1").unwrap(),
        Failure::INTERNAL_ERROR,
    );
    assert_eq!(
        old.compact(),
        r#"{"result":null,"error":{"code":-32603,"message":"Internal error"},"id":1}"#
    );
}

#[test]
fn the_standard_failures_have_the_specifications_codes_and_messages() {
    for (failure, code, message) in [
        (Failure::PARSE_ERROR, -32_700, "Parse error"),
        (Failure::INVALID_REQUEST, -32_600, "Invalid Request"),
        (Failure::METHOD_NOT_FOUND, -32_601, "Method not found"),
        (Failure::INVALID_PARAMS, -32_602, "Invalid params"),
        (Failure::INTERNAL_ERROR, -32_603, "Internal error"),
    ] {
        assert_eq!((failure.code(), failure.message()), (code, message));
    }
    assert_eq!(
        [
            PARSE_ERROR,
            INVALID_REQUEST,
            METHOD_NOT_FOUND,
            INVALID_PARAMS,
            INTERNAL_ERROR
        ],
        [-32_700, -32_600, -32_601, -32_602, -32_603]
    );
}

#[test]
fn a_batch_is_the_written_calls_in_an_array_and_none_is_no_batch() {
    let calls = [
        Call::new(Version::Two, "a")
            .id(Id::number("1").unwrap())
            .compact(),
        Call::new(Version::Two, "b").compact(),
    ];
    assert_eq!(
        batch(calls).as_deref(),
        Some(r#"[{"jsonrpc":"2.0","method":"a","id":1},{"jsonrpc":"2.0","method":"b"}]"#)
    );
    assert_eq!(batch(Vec::new()), None);
}

#[test]
fn a_request_of_2_0_is_read_with_its_params_and_its_id() {
    let text = r#"{"jsonrpc": "2.0", "method": "subtract", "params": [42, 23], "id": 1}"#;
    let document = read(text);
    let request = one_request(&document).unwrap();
    assert_eq!(request.version(), Version::Two);
    assert_eq!(request.method(), "subtract");
    assert_eq!(
        request.params().map(|params| params.raw()),
        Some("[42, 23]")
    );
    assert_eq!(request.id(), Some(Id::number("1").unwrap()));
    assert!(!request.is_notification());
    let text = r#"{"jsonrpc":"2.0","method":"update","params":{"a":1},"x":true}"#;
    let document = read(text);
    let request = one_request(&document).unwrap();
    assert_eq!(
        request.params().map(|params| params.raw()),
        Some(r#"{"a":1}"#)
    );
    assert_eq!(request.id(), None);
    assert!(request.is_notification());
    let document = read(r#"{"jsonrpc":"2.0","method":"m","id":"aA"}"#);
    let request = one_request(&document).unwrap();
    assert_eq!(request.id(), Some(Id::String("aA")));
    assert_eq!(request.params(), None);
}

#[test]
fn a_request_of_1_0_has_an_array_of_params_and_an_id() {
    let document = read(r#"{"method": "echo", "params": ["Hello"], "id": 1}"#);
    let request = one_request(&document).unwrap();
    assert_eq!(request.version(), Version::One);
    assert!(!request.is_notification());
    let document = read(r#"{"method": "postMessage", "params": ["Hi"], "id": null}"#);
    assert!(one_request(&document).unwrap().is_notification());
    assert_eq!(
        refused_request(r#"{"method":"echo","id":1}"#),
        ("params", 0)
    );
    assert_eq!(
        refused_request(r#"{"method":"echo","params":{"a":1},"id":1}"#),
        ("params", 26)
    );
    assert_eq!(
        refused_request(r#"{"method":"echo","params":[]}"#),
        ("id", 0)
    );
}

#[test]
fn a_request_that_is_no_call_says_why_and_where() {
    for (text, refused) in [
        ("1", ("not_an_object", 0)),
        (r#"{"method":"a","method":"b"}"#, ("repeated", 14)),
        (r#"{"jsonrpc":"1.0","method":"a"}"#, ("version", 11)),
        (r#"{"jsonrpc":2,"method":"a"}"#, ("version", 11)),
        (r#"{"jsonrpc":"2.0","method":1}"#, ("method", 26)),
        (r#"{"jsonrpc":"2.0"}"#, ("method", 0)),
        (
            r#"{"jsonrpc":"2.0","method":"a","params":"b"}"#,
            ("params", 39),
        ),
        (
            r#"{"jsonrpc":"2.0","method":"a","params":null}"#,
            ("params", 39),
        ),
        (r#"{"jsonrpc":"2.0","method":"a","id":[1]}"#, ("id", 35)),
        (r#"{"jsonrpc":"2.0","method":"a","id":true}"#, ("id", 35)),
    ] {
        assert_eq!(refused_request(text), refused, "{text}");
    }
}

#[test]
fn an_invalid_request_is_answered_to_its_id_where_one_was_read() {
    let document = read(r#"{"jsonrpc":"2.0","method":1,"id":7}"#);
    let invalid = one_request(&document).unwrap_err();
    assert_eq!(invalid.reason(), Flaw::Method);
    assert_eq!(invalid.id(), Some(Id::number("7").unwrap()));
    assert_eq!(invalid.version(), Version::Two);
    assert_eq!(
        invalid.reply().compact(),
        r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":7}"#
    );
    let document = read(r#"{"jsonrpc":"1.1","method":"a","id":"x"}"#);
    let invalid = one_request(&document).unwrap_err();
    assert_eq!(
        (invalid.kind(), invalid.id()),
        ("version", Some(Id::String("x")))
    );
    let document = read(r#"{"jsonrpc":"2.0","method":"a","id":{}}"#);
    let invalid = one_request(&document).unwrap_err();
    assert_eq!(invalid.id(), None);
    assert_eq!(
        invalid.reply().compact(),
        r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":null}"#
    );
    let document = read(r#"{"method":"echo","params":"x","id":2}"#);
    let invalid = one_request(&document).unwrap_err();
    assert_eq!(invalid.version(), Version::One);
    assert_eq!(
        invalid.reply().compact(),
        r#"{"result":null,"error":{"code":-32600,"message":"Invalid Request"},"id":2}"#
    );
    let document = read(r#"{"a":1,"a":2,"id":3}"#);
    assert_eq!(one_request(&document).unwrap_err().id(), None);
}

#[test]
fn a_batch_is_read_one_envelope_at_a_time_and_an_empty_one_is_invalid() {
    let text = r#"[{"jsonrpc":"2.0","method":"a","id":"1"}, 1, {"jsonrpc":"2.0","method":"b"}]"#;
    let document = read(text);
    let Batched::Batch(items) = requests(&document) else {
        panic!("a batch is read as one")
    };
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].map(|request| request.method()), Ok("a"));
    assert_eq!(items[1].map(|_| ()).unwrap_err().kind(), "not_an_object");
    assert_eq!(items[1].unwrap_err().at(), 42);
    assert!(items[2].unwrap().is_notification());
    let document = read(" []");
    let Batched::One(Err(empty)) = requests(&document) else {
        panic!("an empty batch is one invalid envelope")
    };
    assert_eq!(
        (empty.reason(), empty.at(), empty.id()),
        (Flaw::Empty, 1, None)
    );
    assert_eq!(empty.version(), Version::Two);
    let Batched::One(Err(empty)) = answers(&document) else {
        panic!("an empty batch is one invalid envelope")
    };
    assert_eq!(empty.kind(), "empty");
}

#[test]
fn an_answer_of_2_0_is_a_result_or_a_fault() {
    let document = read(r#"{"jsonrpc": "2.0", "result": 19, "id": 1}"#);
    let answer = one_answer(&document).unwrap();
    assert_eq!(answer.version(), Version::Two);
    assert_eq!(answer.id(), Some(Id::number("1").unwrap()));
    assert_eq!(answer.outcome().map(|result| result.raw()), Ok("19"));
    let text = r#"{"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found","data":{"x":1}},"id":"1"}"#;
    let document = read(text);
    let answer = one_answer(&document).unwrap();
    let fault = answer.outcome().unwrap_err();
    assert_eq!(fault.code(), Some(-32_601));
    assert_eq!(fault.message(), Some("Method not found"));
    assert_eq!(fault.data().map(|data| data.raw()), Some(r#"{"x":1}"#));
    assert_eq!(fault.node().span(), 25..84);
    let document = read(r#"{"jsonrpc":"2.0","result":null,"id":null}"#);
    let answer = one_answer(&document).unwrap();
    assert_eq!(answer.outcome().map(|result| result.raw()), Ok("null"));
    assert_eq!(answer.id(), Some(Id::Null));
}

#[test]
fn an_answer_of_2_0_that_is_no_answer_says_why_and_where() {
    for (text, refused) in [
        (r#"{"jsonrpc":"2.0","result":1}"#, ("id", 0)),
        (
            r#"{"jsonrpc":"2.0","result":1,"error":null,"id":1}"#,
            ("outcome", 0),
        ),
        (r#"{"jsonrpc":"2.0","id":1}"#, ("outcome", 0)),
        (r#"{"jsonrpc":"2.0","error":"no","id":1}"#, ("error", 25)),
        (
            r#"{"jsonrpc":"2.0","error":{"message":"no"},"id":1}"#,
            ("error", 25),
        ),
        (
            r#"{"jsonrpc":"2.0","error":{"code":1},"id":1}"#,
            ("error", 25),
        ),
        (
            r#"{"jsonrpc":"2.0","error":{"code":1.5,"message":"no"},"id":1}"#,
            ("error", 25),
        ),
        (
            r#"{"jsonrpc":"2.0","error":{"code":1e3,"message":"no"},"id":1}"#,
            ("error", 25),
        ),
        (
            r#"{"jsonrpc":"2.0","error":{"code":9007199254740992,"message":"no"},"id":1}"#,
            ("error", 25),
        ),
        (
            r#"{"jsonrpc":"2.0","error":{"code":1,"message":2},"id":1}"#,
            ("error", 25),
        ),
        (
            r#"{"jsonrpc":"2.0","error":{"code":1,"code":2,"message":"no"},"id":1}"#,
            ("error", 25),
        ),
        (
            r#"{"jsonrpc":"2.0","result":1,"id":1,"id":2}"#,
            ("repeated", 35),
        ),
    ] {
        assert_eq!(refused_answer(text), refused, "{text}");
    }
    let edge = r#"{"jsonrpc":"2.0","error":{"code":-9007199254740991,"message":"x"},"id":1}"#;
    let document = read(edge);
    let answer = one_answer(&document).unwrap();
    assert_eq!(
        answer.outcome().unwrap_err().code(),
        Some(-9_007_199_254_740_991)
    );
}

#[test]
fn an_answer_of_1_0_holds_the_result_or_the_error_that_is_not_null() {
    let document = read(r#"{"result": "Hello", "error": null, "id": 1}"#);
    let answer = one_answer(&document).unwrap();
    assert_eq!(answer.version(), Version::One);
    assert_eq!(
        answer.outcome().map(|result| result.as_str()),
        Ok(Some("Hello"))
    );
    let document = read(r#"{"result": null, "error": "it broke", "id": 1}"#);
    let answer = one_answer(&document).unwrap();
    let fault = answer.outcome().unwrap_err();
    assert_eq!((fault.code(), fault.message()), (None, None));
    assert_eq!(fault.node().raw(), r#""it broke""#);
    let text = r#"{"version":"1.1","error":{"name":"JSONRPCError","code":1,"message":"no"}}"#;
    let document = read(text);
    let answer = one_answer(&document).unwrap();
    assert_eq!(
        answer.id(),
        None,
        "a server asked without an id answers none"
    );
    let fault = answer.outcome().unwrap_err();
    assert_eq!((fault.code(), fault.message()), (Some(1), Some("no")));
    let document = read(r#"{"version":"1.1","result":true}"#);
    let answer = one_answer(&document).unwrap();
    assert_eq!(answer.outcome().map(|result| result.raw()), Ok("true"));
    let document = read(r#"{"result":null,"error":null,"id":1}"#);
    let answer = one_answer(&document).unwrap();
    assert_eq!(answer.outcome().map(|result| result.raw()), Ok("null"));
    let document = read(r#"{"error":{"code":"x","message":"no"},"id":1}"#);
    let fault = one_answer(&document).unwrap();
    let fault = fault.outcome().unwrap_err();
    assert_eq!((fault.code(), fault.message()), (None, Some("no")));
    assert_eq!(
        refused_answer(r#"{"result":1,"error":2,"id":1}"#),
        ("outcome", 0)
    );
    assert_eq!(refused_answer(r#"{"id":1}"#), ("outcome", 0));
    assert_eq!(refused_answer(r#"{"error":null,"id":1}"#), ("outcome", 0));
}

#[test]
fn an_invalid_envelope_says_what_and_where_and_never_what_it_holds() {
    let document = read(r#"{"jsonrpc":"2.0","method":"hunter2","params":"secret"}"#);
    let invalid = one_request(&document).unwrap_err();
    let said = invalid.to_string();
    assert_eq!(
        said,
        "the envelope is no JSON-RPC one: its parameters are not an array or an object, at byte 45"
    );
    assert_eq!(
        invalid.said().json(),
        r#"{"id":"json.placed.envelope","arguments":{"flaw":{"id":"json.envelope.params","arguments":{}},"at":45}}"#
    );
    for (flaw, name, said) in [
        (Flaw::NotAnObject, "not_an_object", "it is not an object"),
        (Flaw::Repeated, "repeated", "it has a key twice"),
        (Flaw::Version, "version", "its version is not 2.0"),
        (Flaw::Method, "method", "it names no method"),
        (
            Flaw::Params,
            "params",
            "its parameters are not an array or an object",
        ),
        (Flaw::Id, "id", "its id is not a string, a number or null"),
        (
            Flaw::Outcome,
            "outcome",
            "it is not a result or an error alone",
        ),
        (
            Flaw::Error,
            "error",
            "its error is not an object with a code and a message",
        ),
        (Flaw::Empty, "empty", "it is a batch of nothing"),
    ] {
        assert_eq!((flaw.name(), flaw.to_string().as_str()), (name, said));
        assert_eq!(flaw.said().id(), format!("json.envelope.{name}"));
    }
    assert_eq!((Version::One.name(), Version::Two.name()), ("1.0", "2.0"));
}

#[test]
fn what_a_request_carries_shows_by_its_kind_alone() {
    let document = read(r#"{"jsonrpc":"2.0","method":"login","params":["hunter2"],"id":1}"#);
    let request = one_request(&document).unwrap();
    let shown = format!("{request:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    let call =
        Call::new(Version::Two, "login").params(Params::Positional(vec![New::from("hunter2")]));
    let shown = format!("{call:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[test]
fn what_an_envelope_read_says_shows_by_its_kind_and_length_alone() {
    let document = read(r#"{"jsonrpc":"2.0","method":"hunter2","id":"swordfish"}"#);
    let request = one_request(&document).unwrap();
    let shown = format!("{request:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(!shown.contains("swordfish"), "{shown}");
    assert!(shown.contains("method_bytes: 7"), "{shown}");
    assert!(shown.contains("String { bytes: 9 }"), "{shown}");
    let document = read(r#"{"jsonrpc":"2.0","error":{"code":-32000,"message":"hunter2"},"id":7}"#);
    let answer = one_answer(&document).unwrap();
    let shown = format!("{answer:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("code: Some(-32000)"), "{shown}");
    assert!(shown.contains("message_bytes: Some(7)"), "{shown}");
    assert!(shown.contains("Number { bytes: 1, .. }"), "{shown}");
    assert_eq!(format!("{:?}", Id::Null), "Null");
}
