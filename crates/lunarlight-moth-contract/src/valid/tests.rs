use std::collections::BTreeMap;
#[cfg(feature = "problem")]
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use lunarlight_contract::{ERRORS, ERRORS_CUT};
use lunarlight_json::Limits as JsonLimits;
use lunarlight_moth::{App, Limits, Runs, Stage, StartError};
use serde::Deserialize;

use super::*;

/// Who a note is of.
#[derive(Deserialize)]
struct Owner {
    name: String,
}

impl Typed for Owner {
    const NAME: &str = "Owner";
    const SCHEMA: &str =
        r#"{"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]}"#;
}

/// A note to be written.
#[derive(Deserialize)]
struct NewNote {
    text: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    owner: Option<Owner>,
}

impl Typed for NewNote {
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r##"{
        "type": "object",
        "properties": {
            "text": {"type": "string", "minLength": 1},
            "tags": {"type": "array", "items": {"type": "string"}},
            "owner": {"$ref": "#/$defs/Owner"}
        },
        "required": ["text"],
        "additionalProperties": false
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Owner>();
    }
}

async fn write(Valid(note): Valid<NewNote>) -> String {
    let owner = note.owner.map(|owner| owner.name).unwrap_or_default();
    format!("{} {} {owner}", note.text, note.tags.len())
}

/// An application of one route that writes a note.
fn notes() -> App<()> {
    App::new(()).post("/notes", write).unwrap()
}

/// What the start of `app` comes to.
fn started(app: App<()>) -> Result<App<()>, StartError> {
    lunarlight_testkit::answered(app.start(Runs::nothing())).unwrap()
}

/// Why `app` does not start.
fn unstarted(app: App<()>) -> String {
    started(app).unwrap_err().to_string()
}

/// What `app` answers a body of `media` posted to `/notes`: its status
/// and its text.
fn sent(app: &App<()>, media: &str, body: &[u8]) -> (u16, String) {
    let request = http::Request::post("/notes")
        .header("content-type", media)
        .body(body.to_vec())
        .unwrap();
    let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
        panic!("the handler answers at once");
    };
    let text = std::str::from_utf8(response.body()).unwrap().to_owned();
    (response.status().as_u16(), text)
}

/// The same, of a body of JSON.
fn posted(app: &App<()>, body: &str) -> (u16, String) {
    sent(app, "application/json", body.as_bytes())
}

