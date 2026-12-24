use std::collections::BTreeMap;

use http::StatusCode;
use lunarlight_http::PathTemplate;
use serde::{Deserialize, Serialize};

use super::*;
use crate::answer::Outcome;
use crate::log::{Logger, Logs};
use crate::pipeline::Limits;

/// A note, as the tests' handlers read and write one.
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
struct Note {
    text: String,
    count: u32,
}

/// A request said to be of each of `types`, with `body`, read within
/// `limits`.
fn incoming(types: &[&str], body: &[u8], limits: Limits) -> Incoming {
    let mut request = http::Request::post("/notes");
    for said in types {
        request = request.header(CONTENT_TYPE, *said);
    }
    let (parts, ()) = request.body(()).unwrap().into_parts();
    let template = Arc::new(PathTemplate::new("/notes").unwrap());
    let logger = Logger::new(Arc::new(Logs::new()), None);
    Incoming::new(parts, body.to_vec(), template, Vec::new(), logger, limits)
}

/// What a `Json<Note>` takes from a request said to be `said`, of `body`.
fn read(said: &str, body: &[u8]) -> Result<Json<Note>, Refusal> {
    Json::extract(&incoming(&[said], body, Limits::new()), &Arc::new(()))
}

/// The kind of `lunarlight-json`'s fault a refusal holds, where it holds one.
fn fault(refused: &Result<Json<Note>, Refusal>) -> Option<&'static str> {
    match refused {
        Err(Refusal::Json { fault }) => Some(fault.kind()),
        _ => None,
    }
}

#[test]
fn a_body_said_to_be_json_is_read_as_the_type() {
    let note = Note {
        text: "hi".to_owned(),
        count: 2,
    };
    let body = br#"{"text": "hi", "count": 2}"#;
    assert_eq!(read("application/json", body), Ok(Json(note)));
    let suffixed = read("application/merge-patch+json; charset=utf-8", body);
    assert_eq!(suffixed.map(|Json(note)| note.count), Ok(2));
    // A byte order mark before the document is passed over.
    let marked = read(
        "application/json",
        "\u{feff}{\"text\":\"a\",\"count\":1}".as_bytes(),
    );
    assert_eq!(marked.map(|Json(note)| note.text), Ok("a".to_owned()));
}

#[test]
fn a_body_not_said_to_be_json_in_one_content_type_is_not_read() {
    let body = br#"{"text":"hi","count":2}"#;
    let refused = Err(Refusal::Media {
        expected: "application/json",
    });
    assert_eq!(read("text/plain", body), refused);
    assert_eq!(read("application/json-seq", body), refused);
    assert_eq!(read("not a type", body), refused);
    let unsaid = incoming(&[], body, Limits::new());
    assert_eq!(Json::<Note>::extract(&unsaid, &Arc::new(())), refused);
    let twice = incoming(
        &["application/json", "application/json"],
        body,
        Limits::new(),
    );
    assert_eq!(Json::<Note>::extract(&twice, &Arc::new(())), refused);
}

