//! The clients in Python, PHP and TypeScript as their own programs take
//! them: every file compiled, and the client run over a transport that
//! answers as the round trip in `tests/clients/` says, so the reader and
//! the writer of the types' JSON are run and not only written. Each needs
//! its language's program and node, which drives it, so each is ignored
//! unless it is asked for, as `just contract-clients` asks.

use std::convert::Infallible;
use std::pin::pin;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use lunarlight_json::New;
use lunarlight_moth_contract::{Client, Contract, Error, Language, Operation, Typed, Types};

use self::contract::client::{self as rust, Answer, Request, Transport};
use self::contract::types;

/// The client in Rust of [`notes`], as it is written, which the test
/// crate compiles. It is written as its generator writes it, and not as
/// rustfmt would.
#[rustfmt::skip]
#[path = "clients/rust/mod.rs"]
mod contract;

/// A note, with a member whose JSON name is no identifier and a map.
struct Note;

impl Typed for Note {
    const NAME: &'static str = "Note";
    const SCHEMA: &'static str = r##"{
        "type": "object",
        "properties": {
            "text": {"type": "string"},
            "created-at": {"type": "string"},
            "owner": {"$ref": "#/$defs/Owner"},
            "tags": {"type": "array", "items": {"type": "string"}},
            "meta": {"type": "object", "additionalProperties": {"type": "integer"}}
        },
        "required": ["text"]
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Owner>();
    }
}

/// A note's owner, which names a note it pinned: two types that name each
/// other.
struct Owner;

impl Typed for Owner {
    const NAME: &'static str = "Owner";
    const SCHEMA: &'static str = r##"{
        "type": "object",
        "properties": {"id": {"type": "string"}, "pinned": {"$ref": "#/$defs/Note"}},
        "required": ["id"]
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Note>();
    }
}

/// What a note is written from.
struct NewNote;

impl Typed for NewNote {
    const NAME: &'static str = "NewNote";
    const SCHEMA: &'static str = r#"{
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    }"#;
}

/// A shape, a tagged union, which is sent and answered.
struct Shape;

impl Typed for Shape {
    const NAME: &'static str = "Shape";
    const SCHEMA: &'static str = r#"{
        "oneOf": [
            {"type": "object", "properties": {"kind": {"const": "circle"}, "radius": {"type": "number"}}, "required": ["kind", "radius"]},
            {"type": "object", "properties": {"kind": {"const": "square"}, "side": {"type": "number"}}, "required": ["kind", "side"]}
        ]
    }"#;
}

/// The contract the round trips call: one operation of each kind.
fn notes() -> Result<Contract, Error> {
    [
        Operation::get("show note", "/notes/{id}")
            .query("version", false)
            .answers::<Note>(200),
        Operation::post("write note", "/notes")
            .body::<NewNote>()
            .query("draft", true)
            .answers::<Note>(201),
        Operation::delete("forget note", "/notes/{id}"),
        Operation::put("draw", "/shapes/{name}:draw").body::<Shape>(),
        Operation::get("show shape", "/shapes/{name}").answers::<Shape>(200),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
}

/// The files of the client in `language`, as the JSON array of their paths
/// and texts that `tests/clients.mjs` writes out.
fn files(language: Language) -> Result<String, Error> {
    let files = Client::new(language).files(&notes()?)?;
    let each = files.iter().map(|file| {
        New::Object(vec![
            ("path", New::String(&file.path)),
            ("text", New::String(&file.text)),
        ])
    });
    Ok(New::Array(each.collect()).compact())
}

#[test]
#[ignore = "it needs node and python3"]
fn the_python_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "python",
        files(Language::Python).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node and php 8.4"]
fn the_php_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "php",
        files(Language::Php).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node 22.18 or later, which strips a TypeScript file's types"]
fn the_typescript_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "typescript",
        files(Language::TypeScript).unwrap()
    )
    .unwrap();
}

/// Each file of the client in Rust that the test crate compiles, by its
/// path.
const RUST: [(&str, &str); 9] = [
    ("client.rs", include_str!("clients/rust/client.rs")),
    ("mod.rs", include_str!("clients/rust/mod.rs")),
    ("types/mod.rs", include_str!("clients/rust/types/mod.rs")),
    (
        "types/new_note.rs",
        include_str!("clients/rust/types/new_note.rs"),
    ),
    ("types/note.rs", include_str!("clients/rust/types/note.rs")),
    (
        "types/owner.rs",
        include_str!("clients/rust/types/owner.rs"),
    ),
    (
        "types/shape.rs",
        include_str!("clients/rust/types/shape.rs"),
    ),
    (
        "types/shape_circle.rs",
        include_str!("clients/rust/types/shape_circle.rs"),
    ),
    (
        "types/shape_square.rs",
        include_str!("clients/rust/types/shape_square.rs"),
    ),
];

