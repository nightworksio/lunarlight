//! The clients in Python, PHP and TypeScript as their own programs take
//! them: every file compiled, and the client run over a transport that
//! answers as the round trip in `tests/clients/` says, so the reader and
//! the writer of the types' JSON are run and not only written. Each needs
//! its language's program and node, which drives it, so each is ignored
//! unless it is asked for, as `just contract-clients` asks.

use std::convert::Infallible;
use std::sync::{Mutex, PoisonError};

use lunarlight_json::New;
use lunarlight_moth_contract::{
    Carrier, Client, Contract, Described, Error, Held, Language, Operation, Typed, Types,
};
use lunarlight_testkit::answered;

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
    const NAME: &str = "Note";
    const SCHEMA: &str = r##"{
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
    const NAME: &str = "Owner";
    const SCHEMA: &str = r##"{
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
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    }"#;
}

/// A shape, a tagged union, which is sent and answered.
struct Shape;

impl Typed for Shape {
    const NAME: &str = "Shape";
    const SCHEMA: &str = r#"{
        "oneOf": [
            {"type": "object", "properties": {"kind": {"const": "circle"}, "radius": {"type": "number"}}, "required": ["kind", "radius"]},
            {"type": "object", "properties": {"kind": {"const": "square"}, "side": {"type": "number"}}, "required": ["kind", "side"]}
        ]
    }"#;
}

/// The contract the round trips call: one operation of each kind, each
/// but a public one sent with a credential in a header of its own, two
/// that name the problems they refuse with, one that streams events,
/// two that answer a file, in memory and streamed, one that answers a
/// list, one that reads a list and answers one or nothing, and one that
/// answers a file of one content type.
fn notes() -> Result<Contract, Error> {
    [
        Operation::get("show note", "/notes/{id}")
            .query("version", false)
            .answers::<Note>(200),
        Operation::post("write note", "/notes")
            .body::<NewNote>()
            .query("draft", true)
            .answers::<Note>(201)
            .refuses("NOTE_TAKEN", 409),
        Operation::delete("forget note", "/notes/{id}").public(),
        Operation::put("draw", "/shapes/{name}:draw").body::<Shape>(),
        Operation::get("show shape", "/shapes/{name}").answers::<Shape>(200),
        Operation::post("archive note", "/notes/{id}/archive")
            .answers::<Note>(200)
            .answers::<Owner>(202)
            .answers_nothing(204)
            .refuses("NOTE_SHIPPED", 409)
            .refuses("NOTE_GONE", 410),
        Operation::get("find notes", "/notes")
            .query_repeated("tag", true)
            .query_repeated("not", false)
            .answers::<Note>(200),
        Operation::get("follow note", "/notes/{id}/events")
            .streams::<Note>(200)
            .refuses("NOTE_GONE", 410),
        Operation::get("export note", "/notes/{id}/export").answers_file(200, Held::Memory),
        Operation::get("download note", "/notes/{id}/download").answers_file(200, Held::Stream),
        Operation::get("list notes", "/notebook").answers_list::<Note>(200),
        Operation::put("replace notes", "/notebook")
            .body_list::<NewNote>()
            .answers_list::<Note>(200)
            .answers_nothing(202),
        Operation::get("show picture", "/notes/{id}/picture").answers_file_of(
            200,
            Held::Memory,
            "image/png",
        ),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)?
    .guarded_by(Carrier::header("X-Token"))
}

/// A canvas: a closed set of strings, a tagged union and a union whose
/// options each have a key of their own, which an open client takes more of.
struct Canvas;

impl Typed for Canvas {
    const NAME: &str = "Canvas";
    const SCHEMA: &str = r##"{
        "type": "object",
        "properties": {
            "tone": {"enum": ["calm", "loud"]},
            "shapes": {"type": "array", "items": {"$ref": "#/$defs/Shape"}},
            "reach": {"anyOf": [
                {"enum": ["all", "none"]},
                {"type": "object", "properties": {"only": {"type": "array", "items": {"type": "string"}}}, "required": ["only"]}
            ]}
        },
        "required": ["tone", "shapes"]
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Shape>();
    }
}