#[test]
fn a_body_that_is_not_json_the_application_reads_is_refused_by_its_kind() {
    assert_eq!(read("application/json", &[0xFF]), Err(Refusal::Text));
    assert_eq!(fault(&read("application/json", b"{")), Some("end"));
    let twice = br#"{"text":"hi","count":1,"count":2}"#;
    assert_eq!(fault(&read("application/json", twice)), Some("repeated"));
    let deep = Limits::new().json(lunarlight_json::Limits::new().depth(1));
    let nested = incoming(
        &["application/json"],
        br#"{"text":{"a":1},"count":1}"#,
        deep,
    );
    let refused = Json::<Note>::extract(&nested, &Arc::new(()));
    assert_eq!(fault(&refused), Some("too_deep"));
    let short = Limits::new().json(lunarlight_json::Limits::new().bytes(8));
    let long = incoming(&["application/json"], br#"{"text":"hi","count":1}"#, short);
    let refused = Json::<Note>::extract(&long, &Arc::new(())).unwrap_err();
    assert_eq!(refused.kind(), "json");
    assert_eq!(refused.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[test]
fn json_that_is_not_the_type_is_refused_by_where_it_differs() {
    let wrong = read(
        "application/json",
        b"{\"text\":\"s3cret\",\n\"count\":\"many\"}",
    );
    let Err(Refusal::Unfit { line, column }) = wrong else {
        panic!("a count that is no number is not a note");
    };
    assert_eq!(line, 2);
    assert!(column > 0);
    // A struct is read from an object alone, never from an array.
    let array = read("application/json", br#"["hi", 2]"#);
    assert!(matches!(array, Err(Refusal::Unfit { line: 1, .. })));
    let missing = read("application/json", br#"{"text":"hi"}"#);
    assert_eq!(
        missing.unwrap_err().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[test]
fn a_byte_order_mark_is_among_the_bytes_read_and_no_part_of_the_type() {
    let marked = "\u{feff}{\"text\":\"a\",\"count\":1}";
    let within = |most: usize| {
        let limits = Limits::new().json(lunarlight_json::Limits::new().bytes(most));
        let asked = incoming(&["application/json"], marked.as_bytes(), limits);
        Json::<Note>::extract(&asked, &Arc::new(()))
    };
    assert_eq!(within(marked.len()).map(|Json(note)| note.count), Ok(1));
    let one_fewer = marked.len().saturating_sub(1);
    assert_eq!(fault(&within(one_fewer)), Some("too_large"));
    // Where the type's reader stops is counted from after the mark.
    let wrong = "{\"text\":1,\"count\":1}";
    let unmarked = read("application/json", wrong.as_bytes());
    assert!(matches!(unmarked, Err(Refusal::Unfit { line: 1, .. })));
    let marked = format!("\u{feff}{wrong}");
    assert_eq!(read("application/json", marked.as_bytes()), unmarked);
}

#[test]
fn what_the_type_s_reader_refuses_of_json_within_the_limits_is_unfit() {
    #[derive(Debug, Deserialize)]
    struct Kept {
        #[serde(rename = "kept")]
        _kept: serde_json::Value,
    }
    // An object, and `arrays` arrays in it, each in the one before it.
    let nested = |arrays: usize| {
        let body = format!("{{\"kept\":{}{}}}", "[".repeat(arrays), "]".repeat(arrays));
        let asked = incoming(&["application/json"], body.as_bytes(), Limits::new());
        Json::<Kept>::extract(&asked, &Arc::new(())).map(|_| ())
    };
    assert_eq!(nested(126), Ok(()));
    // The 128th array or object is within the limits, and serde's reader
    // refuses it.
    assert!(matches!(nested(127), Err(Refusal::Unfit { line: 1, .. })));
    assert!(matches!(nested(128), Err(Refusal::Json { fault }) if fault.kind() == "too_deep"));
}

/// The response `answer` is written as, where it is one: none where it
/// is a refusal, or, with the `problem` feature, a problem.
fn response(answer: impl Answer) -> Option<crate::answer::Response> {
    if let Outcome::Response(response) = answer.answer().0 {
        Some(response)
    } else {
        None
    }
}

#[test]
fn a_json_answer_is_written_as_json_with_its_status() {
    let note = Note {
        text: "hi".to_owned(),
        count: 2,
    };
    let written = response(Json(note)).unwrap();
    assert_eq!(written.status(), StatusCode::OK);
    assert_eq!(
        written.headers().get(CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(written.body(), br#"{"text":"hi","count":2}"#);
    let created = response((StatusCode::CREATED, Json(vec![1, 2]))).unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    assert_eq!(created.body(), b"[1,2]");
}

#[test]
fn a_value_that_cannot_be_written_as_json_is_the_application_s_fault() {
    let keyed: BTreeMap<Vec<u8>, u8> = BTreeMap::from([(vec![1], 1)]);
    let Outcome::Refused(refused) = Json(keyed).answer().0 else {
        panic!("a map whose keys are not text is no JSON object");
    };
    assert_eq!(refused, Refusal::Unwritten);
}

#[test]
fn a_document_shows_its_type_alone() {
    let shown = format!("{:?}", Json("s3cret".to_owned()));
    assert_eq!(shown, "Json(alloc::string::String)");
}