#[test]
fn the_rust_client_compiled_here_is_the_one_written() {
    let files = Client::new(Language::Rust)
        .files(&notes().unwrap())
        .unwrap();
    let written: Vec<(&str, &str)> = files
        .iter()
        .map(|file| (file.path.as_str(), file.text.as_str()))
        .collect();
    assert_eq!(written, RUST);
}

/// A transport that keeps what it is sent and answers in turn, at once.
struct Fake {
    sent: Mutex<Vec<Request>>,
    answers: Mutex<Vec<Answer>>,
}

impl Transport for Fake {
    type Error = Infallible;

    fn send(&self, request: Request) -> impl Future<Output = Result<Answer, Infallible>> + Send {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request);
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        std::future::ready(Ok(answers.remove(0)))
    }
}

/// What `future` answers when it is polled once, which a call over
/// [`Fake`] is enough for, and nothing where it waits.
fn now<F: Future>(future: F) -> Option<F::Output> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}

#[test]
fn the_rust_client_sends_its_requests_and_reads_its_answers() {
    let answer = |status: u16, body: &str| Answer {
        status,
        body: body.as_bytes().to_vec(),
    };
    let note = r#"{"text": "hi", "created-at": "2026-12-14", "owner": {"id": "o 1", "pinned": {"text": "p"}}, "tags": ["a"], "meta": {"n": 2}}"#;
    let client = rust::Client(Fake {
        sent: Mutex::new(Vec::new()),
        answers: Mutex::new(vec![
            answer(200, note),
            answer(201, r#"{"text": "new"}"#),
            answer(204, ""),
            answer(204, ""),
            answer(200, r#"{"kind": "square", "side": 3}"#),
            answer(404, r#"{"title": "Not Found"}"#),
            answer(200, r#"{"text": 3}"#),
        ]),
    });
    let sent = |at: usize| client.0.sent.lock().unwrap()[at].clone();

    let read = now(client.show_note("a/b c", Some("2"))).unwrap().unwrap();
    let pinned = types::Note {
        text: "p".to_owned(),
        created_at: None,
        owner: None,
        tags: None,
        meta: None,
    };
    let owner = types::Owner {
        id: "o 1".to_owned(),
        pinned: Some(Box::new(pinned)),
    };
    let expected = types::Note {
        text: "hi".to_owned(),
        created_at: Some("2026-12-14".to_owned()),
        owner: Some(Box::new(owner)),
        tags: Some(vec!["a".to_owned()]),
        meta: Some([("n".to_owned(), 2)].into()),
    };
    assert_eq!(read, expected);
    let request = sent(0);
    assert_eq!(
        (request.method, request.target.as_str(), request.body),
        ("GET", "/notes/a%2Fb%20c?version=2", None)
    );

    let new = types::NewNote {
        text: "new".to_owned(),
    };
    let written = now(client.write_note("yes", &new)).unwrap().unwrap();
    assert_eq!(written.text, "new");
    let request = sent(1);
    assert_eq!(
        (request.method, request.target.as_str()),
        ("POST", "/notes?draft=yes")
    );
    assert_eq!(
        request.body.as_deref(),
        Some(br#"{"text":"new"}"#.as_slice())
    );

    now(client.forget_note("x")).unwrap().unwrap();
    assert_eq!(sent(2).target, "/notes/x");

    let circle = |radius| types::Shape::Circle(types::ShapeCircle { radius });
    now(client.draw("c", &circle(2.5))).unwrap().unwrap();
    let request = sent(3);
    assert_eq!(request.target, "/shapes/c:draw");
    assert_eq!(
        request.body.as_deref(),
        Some(br#"{"kind":"circle","radius":2.5}"#.as_slice())
    );
    for radius in [f64::NAN, f64::INFINITY] {
        let refused = now(client.draw("c", &circle(radius))).unwrap();
        assert!(matches!(refused, Err(rust::Error::Json(_))), "{refused:?}");
    }
    assert_eq!(client.0.sent.lock().unwrap().len(), 4);

    let shape = now(client.show_shape("s")).unwrap().unwrap();
    assert_eq!(
        shape,
        types::Shape::Square(types::ShapeSquare { side: 3.0 })
    );

    let missing = now(client.show_note("x", None)).unwrap();
    assert!(
        matches!(&missing, Err(rust::Error::Status(answer)) if answer.status == 404),
        "{missing:?}"
    );
    let unfit = now(client.show_note("x", None)).unwrap();
    assert!(matches!(unfit, Err(rust::Error::Json(_))), "{unfit:?}");
}