/// The contract the round trips of an open client call.
fn canvases() -> Result<Contract, Error> {
    // An answer of one of two objects no member tells apart, whose schema is
    // made as the test runs.
    let mark = Described::new(
        "Mark_of_Canvas",
        r##"{
            "anyOf": [{"$ref": "#/$defs/Dash"}, {"$ref": "#/$defs/Stroke"}],
            "$defs": {"Dash": {"type": "object", "properties": {"gap": {"type": "integer"}}, "required": ["gap"]}, "Stroke": {"type": "object", "properties": {"width": {"type": "integer"}, "ink": {"type": "string"}}, "required": ["width", "ink"]}}
        }"##,
    );
    // A setting of a few objects written in place, each of one member of its
    // own, as serde writes an enum tagged by the names of its variants, under
    // a name no language writes a type by, which each client names
    // `BodySetting`; and the mark's is one each writes as it is.
    let setting = Described::new(
        "body-setting",
        r##"{"oneOf": [
            {"type": "object", "properties": {"font-size": {"type": "integer"}}, "required": ["font-size"], "additionalProperties": false},
            {"type": "object", "properties": {"font-family": {"type": "string"}}, "required": ["font-family"], "additionalProperties": false},
            {"type": "object", "properties": {"line-height": {"$ref": "#/$defs/Dash"}}, "required": ["line-height"], "additionalProperties": false}
        ]}"##,
    )
    .using(&mark);
    [
        Operation::get("show canvas", "/canvas").answers::<Canvas>(200),
        Operation::put("hang canvas", "/canvas").body::<Canvas>(),
        Operation::get("show mark", "/mark").answers_with(200, &mark),
        Operation::get("show setting", "/setting").answers_with(200, &setting),
        Operation::put("set", "/setting").body_with(&setting),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
}

/// The files `client` writes of `contract`, as the JSON array of their paths
/// and texts that `tests/clients.mjs` writes out.
fn files(client: &Client, contract: Result<Contract, Error>) -> Result<String, Error> {
    let files = client.files(&contract?)?;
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
#[expect(
    clippy::disallowed_types,
    reason = "node runs each client in its language's own program"
)]
fn the_python_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "python",
        "round_trip",
        files(&Client::new(Language::Python), notes()).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node and python3"]
#[expect(
    clippy::disallowed_types,
    reason = "node runs each client in its language's own program"
)]
fn the_python_client_with_open_types_takes_what_its_contract_does_not_name() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "python",
        "open",
        files(&Client::new(Language::Python).open(), canvases()).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node and php 8.4"]
#[expect(
    clippy::disallowed_types,
    reason = "node runs each client in its language's own program"
)]
fn the_php_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "php",
        "round_trip",
        files(&Client::new(Language::Php), notes()).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node and php 8.4"]
#[expect(
    clippy::disallowed_types,
    reason = "node runs each client in its language's own program"
)]
fn the_php_client_with_open_types_takes_what_its_contract_does_not_name() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "php",
        "open",
        files(&Client::new(Language::Php).open(), canvases()).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node 22.18 or later, which strips a TypeScript file's types"]
#[expect(
    clippy::disallowed_types,
    reason = "node runs each client in its language's own program"
)]
fn the_typescript_client_compiles_and_reads_and_writes_its_types() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "typescript",
        "round_trip",
        files(&Client::new(Language::TypeScript), notes()).unwrap()
    )
    .unwrap();
}