/// The start of the document of a body that is off at `places`.
fn blank(places: &str) -> String {
    let (count, _) = places.split_once(' ').unwrap();
    let head = format!(
        r#"{{"type":"about:blank","title":"Unprocessable Entity","status":422,"detail":"the body is off its type at {places}","kind":"invalid_body","#
    );
    let title = r#"{"id":"moth.title.unprocessable_entity","arguments":{}}"#;
    let detail =
        format!(r#"{{"id":"moth_contract.refused.type.at","arguments":{{"places":{count}}}}}"#);
    format!(r#"{head}"message":{{"title":{title},"detail":{detail}}},"#)
}

#[test]
fn a_body_of_its_type_reaches_the_handler() {
    let app = notes();
    assert_eq!(
        posted(&app, r#"{"text":"hi","tags":["a"],"owner":{"name":"Ada"}}"#),
        (200, "hi 1 Ada".to_owned())
    );
    assert_eq!(posted(&app, r#"{"text":"hi"}"#), (200, "hi 0 ".to_owned()));
    assert_eq!(
        posted(&app, "\u{feff}{\"text\":\"hi\"}"),
        (200, "hi 0 ".to_owned()),
        "a byte order mark is passed over"
    );
}

#[test]
fn a_body_off_its_type_is_answered_with_every_place_at_once() {
    let body = r#"{"text":"","tags":["a",1],"owner":{},"extra":true}"#;
    let (status, text) = posted(&notes(), body);
    assert_eq!(status, 422);
    let places = concat!(
        r#""errors":[{"pointer":"/text","reason":"minLength"},"#,
        r#"{"pointer":"/tags/1","reason":"type"},"#,
        r#"{"pointer":"/owner/name","reason":"required"},"#,
        r#"{"pointer":"/extra","reason":"additionalProperties"}],"#,
        r#""errors_cut":false}"#,
    );
    assert_eq!(text, format!("{}{places}", blank("4 places")));
}

/// How often [`Costly`] was read from a body.
static READ: AtomicUsize = AtomicUsize::new(0);

/// A body that says how often it is read.
struct Costly;

impl<'de> Deserialize<'de> for Costly {
    fn deserialize<D: serde::Deserializer<'de>>(read: D) -> Result<Self, D::Error> {
        READ.fetch_add(1, Ordering::SeqCst);
        let serde::de::IgnoredAny = Deserialize::deserialize(read)?;
        Ok(Self)
    }
}

impl Typed for Costly {
    const NAME: &str = "Costly";
    const SCHEMA: &str = r#"{"type": "object", "required": ["text"]}"#;
}

#[test]
fn a_body_off_its_type_is_read_into_nothing() {
    let take = |Valid(_): Valid<Costly>| async { "read" };
    let app = App::new(()).post("/notes", take).unwrap();
    assert_eq!(posted(&app, "{}").0, 422);
    assert_eq!(posted(&app, "{").0, 400);
    assert_eq!(READ.load(Ordering::SeqCst), 0);
    assert_eq!(posted(&app, r#"{"text":1}"#), (200, "read".to_owned()));
    assert_eq!(READ.load(Ordering::SeqCst), 1);
}

#[test]
fn one_place_is_one_place_and_a_missing_member_is_named_by_its_pointer() {
    let (status, text) = posted(&notes(), "{}");
    assert_eq!(status, 422);
    assert_eq!(
        text,
        format!(
            r#"{}"errors":[{{"pointer":"/text","reason":"required"}}],"errors_cut":false}}"#,
            blank("1 place")
        )
    );
    let (_, root) = posted(&notes(), "[]");
    assert!(
        root.ends_with(r#""errors":[{"pointer":"","reason":"type"}],"errors_cut":false}"#),
        "{root}"
    );
}

#[test]
fn a_body_that_is_not_json_is_refused_as_json_refuses_it() {
    let app = notes();
    let (status, text) = sent(&app, "text/plain", br#"{"text":""}"#);
    assert_eq!(status, 415);
    assert!(text.contains(r#""kind":"media""#), "{text}");
    assert!(!text.contains("errors"));
    let (status, text) = posted(&app, r#"{"text":"#);
    assert_eq!(status, 400);
    assert!(text.contains(r#""kind":"json""#), "{text}");
    let (status, text) = posted(&app, r#"{"text":"a","text":""}"#);
    assert_eq!(status, 400, "a member named twice is held to nothing");
    assert!(!text.contains("errors"));
    let (status, text) = sent(&app, "application/json", b"{\"text\":\"\xff\"}");
    assert_eq!(status, 400);
    assert!(text.contains(r#""kind":"text""#), "{text}");
}

/// A type whose schema takes more than serde reads into it.
#[derive(Deserialize)]
struct Loose {
    count: u8,
}

impl Typed for Loose {
    const NAME: &str = "Loose";
    const SCHEMA: &str = r#"{"type": "object"}"#;
}

#[test]
fn a_body_that_holds_and_is_not_the_type_is_unfit() {
    async fn count(Valid(loose): Valid<Loose>) -> String {
        loose.count.to_string()
    }
    let app = App::new(()).post("/notes", count).unwrap();
    assert_eq!(posted(&app, r#"{"count":1}"#), (200, "1".to_owned()));
    let (status, text) = posted(&app, r#"{"count":"one"}"#);
    assert_eq!(status, 422);
    assert!(text.contains(r#""kind":"unfit""#), "{text}");
    assert!(!text.contains("errors"));
}

#[test]
fn a_body_off_its_schema_names_its_places_though_serde_refuses_it_too() {
    let (status, text) = posted(&notes(), r#"{"text":1}"#);
    assert_eq!(status, 422);
    assert!(text.contains(r#""kind":"invalid_body""#), "{text}");
    assert!(text.contains(r#"{"pointer":"/text","reason":"type"}"#));
}

/// A list of words.
#[derive(Deserialize)]
struct Words {
    #[serde(default)]
    words: Vec<String>,
}

impl Typed for Words {
    const NAME: &str = "Words";
    const SCHEMA: &str = r#"{"type": "object", "properties": {"words": {"type": "array", "items": {"type": "string"}}}, "patternProperties": {"^x": {"type": "string"}}}"#;
}

async fn words(Valid(read): Valid<Words>) -> String {
    read.words.len().to_string()
}

/// The body of `count` words that are numbers.
fn numbers(count: usize) -> String {
    format!(r#"{{"words":[{}]}}"#, vec!["1"; count].join(","))
}

/// The value of `errors` in the document `text`, and of `errors_cut`.
fn members(text: &str) -> (String, bool) {
    let document = lunarlight_json::parse(text, &lunarlight_json::Options::new()).unwrap();
    let errors = document.root().get(ERRORS.into()).unwrap();
    let cut = document.root().get(ERRORS_CUT.into()).unwrap();
    (errors.raw().to_owned(), cut.raw() == "true")
}

#[test]
fn an_answer_names_as_many_places_as_it_holds_and_says_there_are_more() {
    let app = App::new(()).post("/notes", words).unwrap();
    assert_eq!(
        posted(&app, r#"{"words":["a","b"]}"#),
        (200, "2".to_owned())
    );
    let (_, text) = posted(&app, &numbers(MOST_PLACES));
    let (errors, cut) = members(&text);
    assert_eq!(errors.matches("pointer").count(), MOST_PLACES);
    assert!(!cut);
    assert!(text.contains("is off its type at 32 places"), "{text}");
    let (status, text) = posted(&app, &numbers(MOST_PLACES.saturating_add(1)));
    assert_eq!(status, 422);
    let (errors, cut) = members(&text);
    assert_eq!(errors.matches("pointer").count(), MOST_PLACES);
    assert!(cut);
    assert!(
        text.contains("is off its type at more than 32 places"),
        "{text}"
    );
}

/// The body of one member of a key of `x` and then `key` more bytes of
/// `a`, which is off as a number.
fn keyed(key: usize) -> String {
    format!(r#"{{"x{}":1}}"#, "a".repeat(key))
}

#[test]
fn the_places_of_an_answer_are_bounded_by_their_bytes() {
    let app = App::new(()).post("/notes", words).unwrap();
    // One place is `{"pointer":"/x…","reason":"type"}`, 32 bytes and the
    // key's, within the two brackets of the array.
    let fits = MOST_PLACES_BYTES.saturating_sub(34);
    let (_, text) = posted(&app, &keyed(fits));
    let (errors, cut) = members(&text);
    assert_eq!(errors.len(), MOST_PLACES_BYTES);
    assert!(!cut);
    assert!(text.contains("at 1 place\""), "{text}");
    let (status, text) = posted(&app, &keyed(fits.saturating_add(1)));
    assert_eq!(status, 422);
    assert_eq!(members(&text), ("[]".to_owned(), true));
    assert!(text.contains("at more than 0 places"), "{text}");
    let both = format!(r#"{{"xa":1,"x{}":1}}"#, "a".repeat(fits));
    let (_, text) = posted(&app, &both);
    let (errors, cut) = members(&text);
    assert_eq!(errors, r#"[{"pointer":"/xa","reason":"type"}]"#);
    assert!(cut, "a place that does not fit ends the places");
}

#[test]
fn a_key_of_the_body_is_written_as_json_writes_it() {
    let app = App::new(()).post("/notes", words).unwrap();
    let (_, text) = posted(&app, r#"{"x\"/~\n":1}"#);
    let (errors, _) = members(&text);
    assert_eq!(errors, r#"[{"pointer":"/x\"~1~0\n","reason":"type"}]"#);
}

#[test]
fn a_pipeline_without_problems_answers_a_bare_422() {
    let app = notes().without(Stage::Problems);
    assert_eq!(posted(&app, "{}"), (422, String::new()));
}

#[test]
fn a_body_past_the_schema_s_limits_is_answered_with_no_place() {
    let most = 2 * 1024 * 1024;
    let limits = Limits::new().body(most).json(JsonLimits::new().bytes(most));
    let app = notes().limits(limits);
    let long = format!(
        r#"{{"text":"{}"}}"#,
        "a".repeat(lunarlight_schema::Limits::BYTES)
    );
    let (status, text) = posted(&app, &long);
    assert_eq!(status, 422);
    assert_eq!(
        text,
        concat!(
            r#"{"type":"about:blank","title":"Unprocessable Entity","status":422,"#,
            r#""detail":"the body cannot be held to its type within the limits","#,
            r#""kind":"unchecked_body","message":{"#,
            r#""title":{"id":"moth.title.unprocessable_entity","arguments":{}},"#,
            r#""detail":{"id":"moth_contract.refused.unchecked","arguments":{}}},"#,
            r#""errors":[],"errors_cut":true}"#
        )
    );
}

/// A type whose schema is none.
#[derive(Deserialize)]
struct Broken {}

impl Typed for Broken {
    const NAME: &str = "Broken";
    const SCHEMA: &str = r#"{"type": "nothing"}"#;
}

/// A type that uses two types of one name.
#[derive(Deserialize)]
struct Doubled {}

/// Another owner, of the first's name.
struct Other;

impl Typed for Other {
    const NAME: &str = "Owner";
    const SCHEMA: &str = r#"{"type": "string"}"#;
}

impl Typed for Doubled {
    const NAME: &str = "Doubled";
    const SCHEMA: &str = r#"{"type": "object"}"#;

    fn uses(types: &mut Types) {
        types.add::<Owner>();
        types.add::<Other>();
    }
}

#[test]
fn an_application_whose_route_reads_a_type_with_no_schema_does_not_start() {
    async fn broken(Valid(_): Valid<Broken>) -> &'static str {
        "read"
    }
    async fn doubled(Valid(_): Valid<Doubled>) -> &'static str {
        "read"
    }
    let app = App::new(()).post("/notes", broken).unwrap();
    // Handed a request without being started, it holds the body to nothing
    // and says so.
    let (status, text) = posted(&app, "{}");
    assert_eq!(status, 500);
    assert!(text.ends_with(r#","kind":"unwired"}"#), "{text}");
    let app = app.post("/doubled", doubled).unwrap();
    // Neither is for a format, so neither names one.
    assert_eq!(
        unstarted(app),
        "the application lacks what its routes take: \
         POST /notes takes a body held to its type, and the type `Broken` has no schema a body can be held to; \
         POST /doubled takes a body held to its type, and the type `Doubled` has no schema a body can be held to"
    );
    assert!(started(notes()).is_ok());
}

/// A type whose schema names a format that is a slip of one.
#[derive(Deserialize)]
struct Misnamed {}

impl Typed for Misnamed {
    const NAME: &str = "Misnamed";
    const SCHEMA: &str =
        r#"{"type": "object", "properties": {"mail": {"type": "string", "format": "emali"}}}"#;
}

/// A text of a format no one knows.
struct Phone;

impl Typed for Phone {
    const NAME: &str = "Phone";
    const SCHEMA: &str = r#"{"type": "string", "format": "phone"}"#;
}

/// A type whose own schema names no format, and that uses one whose schema
/// names one no one knows.
#[derive(Deserialize)]
struct Called {}

impl Typed for Called {
    const NAME: &str = "Called";
    const SCHEMA: &str = r##"{"type": "object", "properties": {"at": {"$ref": "#/$defs/Phone"}}}"##;

    fn uses(types: &mut Types) {
        types.add::<Phone>();
    }
}

#[test]
fn an_application_whose_route_reads_a_type_of_a_format_no_one_knows_does_not_start() {
    async fn misnamed(Valid(_): Valid<Misnamed>) -> &'static str {
        "read"
    }
    async fn called(Valid(_): Valid<Called>) -> &'static str {
        "read"
    }
    let app = App::new(()).post("/notes", misnamed).unwrap();
    assert_eq!(
        unstarted(app),
        "the application lacks what its routes take: \
         POST /notes takes a body held to its type, and the type `Misnamed` has no schema a body can be held to: \
         it names the format `emali` at `/properties/mail/format` of `Misnamed`; did you mean `email`?"
    );
    let app = App::new(()).post("/notes", called).unwrap();
    let refused = unstarted(app);
    assert!(refused.contains("the format `phone`"), "{refused}");
    // The type named is the one a body was to be read as, and the format
    // is said of the one whose schema names it.
    let used = read::<Called>().err().map(|untyped| {
        let format = untyped.format;
        (
            untyped.name,
            format.map(|format| (format.of().to_owned(), format.meant())),
        )
    });
    assert_eq!(used, Some(("Called", Some(("Phone".to_owned(), None)))));
}

/// How many times the schema of [`Counted`] was read.
static SCHEMA_READ: AtomicUsize = AtomicUsize::new(0);

/// A type that counts each reading of its schema.
#[derive(Deserialize)]
struct Counted {}

impl Typed for Counted {
    const NAME: &str = "Counted";
    const SCHEMA: &str = r#"{"type": "object"}"#;

    fn uses(_: &mut Types) {
        SCHEMA_READ.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_type_s_schema_is_read_once_for_each_route_that_reads_it() {
    async fn counted(Valid(_): Valid<Counted>) -> &'static str {
        "read"
    }
    let app = App::new(()).post("/notes", counted).unwrap();
    assert_eq!(SCHEMA_READ.load(Ordering::SeqCst), 1);
    for _ in 0..2 {
        assert_eq!(posted(&app, "{}"), (200, "read".to_owned()));
        assert_eq!(posted(&app, "[]").0, 422);
    }
    assert_eq!(SCHEMA_READ.load(Ordering::SeqCst), 1);
}

/// A failure of the keyword `keyword` at `at` of a schema.
fn failed(schema: &str, value: &str) -> Failure {
    let every = Schema::read(schema).unwrap().check_every(value, 4).unwrap();
    every.places()[0].failure().clone()
}

#[test]
fn a_closed_member_or_item_is_named_by_the_keyword_that_closes_it() {
    let closed = |schema, value| reason(&failed(schema, value));
    assert_eq!(
        closed(r#"{"additionalProperties": false}"#, r#"{"a":1}"#),
        "additionalProperties"
    );
    assert_eq!(
        closed(r#"{"prefixItems": [{}], "items": false}"#, "[1,2]"),
        "items"
    );
    assert_eq!(closed("false", "1"), "false");
    assert_eq!(
        closed(r#"{"properties": {"items": false}}"#, r#"{"items":1}"#),
        "false"
    );
    assert_eq!(
        closed(
            r#"{"properties": {"additionalProperties": false}}"#,
            r#"{"additionalProperties":1}"#
        ),
        "false"
    );
    assert_eq!(
        closed(
            r#"{"patternProperties": {"items": false}}"#,
            r#"{"items":1}"#
        ),
        "false"
    );
    assert_eq!(closed(r#"{"not": {}}"#, "1"), "not");
    assert_eq!(
        closed(r#"{"properties": {"a": false}}"#, r#"{"a":1}"#),
        "false"
    );
    assert_eq!(
        closed(
            r#"{"items": {"additionalProperties": false}}"#,
            r#"[{"a":1}]"#
        ),
        "additionalProperties"
    );
    assert_eq!(closed(r#"{"type": "string"}"#, "1"), "type");
    assert_eq!(
        closed(
            r#"{"properties": {"properties": {"items": false}}}"#,
            r#"{"properties":[1]}"#
        ),
        "items",
        "a member named as a keyword is a name"
    );
    assert_eq!(
        closed(
            r#"{"allOf": [{"additionalProperties": false}]}"#,
            r#"{"a":1}"#
        ),
        "additionalProperties"
    );
    assert_eq!(closed(r#"{"prefixItems": [false]}"#, "[1]"), "false");
}

#[test]
fn what_a_body_is_refused_as_says_no_more_than_a_count() {
    let one = Invalid {
        places: 1,
        cut: false,
        by: By::Schema,
    };
    assert_eq!((one.places(), one.is_cut()), (1, false));
    assert_eq!(one.to_string(), "the body is off its type at 1 place");
    let many = Invalid {
        places: 0,
        cut: true,
        by: By::Schema,
    };
    assert_eq!((many.places(), many.is_cut()), (0, true));
    assert_eq!(
        many.to_string(),
        "the body is off its type at more than 0 places"
    );
    let two = Invalid {
        places: 2,
        cut: false,
        by: By::Schema,
    };
    assert_eq!(two.to_string(), "the body is off its type at 2 places");
    let ruled = |places, cut| Invalid {
        places,
        cut,
        by: By::Rules,
    };
    assert_eq!(
        ruled(1, false).to_string(),
        "the body breaks the rules of its route at 1 place"
    );
    assert_eq!(
        ruled(1, true).to_string(),
        "the body breaks the rules of its route at more than 1 place"
    );
    assert_eq!(
        ruled(32, true).to_string(),
        "the body breaks the rules of its route at more than 32 places"
    );
    let untyped = Untyped {
        name: "Note",
        format: None,
    };
    assert_eq!(
        untyped.to_string(),
        "the type `Note` has no schema a body can be held to"
    );
    assert_eq!(
        format!(
            "{:?}",
            Valid(NewNote {
                text: "hunter2".to_owned(),
                tags: Vec::new(),
                owner: None
            })
        ),
        "Valid(lunarlight_moth_contract::valid::tests::NewNote)"
    );
    assert_eq!([INVALID, UNCHECKED], ["invalid_body", "unchecked_body"]);
    assert_eq!((MOST_PLACES, MOST_PLACES_BYTES), (32, 16_384));
}

#[test]
fn each_refusal_says_whose_fault_it_is() {
    let unchecked = unchecked();
    assert_eq!(unchecked.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unchecked.kind(), UNCHECKED);
    assert_eq!(unchecked.explanation()[2], "Send a smaller body.");
    assert_eq!(unchecked.refused::<Unchecked>(), Some(&Unchecked));
}

/// What an application that names a code of its own answers.
#[cfg(feature = "problem")]
mod coded {
    use lunarlight_log::Line;
    use lunarlight_problem::Explain;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FIELDS = "ACME-7" { status: 422, title: "Fields", docs: "Mend each field." }
    }

    #[test]
    fn an_application_s_own_code_carries_the_places_and_the_log_never_does() {
        static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let app = notes()
            .log(|line: &Line| LINES.lock().unwrap().push(line.to_string()))
            .codes(|refusal: &Refusal| match refusal {
                Refusal::Feature { refused } => refused.refused::<Invalid>().map(|_| FIELDS),
                _ => None,
            });
        let (status, text) = posted(&app, r#"{"text":"","hunter2":true}"#);
        assert_eq!(status, 422);
        assert!(text.contains(r#""code":"ACME-7""#), "{text}");
        assert!(
            text.contains("Mend each place the answer names in `errors`"),
            "{text}"
        );
        assert_eq!(
            members(&text),
            (
                concat!(
                    r#"[{"pointer":"/text","reason":"minLength"},"#,
                    r#"{"pointer":"/hunter2","reason":"additionalProperties"}]"#
                )
                .to_owned(),
                false
            )
        );
        let lines = LINES.lock().unwrap();
        // A refusal the application codes is logged by its code, with
        // the refusal's own sentence beside it.
        let logged = "ACME-7: The request's body is not of the type the route reads. (the body is off its type at 2 places)";
        assert!(lines.iter().any(|line| line.ends_with(logged)), "{lines:?}");
        assert!(lines.iter().all(|line| !line.contains("hunter2")));
    }

    #[test]
    fn a_body_that_could_not_be_checked_explains_itself_with_its_members() {
        let problem = unchecked().explain(FIELDS);
        let held: Vec<(&str, &str)> = problem.members().collect();
        assert_eq!(held, [("errors", "[]"), ("errors_cut", "true")]);
    }
}

/// Each format a schema asserts, with a text that is of it and one that
/// is not, as the shared vectors of `schema` have them.
const FORMS: [(&str, &str, &str); 19] = [
    (
        "date-time",
        "1963-06-19T08:30:06Z",
        "1990-02-31T15:59:59.123-08:00",
    ),
    ("date", "1963-06-19", "2021-02-29"),
    ("time", "08:30:06Z", "22:59:60Z"),
    ("duration", "P4DT12H30M5S", "PT1D"),
    ("email", "joe.bloggs@example.com", ".test@example.com"),
    ("idn-email", "joe.bloggs@example.com", "te..st@example.com"),
    ("hostname", "www.example.com", "not_a_valid_host_name"),
    ("idn-hostname", "hostname", "-hello"),
    ("ipv4", "192.168.0.1", "256.256.256.256"),
    ("ipv6", "::1", "12345::"),
    (
        "uri",
        "http://foo.bar/?baz=qux#quux",
        "//foo.bar/?baz=qux#quux",
    ),
    ("uri-reference", "/abc", "1a:b"),
    (
        "iri",
        "http://[2001:0db8:85a3:0000:0000:8a2e:0370:7334]",
        "/abc",
    ),
    (
        "iri-reference",
        "#\u{192}r\u{e4}gm\u{ea}nt",
        "#\u{192}r\u{e4}g\\m\u{ea}nt",
    ),
    (
        "uuid",
        "2eb8aa08-aa98-11ea-b4aa-73b441d16380",
        "2eb8aa08aa9811eab4aa73b441d16380",
    ),
    (
        "uri-template",
        "http://example.com/dictionary/{term:1}/{term}",
        "{var:0}",
    ),
    ("json-pointer", "/foo/bar~0/baz~1/%a", "/foo/bar~"),
    ("relative-json-pointer", "0/foo/bar", "-1/foo/bar"),
    ("regex", "[a-z]+", "^(abc]"),
];

/// A body of members that each may be left out: one under the name of
/// each format, held to it, a whole number whose format says its width,
/// and one of any type that names a format.
#[derive(Deserialize)]
struct Formed(BTreeMap<String, serde_json::Value>);

impl Typed for Formed {
    const NAME: &str = "Formed";
    const SCHEMA: &str = concat!(
        r#"{"type":"object","properties":{"#,
        r#""date-time":{"type":"string","format":"date-time"},"#,
        r#""date":{"type":"string","format":"date"},"#,
        r#""time":{"type":"string","format":"time"},"#,
        r#""duration":{"type":"string","format":"duration"},"#,
        r#""email":{"type":"string","format":"email"},"#,
        r#""idn-email":{"type":"string","format":"idn-email"},"#,
        r#""hostname":{"type":"string","format":"hostname"},"#,
        r#""idn-hostname":{"type":"string","format":"idn-hostname"},"#,
        r#""ipv4":{"type":"string","format":"ipv4"},"#,
        r#""ipv6":{"type":"string","format":"ipv6"},"#,
        r#""uri":{"type":"string","format":"uri"},"#,
        r#""uri-reference":{"type":"string","format":"uri-reference"},"#,
        r#""iri":{"type":"string","format":"iri"},"#,
        r#""iri-reference":{"type":"string","format":"iri-reference"},"#,
        r#""uuid":{"type":"string","format":"uuid"},"#,
        r#""uri-template":{"type":"string","format":"uri-template"},"#,
        r#""json-pointer":{"type":"string","format":"json-pointer"},"#,
        r#""relative-json-pointer":{"type":"string","format":"relative-json-pointer"},"#,
        r#""regex":{"type":"string","format":"regex"},"#,
        r#""count":{"type":"integer","format":"int32"},"#,
        r#""either":{"format":"date"}"#,
        r#"}}"#,
    );
}

async fn formed(Valid(read): Valid<Formed>) -> String {
    read.0.len().to_string()
}

/// A body of the one member `name` that holds the text `value`.
fn member(name: &str, value: &str) -> String {
    New::Object(vec![(name, New::String(value))]).compact()
}

#[test]
fn a_text_is_held_to_the_format_its_schema_names() {
    let app = App::new(()).post("/notes", formed).unwrap();
    let names: Vec<&str> = FORMS.iter().map(|(name, _, _)| *name).collect();
    assert_eq!(names, lunarlight_schema::FORMATS);
    for (format, good, bad) in FORMS {
        assert_eq!(
            posted(&app, &member(format, good)),
            (200, "1".to_owned()),
            "{format}"
        );
        let (status, text) = posted(&app, &member(format, bad));
        assert_eq!(status, 422, "{format}");
        let places = format!(
            r#""errors":[{{"pointer":"/{format}","reason":"format"}}],"errors_cut":false}}"#
        );
        assert_eq!(text, format!("{}{places}", blank("1 place")), "{format}");
    }
}

#[test]
fn a_member_with_a_format_that_is_left_out_holds() {
    let app = App::new(()).post("/notes", formed).unwrap();
    assert_eq!(posted(&app, "{}"), (200, "0".to_owned()));
}

#[test]
fn a_width_holds_no_value_and_a_value_that_is_no_text_no_format() {
    let app = App::new(()).post("/notes", formed).unwrap();
    // The width of a whole number is a word about it, and a value that is
    // no text is held to no format.
    assert_eq!(
        posted(&app, r#"{"count":99999999999,"either":20210229}"#),
        (200, "2".to_owned())
    );
    // The same member as a text is held to its format.
    assert_eq!(posted(&app, &member("either", "2021-02-29")).0, 422);
    assert_eq!(posted(&app, &member("either", "2021-02-28")).0, 200);
}

#[test]
fn each_text_off_its_format_is_a_place_and_none_is_said_back() {
    let app = App::new(()).post("/notes", formed).unwrap();
    let body = New::Object(vec![
        ("uuid", New::String("a-secret-that-is-no-uuid")),
        ("date", New::String("1963-06-19")),
        ("email", New::String("another secret")),
    ])
    .compact();
    let (status, text) = posted(&app, &body);
    assert_eq!(status, 422);
    // The places are in the order the schema names its properties, which
    // is not the order the body wrote its members in.
    let places = concat!(
        r#""errors":[{"pointer":"/email","reason":"format"},"#,
        r#"{"pointer":"/uuid","reason":"format"}],"errors_cut":false}"#,
    );
    assert_eq!(text, format!("{}{places}", blank("2 places")));
    assert!(!text.contains("secret"));
}

#[test]
fn a_text_off_an_earlier_keyword_is_named_by_it_and_not_by_its_format() {
    async fn short(Valid(_): Valid<Short>) -> &'static str {
        "read"
    }
    let app = App::new(()).post("/notes", short).unwrap();
    assert_eq!(posted(&app, r#"{"at":"1963-06-19"}"#).0, 200);
    let (_, text) = posted(&app, r#"{"at":"1963-06-19 "}"#);
    assert!(
        text.ends_with(r#""errors":[{"pointer":"/at","reason":"maxLength"}],"errors_cut":false}"#),
        "{text}"
    );
    let (_, text) = posted(&app, r#"{"at":"1963-06-1"}"#);
    assert!(
        text.ends_with(r#""errors":[{"pointer":"/at","reason":"format"}],"errors_cut":false}"#),
        "{text}"
    );
}

/// A date of ten characters at most.
#[derive(Deserialize)]
struct Short {}

impl Typed for Short {
    const NAME: &str = "Short";
    const SCHEMA: &str = r#"{"type": "object", "properties": {"at": {"type": "string", "format": "date", "maxLength": 10}}}"#;
}

#[test]
fn a_body_that_passed_is_taken_once_by_whichever_holds_it() {
    let passed = Passed::new(7);
    let copy = passed.clone();
    assert_eq!(copy.take(), Some(7));
    assert_eq!(passed.take(), None);
}

#[test]
fn a_schema_is_read_asserting_its_formats() {
    assert!(read::<Formed>().is_ok_and(|schema| schema.asserts_formats()));
    assert!(read::<NewNote>().is_ok_and(|schema| schema.asserts_formats()));
}
