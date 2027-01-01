//! `lunarlight_moth` answers any request, its path, its query, its headers
//! and its body the fuzzer's, without stopping the process and with no
//! failure of its own.
//!
//! The application has a route for each way a request is read: a path's
//! segments, a query, a form and JSON. What does not fit one is refused as
//! the client's fault, so no answer is a `500`.

#![no_main]

use std::collections::BTreeMap;
use std::task::Poll;

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_moth::{App, Form, Json, Path, Query, TestHost};
use lunarlight_port::poll_once;

#[derive(Debug, Arbitrary)]
struct Case {
    method: String,
    target: String,
    headers: Vec<(String, Vec<u8>)>,
    body: Vec<u8>,
}

async fn found(path: Path, query: Query) -> String {
    format!("{} {}", path.values().count(), query.pairs().count())
}

async fn posted(Form(fields): Form<BTreeMap<String, String>>) -> String {
    fields.len().to_string()
}

async fn put(Json(members): Json<BTreeMap<String, String>>) -> String {
    members.len().to_string()
}

fuzz_target!(|case: Case| {
    let mut request = http::Request::builder()
        .method(case.method.as_bytes())
        .uri(case.target.as_str());
    for (name, value) in case.headers.iter().take(16) {
        request = request.header(name.as_str(), value.as_slice());
    }
    let Ok(request) = request.body(case.body) else {
        return;
    };
    let app = App::new(())
        .get("/notes/{id}", found)
        .and_then(|app| app.get("/notes/{id}/files/{name}", found))
        .and_then(|app| app.post("/notes", posted))
        .and_then(|app| app.put("/notes", put))
        .expect("four routes");
    let Poll::Ready(Ok(host)) = poll_once(TestHost::start(app)) else {
        panic!("an application with no start steps starts at once");
    };
    let Poll::Ready(answer) = poll_once(host.answer(request)) else {
        panic!("handlers that answer at once are answered at once");
    };
    assert_ne!(answer.status(), 500);
});