#[test]
#[ignore = "it needs node 22.18 or later, which strips a TypeScript file's types"]
#[expect(
    clippy::disallowed_types,
    reason = "node runs each client in its language's own program"
)]
fn the_typescript_client_with_open_types_takes_what_its_contract_does_not_name() {
    lunarlight_testkit::conforms_in_node!(
        "tests/clients.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "typescript",
        "open",
        files(&Client::new(Language::TypeScript).open(), canvases()).unwrap()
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

/// The credential the client of the round trips holds.
const CREDENTIAL: &str = "s3cret";

/// A client over a transport that answers `answers` in turn, which holds
/// [`CREDENTIAL`].
fn client(answers: Vec<Answer>) -> rust::Client<Fake> {
    rust::Client {
        transport: Fake {
            sent: Mutex::new(Vec::new()),
            answers: Mutex::new(answers),
        },
        credential: Some(rust::Credential::new(CREDENTIAL)),
    }
}

impl Fake {
    /// Keeps `request`, and takes the next answer.
    fn taken(&self, request: Request) -> Answer {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request);
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.remove(0)
    }
}

impl Transport for Fake {
    type Error = Infallible;

    fn send(&self, request: Request) -> impl Future<Output = Result<Answer, Infallible>> + Send {
        std::future::ready(Ok(self.taken(request)))
    }
}

impl rust::Streams for Fake {
    type Stream = Vec<u8>;

    fn open(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<rust::Opening<Vec<u8>>, Infallible>> + Send {
        let answer = self.taken(request);
        let opened = if (200..300).contains(&answer.status) {
            Ok(rust::Opened {
                status: answer.status,
                headers: answer.headers,
                body: answer.body,
            })
        } else {
            Err(answer)
        };
        std::future::ready(Ok(opened))
    }
}

#[test]
fn the_rust_client_sends_its_requests_and_reads_its_answers() {
    let answer = |status: u16, body: &str| Answer {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    };
    let note = r#"{"text": "hi", "created-at": "2026-12-14", "owner": {"id": "o 1", "pinned": {"text": "p"}}, "tags": ["a"], "meta": {"n": 2}}"#;
    let client = client(vec![
        answer(200, note),
        answer(201, r#"{"text": "new"}"#),
        answer(204, ""),
        answer(204, ""),
        answer(200, r#"{"kind": "square", "side": 3}"#),
        answer(404, r#"{"title": "Not Found"}"#),
        answer(200, r#"{"text": 3}"#),
    ]);
    let sent = |at: usize| client.transport.sent.lock().unwrap()[at].clone();

    let read = answered(client.show_note("a/b c", Some("2")))
        .unwrap()
        .unwrap();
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
    let written = answered(client.write_note("yes", &new)).unwrap().unwrap();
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

    answered(client.forget_note("x")).unwrap().unwrap();
    assert_eq!(sent(2).target, "/notes/x");

    let circle = |radius| types::Shape::Circle(types::ShapeCircle { radius });
    answered(client.draw("c", &circle(2.5))).unwrap().unwrap();
    let request = sent(3);
    assert_eq!(request.target, "/shapes/c:draw");
    assert_eq!(
        request.body.as_deref(),
        Some(br#"{"kind":"circle","radius":2.5}"#.as_slice())
    );
    for radius in [f64::NAN, f64::INFINITY] {
        let refused = answered(client.draw("c", &circle(radius))).unwrap();
        assert!(matches!(refused, Err(rust::Error::Json(_))), "{refused:?}");
    }
    assert_eq!(client.transport.sent.lock().unwrap().len(), 4);

    let shape = answered(client.show_shape("s")).unwrap().unwrap();
    assert_eq!(
        shape,
        types::Shape::Square(types::ShapeSquare { side: 3.0 })
    );

    let missing = answered(client.show_note("x", None)).unwrap();
    assert!(
        matches!(&missing, Err(rust::Error::Status(answer)) if answer.status == 404),
        "{missing:?}"
    );
    let unfit = answered(client.show_note("x", None)).unwrap();
    assert!(matches!(unfit, Err(rust::Error::Json(_))), "{unfit:?}");
}

/// An answer of `422` and `body`.
fn refused(body: &[u8]) -> rust::Answer {
    rust::Answer {
        status: 422,
        headers: Vec::new(),
        body: body.to_vec(),
    }
}

#[test]
fn the_rust_client_reads_the_places_a_422_names() {
    let places = br#"{"status":422,"errors":[{"pointer":"/text","reason":"minLength","more":1}],"errors_cut":true}"#;
    assert_eq!(
        refused(places).invalid(),
        Some(rust::Invalid {
            errors: vec![rust::InvalidPlace {
                pointer: "/text".to_owned(),
                reason: "minLength".to_owned(),
            }],
            cut: true,
        })
    );
    assert_eq!(
        refused(br#"{"errors":[],"errors_cut":false}"#).invalid(),
        Some(rust::Invalid {
            errors: Vec::new(),
            cut: false,
        })
    );
    let none = [
        br#"{"title":"Not Found"}"#.as_slice(),
        b"".as_slice(),
        b"[]".as_slice(),
        b"null".as_slice(),
        br#"{"errors":[],"errors_cut":0}"#.as_slice(),
        br#"{"errors":[{"pointer":1,"reason":"type"}],"errors_cut":false}"#.as_slice(),
        br#"{"errors":[{"pointer":"/a"}],"errors_cut":false}"#.as_slice(),
        br#"{"errors":[null],"errors_cut":false}"#.as_slice(),
        br#"{"errors":{},"errors_cut":false}"#.as_slice(),
        br#"{"errors_cut":false}"#.as_slice(),
        b"\xff".as_slice(),
    ];
    for body in none {
        assert_eq!(refused(body).invalid(), None, "{body:?}");
    }
}

#[test]
fn the_rust_client_reads_an_answer_by_the_status_it_was_answered_on() {
    let answer = |status: u16, body: &str| Answer {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    };
    let client = client(vec![
        answer(200, r#"{"text": "kept"}"#),
        answer(202, r#"{"id": "o 2"}"#),
        answer(204, ""),
        answer(206, r#"{"text": "kept"}"#),
        answer(202, r#"{"text": "kept"}"#),
    ]);
    let archived = |id| answered(client.archive_note(id)).unwrap();
    let kept = types::Note {
        text: "kept".to_owned(),
        created_at: None,
        owner: None,
        tags: None,
        meta: None,
    };
    assert_eq!(archived("a").unwrap(), rust::ArchiveNoteAnswer::Ok(kept));
    let request = client.transport.sent.lock().unwrap()[0].clone();
    assert_eq!(
        (request.method, request.target.as_str()),
        ("POST", "/notes/a/archive")
    );
    let owner = types::Owner {
        id: "o 2".to_owned(),
        pinned: None,
    };
    assert_eq!(
        archived("a").unwrap(),
        rust::ArchiveNoteAnswer::Accepted(owner)
    );
    assert_eq!(archived("a").unwrap(), rust::ArchiveNoteAnswer::NoContent);
    let unnamed = archived("a");
    assert!(
        matches!(&unnamed, Err(rust::Error::Status(answer)) if answer.status == 206),
        "{unnamed:?}"
    );
    let unfit = archived("a");
    assert!(matches!(unfit, Err(rust::Error::Json(_))), "{unfit:?}");
}

#[test]
fn the_rust_client_writes_each_text_of_a_repeated_query_as_a_pair() {
    let found = Answer {
        status: 200,
        headers: Vec::new(),
        body: br#"{"text": "found"}"#.to_vec(),
    };
    let client = client(vec![found.clone(), found]);
    let read = answered(client.find_notes(&["a b", "c"], &[]))
        .unwrap()
        .unwrap();
    assert_eq!(read.text, "found");
    answered(client.find_notes(&[], &["d"])).unwrap().unwrap();
    let sent = client.transport.sent.lock().unwrap();
    let targets: Vec<&str> = sent.iter().map(|request| request.target.as_str()).collect();
    assert_eq!(targets, ["/notes?tag=a%20b&tag=c", "/notes?not=d"]);
}

#[test]
fn the_rust_client_sends_its_credential_on_each_operation_but_a_public_one() {
    let nothing = || Answer {
        status: 204,
        headers: Vec::new(),
        body: Vec::new(),
    };
    let client = client(vec![nothing(), nothing()]);
    answered(client.draw("c", &types::Shape::Square(types::ShapeSquare { side: 1.0 })))
        .unwrap()
        .unwrap();
    answered(client.forget_note("x")).unwrap().unwrap();
    let sent = client.transport.sent.lock().unwrap();
    let credential = sent[0].credential.as_ref().map(rust::Credential::header);
    assert_eq!(credential, Some(("x-token", CREDENTIAL.to_owned())));
    assert_eq!(sent[1].credential, None);
    let printed = format!("{:?}", sent[0]);
    assert!(!printed.contains(CREDENTIAL), "{printed}");
    assert!(printed.contains("Credential([REDACTED])"), "{printed}");

    let unheld = rust::Client {
        transport: Fake {
            sent: Mutex::new(Vec::new()),
            answers: Mutex::new(vec![nothing()]),
        },
        credential: None,
    };
    answered(unheld.draw("c", &types::Shape::Square(types::ShapeSquare { side: 1.0 })))
        .unwrap()
        .unwrap();
    assert_eq!(unheld.transport.sent.lock().unwrap()[0].credential, None);
}

#[test]
fn the_rust_client_tells_a_refusal_its_operation_names_from_any_other_error() {
    let answer = |status: u16, body: &str| Answer {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    };
    let client = client(vec![
        answer(409, r#"{"title": "Taken", "code": "NOTE_TAKEN"}"#),
        answer(409, r#"{"title": "Shipped", "code": "NOTE_SHIPPED"}"#),
        answer(410, r#"{"code": "NOTE_GONE"}"#),
        answer(409, r#"{"code": "NOTE_GONE"}"#),
        answer(206, r#"{"code": "NOTE_SHIPPED"}"#),
        answer(500, "not a problem"),
    ]);
    let new = types::NewNote {
        text: "new".to_owned(),
    };
    let taken = answered(client.write_note("no", &new)).unwrap();
    assert!(
        matches!(&taken, Err(rust::Error::Refused(rust::Refusal::NoteTaken, answer)) if answer.status == 409),
        "{taken:?}"
    );
    let said = taken.err().map(|error| error.to_string());
    assert_eq!(
        said.as_deref(),
        Some("the service refused the request: NOTE_TAKEN")
    );
    let unnamed = answered(client.write_note("no", &new)).unwrap();
    assert!(
        matches!(&unnamed, Err(rust::Error::Status(answer)) if answer.status == 409),
        "{unnamed:?}"
    );
    let gone = answered(client.archive_note("a")).unwrap();
    assert!(
        matches!(gone, Err(rust::Error::Refused(rust::Refusal::NoteGone, _))),
        "{gone:?}"
    );
    let otherwise = answered(client.archive_note("a")).unwrap();
    assert!(
        matches!(
            otherwise,
            Err(rust::Error::Refused(rust::Refusal::NoteGone, _))
        ),
        "{otherwise:?}"
    );
    let success = answered(client.archive_note("a")).unwrap();
    assert!(
        matches!(&success, Err(rust::Error::Status(answer)) if answer.status == 206),
        "{success:?}"
    );
    let broken = answered(client.archive_note("a")).unwrap();
    assert!(
        matches!(&broken, Err(rust::Error::Status(answer)) if answer.status == 500),
        "{broken:?}"
    );
    let codes: Vec<&str> = [
        rust::Refusal::NoteTaken,
        rust::Refusal::NoteShipped,
        rust::Refusal::NoteGone,
    ]
    .into_iter()
    .map(rust::Refusal::code)
    .collect();
    assert_eq!(codes, ["NOTE_TAKEN", "NOTE_SHIPPED", "NOTE_GONE"]);
}

#[test]
fn the_rust_client_hands_a_stream_of_events_over_unread() {
    let stream = b"data: {\"text\": \"a\"}\n\n".to_vec();
    let client = client(vec![
        Answer {
            status: 200,
            headers: Vec::new(),
            body: stream.clone(),
        },
        Answer {
            status: 410,
            headers: Vec::new(),
            body: br#"{"code": "NOTE_GONE"}"#.to_vec(),
        },
        Answer {
            status: 404,
            headers: Vec::new(),
            body: Vec::new(),
        },
    ]);
    let events = answered(client.follow_note("n 1")).unwrap().unwrap();
    assert_eq!(events.opened.status, 200);
    assert_eq!(events.opened.body, stream);
    let sent = client
        .transport
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(0);
    assert_eq!(
        (sent.method, sent.target.as_str()),
        ("GET", "/notes/n%201/events")
    );
    assert!(sent.credential.is_some());
    let gone = answered(client.follow_note("n")).unwrap();
    assert!(
        matches!(gone, Err(rust::Error::Refused(rust::Refusal::NoteGone, _))),
        "{gone:?}"
    );
    let missing = answered(client.follow_note("n")).unwrap();
    assert!(
        matches!(&missing, Err(rust::Error::Status(answer)) if answer.status == 404),
        "{missing:?}"
    );
}

#[test]
fn the_rust_client_answers_a_file_in_memory_or_hands_it_over_unread() {
    let file = |disposition: &str| Answer {
        status: 200,
        headers: vec![
            ("Content-Type".to_owned(), "text/plain".to_owned()),
            ("content-disposition".to_owned(), disposition.to_owned()),
        ],
        body: b"a note".to_vec(),
    };
    let client = client(vec![
        file(r#"attachment; filename="plain.txt"; filename*=UTF-8''n%C3%B6te.txt"#),
        file(r#"attachment; filename="plain.txt""#),
        file("attachment; filename*=latin-1''x.txt; filename=bare.txt"),
        file("attachment; filename*=UTF-8''%FF.txt"),
        file("attachment; filename*=UTF-8''%F"),
        Answer {
            status: 404,
            headers: Vec::new(),
            body: Vec::new(),
        },
        file("inline"),
    ]);
    let held = answered(client.export_note("n")).unwrap();
    assert_eq!(
        held.ok(),
        Some(rust::Download {
            name: Some("n\u{f6}te.txt".to_owned()),
            content_type: Some("text/plain".to_owned()),
            bytes: b"a note".to_vec(),
        })
    );
    let named = |client: &rust::Client<Fake>| {
        answered(client.export_note("n"))
            .ok()
            .and_then(Result::ok)
            .and_then(|file| file.name)
    };
    assert_eq!(named(&client).as_deref(), Some("plain.txt"));
    assert_eq!(named(&client).as_deref(), Some("bare.txt"));
    assert_eq!(named(&client), None);
    assert_eq!(named(&client), None);
    let missing = answered(client.export_note("n")).unwrap();
    assert!(
        matches!(&missing, Err(rust::Error::Status(answer)) if answer.status == 404),
        "{missing:?}"
    );
    let opened = answered(client.download_note("n")).unwrap().unwrap();
    assert_eq!(
        (opened.file_name(), opened.content_type(), opened.body),
        (None, Some("text/plain".to_owned()), b"a note".to_vec())
    );
    let sent = client
        .transport
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|request| request.accept)
        .collect::<Vec<_>>();
    assert_eq!(sent, ["*/*"; 7]);
}

#[test]
fn the_rust_client_sends_and_reads_a_list_of_its_type() {
    let answer = |status: u16, body: &str| Answer {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    };
    let client = client(vec![
        answer(200, r#"[{"text": "a"}, {"text": "b"}]"#),
        answer(200, "[]"),
        answer(200, r#"{"text": "a"}"#),
        answer(200, r#"[{"text": "a"}, {"text": 3}]"#),
        answer(200, r#"[{"text": "kept"}]"#),
        answer(202, ""),
    ]);
    let note = |text: &str| types::Note {
        text: text.to_owned(),
        created_at: None,
        owner: None,
        tags: None,
        meta: None,
    };
    let listed = answered(client.list_notes()).unwrap().unwrap();
    assert_eq!(listed, vec![note("a"), note("b")]);
    let empty = answered(client.list_notes()).unwrap().unwrap();
    assert_eq!(empty, Vec::<types::Note>::new());
    // One note, and a list that holds what is no note, are no list of notes.
    for _ in 0..2 {
        let unfit = answered(client.list_notes()).unwrap();
        assert!(matches!(unfit, Err(rust::Error::Json(_))), "{unfit:?}");
    }

    let new = |text: &str| types::NewNote {
        text: text.to_owned(),
    };
    let replaced = answered(client.replace_notes(&[new("x"), new("y")]))
        .unwrap()
        .unwrap();
    assert_eq!(replaced, rust::ReplaceNotesAnswer::Ok(vec![note("kept")]));
    let taken = answered(client.replace_notes(&[])).unwrap().unwrap();
    assert_eq!(taken, rust::ReplaceNotesAnswer::Accepted);

    let sent = client
        .transport
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert_eq!(
        (sent[0].method, sent[0].target.as_str(), sent[0].accept),
        ("GET", "/notebook", "application/json")
    );
    assert_eq!(sent[0].body, None);
    assert_eq!(
        (sent[4].method, sent[4].target.as_str()),
        ("PUT", "/notebook")
    );
    assert_eq!(
        sent[4].body.as_deref(),
        Some(br#"[{"text":"x"},{"text":"y"}]"#.as_slice())
    );
    assert_eq!(sent[5].body.as_deref(), Some(b"[]".as_slice()));
}

#[test]
fn the_rust_client_asks_for_the_content_type_of_a_file_of_one() {
    let client = client(vec![Answer {
        status: 200,
        headers: vec![("content-type".to_owned(), "image/png".to_owned())],
        body: b"\x89PNG".to_vec(),
    }]);
    let picture = answered(client.show_picture("n 1")).unwrap();
    assert_eq!(
        picture.ok(),
        Some(rust::Download {
            name: None,
            content_type: Some("image/png".to_owned()),
            bytes: b"\x89PNG".to_vec(),
        })
    );
    let sent = client
        .transport
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert_eq!(
        (sent[0].method, sent[0].target.as_str(), sent[0].accept),
        ("GET", "/notes/n%201/picture", "image/png")
    );
    assert!(sent[0].credential.is_some());
}
