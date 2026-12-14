//! Any text read as JSON-RPC requests and answers by `lunarlight_json::rpc`:
//! each envelope is read or refused at a byte within the text, the reply to
//! a refused one reads back as an `Invalid Request` answer to the same id,
//! and a request written again as a call, and a reply to it, read back as
//! what they were written from.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_json::rpc::{
    self, Answer, Batched, Call, INVALID_REQUEST, Id, Invalid, Params, Reply, Request,
};
use lunarlight_json::{Document, Limits, New, Options, parse};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    // Small limits, so the fuzzer reaches them.
    let options = Options::new().limits(Limits::default().bytes(4096).depth(16));
    let Ok(document) = parse(text, &options) else {
        return;
    };
    for read in each(rpc::requests(&document)) {
        match read {
            Ok(request) => written_again(request),
            Err(invalid) => refused(text, invalid),
        }
    }
    for read in each(rpc::answers(&document)) {
        match read {
            Ok(answer) => held(answer),
            Err(invalid) => refused(text, invalid),
        }
    }
});

/// The envelopes `read` holds, one or a batch.
fn each<T>(read: Batched<T>) -> Vec<T> {
    match read {
        Batched::One(one) => vec![one],
        Batched::Batch(items) => items,
    }
}

/// The one answer `text` holds.
fn one_answer<'d>(document: &'d Document<'_>) -> Answer<'d> {
    match rpc::answers(document) {
        Batched::One(Ok(answer)) => answer,
        _ => panic!("a reply reads as one answer"),
    }
}

/// An envelope refused at a byte of the text, answered as `Invalid Request`
/// to the id it had.
fn refused(text: &str, invalid: Invalid<'_>) {
    assert!(invalid.at() < text.len(), "{invalid:?} is within the text");
    let written = invalid.reply().compact();
    let document = parse(&written, &Options::new()).expect("a reply is JSON");
    let answer = one_answer(&document);
    assert_eq!(answer.version(), invalid.version());
    assert_eq!(answer.id(), Some(invalid.id().unwrap_or(Id::Null)));
    let fault = answer
        .outcome()
        .expect_err("an invalid envelope is answered with an error");
    assert_eq!(fault.code(), Some(INVALID_REQUEST));
}

/// A request written again as a call, and a reply to it, read back as what
/// they were written from.
fn written_again(request: Request<'_>) {
    let mut call = Call::new(request.version(), request.method());
    if let Some(params) = request.params() {
        let raw = New::Raw(params.raw());
        call = call.params(Params::Positional(vec![raw]));
    }
    if let Some(id) = request.id() {
        call = call.id(id);
    }
    assert_eq!(call.is_notification(), request.is_notification());
    let written = call.compact();
    let document = parse(&written, &Options::new()).expect("a call is JSON");
    let Batched::One(Ok(again)) = rpc::requests(&document) else {
        panic!("a call reads as one request: {written}")
    };
    assert_eq!(
        (again.version(), again.method(), again.id()),
        (request.version(), request.method(), request.id())
    );
    assert_eq!(again.is_notification(), request.is_notification());
    let Some(id) = request.id() else {
        return;
    };
    let result = New::Raw(request.params().map_or("null", |params| params.raw()));
    let written = Reply::result(request.version(), id, result).compact();
    let document = parse(&written, &Options::new()).expect("a reply is JSON");
    let answer = one_answer(&document);
    assert_eq!(
        (answer.version(), answer.id()),
        (request.version(), Some(id))
    );
    assert!(answer.outcome().is_ok(), "a result is read as one");
}

/// An answer's result or fault is a value of its own document.
fn held(answer: Answer<'_>) {
    match answer.outcome() {
        Ok(result) => assert!(result.span().start < result.span().end),
        Err(fault) => {
            let span = fault.node().span();
            if let Some(data) = fault.data() {
                assert!(span.start < data.span().start && data.span().end < span.end);
            }
        }
    }
}
