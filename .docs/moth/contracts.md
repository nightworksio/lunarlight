# Contracts and clients

[`lunarlight-moth-contract`](../../crates/lunarlight-moth-contract/README.md)
turns the routes you describe into a contract: an OpenAPI 3.1 document,
a check that a change breaks no client, and clients in Rust, TypeScript,
PHP and Python.

## Describe a route

A type says its name and its JSON Schema by hand, as `Typed`, or has
them [derived](#derive-a-types-schema). Each route a client calls is
described after it is added, as an `Operation`:

<!-- from: crates/lunarlight-moth-contract/src/lib.rs -->

```rust
use lunarlight_moth::App;
use lunarlight_moth_contract::{AppContract, Client, Contract, Language, Operation, Typed, diff};

struct Note;

impl Typed for Note {
    const NAME: &str = "Note";
    const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}"#;
}

async fn show() -> &'static str {
    "{\"text\": \"Buy milk\"}"
}

let app = App::new(())
    .get("/notes/{id}", show)?
    .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))?;
let contract = app.contract().ok_or("a route is described")?;

let openapi = contract.openapi("Notes", "1.0.0");
assert!(openapi.contains(r##""$ref": "#/components/schemas/Note""##));

let released = Contract::read(&openapi)?;
assert!(diff(&released, contract).holds().is_ok());
assert!(diff(&released, &Contract::new()).holds().is_err());

let files = Client::new(Language::TypeScript).files(contract)?;
let client = files.iter().find(|file| file.path == "client.ts").ok_or("a client")?;
assert!(client.text.contains("async showNote(id: string): Promise<_types.Note> {"));
```

A description of a route the application does not have is refused as
`unrouted`. A route added in a group is described by its whole template,
the group's prefix and its own, and that is the path of the OpenAPI
document and of each client.

## An operation

An operation names its parameters of the query, each a text or texts
repeated, the type of its body, and what it answers on each status of
success, one or several:

<!-- from: crates/lunarlight-moth-contract/src/operation.rs -->

```rust
let operation = Operation::get("show note", "/notes/{id}")
    .doc("The note of this id.")
    .query("version", false)
    .query_repeated("tag", false)
    .answers::<Note>(200)
    .answers_nothing(202);
assert!(operation.queries()[1].repeated());
assert_eq!(operation.method(), Method::Get);
let successes: Vec<(u16, Option<&str>)> = operation
    .successes()
    .iter()
    .map(|success| (success.status(), success.answer()))
    .collect();
assert_eq!(successes, [(200, Some("Note")), (202, None)]);
```

A type that names another adds it with `uses`, so the contract holds
every type its schemas name:

<!-- from: crates/lunarlight-moth-contract/src/typed.rs -->

```rust
impl Typed for Note {
    const NAME: &str = "Note";
    const SCHEMA: &str = r##"{
        "type": "object",
        "properties": {"text": {"type": "string"}, "owner": {"$ref": "#/$defs/Owner"}},
        "required": ["text"]
    }"##;

    fn uses(types: &mut Types) {
        types.add::<Owner>();
    }
}
```

## Check a body

A handler that takes `Valid<T>` in place of `Json<T>` has its body held
to `T`'s schema first. A body that is off is answered `422` with one
problem that names every place, so a form shows each field's fault at
once:

<!-- from: crates/lunarlight-moth-contract/src/valid.rs -->

```rust
async fn write(Valid(note): Valid<NewNote>) -> String {
    note.text
}

let app = App::new(()).post("/notes", write)?;
```

```json
{"type":"about:blank","title":"Unprocessable Entity","status":422,
 "detail":"the body is off its type at 2 places","kind":"invalid_body",
 "errors":[{"pointer":"/text","reason":"minLength"},
           {"pointer":"/tags/1","reason":"type"}],
 "errors_cut":false}
```

- `pointer` is the JSON Pointer of the value in the body, and `reason`
  the keyword of the schema it does not meet. A member that is required
  and missing is a place of its own.
- `errors` holds 32 places at most, in 16 KiB at most, and `errors_cut`
  says whether there are more.
- A `format` is held too: a string that is no `email`, `uuid`,
  `date-time` or other format `lunarlight-schema` asserts is a place of
  the reason `format`.
- A place never says what the value was, only where and by which keyword.

The refusal passes through the pipeline as any other. Name a code for
it by `refused::<Invalid>()` and your own problem carries the same two
members. The log line says how many places are off, and never where: a
pointer is made of the body's own keys.

Describe the route with `.checked()` and the OpenAPI document writes the
`422`. Each client reads the places with `invalid()`, on its error, or
on its answer in Rust.

## Name a format the contract knows

A format no reader knows holds nothing, so a body would pass by a word
that is misspelt. A schema you declare names only the formats the
contract knows for a value of its type:

- a string's are the 19 of `lunarlight_schema::FORMATS`, which a body
  is held to;
- a whole number's are the widths of `lunarlight_codegen::WIDTHS`,
  `int32` or `uint8`, which say how a client holds it;
- a number's are `float` and `double`.

`describe` refuses another as the application is built, with an error
of the kind `format`. Its `format()` says the type, the JSON Pointer of
the keyword in its schema, the name, and the one it most likely meant:

```text
the format is not one the contract knows: `emali` at `/properties/mail/format` of `Contact`; did you mean `email`?
```

A width said of a string, or `email` of a number, is refused alike. A
schema that names no type takes the formats of every type.

A `Valid<T>` on a route you do not describe has no contract to refuse
it. It answers `500` of the kind `untyped_body` at each body, and says
the same of the format. So describe each route that checks its body.

A document `Contract::read` or `Contract::read_any` reads keeps each
format it names, since another wrote it. Only what you declare is held.

## Derive a type's schema

A schema written by hand is a constant beside its type, and `uses` adds
each type it names:

<!-- from: crates/lunarlight-moth-derive/tests/typed.rs -->

```rust
impl Typed for NewNote {
    const NAME: &str = "NewNote";
    const SCHEMA: &str = concat!(
        r#"{"type":"object","properties":{"#,
        r#""text":{"type":"string","minLength":1,"maxLength":8},"#,
        r#""stars":{"type":"integer","format":"uint8","minimum":1,"maximum":5},"#,
        r#""tags":{"type":"array","items":{"type":"string"}},"#,
        r##""pinnedBy":{"$ref":"#/$defs/Owner"},"##,
        r#""weight":{"type":"number","minimum":0,"maximum":1},"#,
        r##""owner":{"$ref":"#/$defs/Owner"}"##,
        r#"},"required":["text","stars","owner"]}"#,
    );

    fn uses(types: &mut Types) {
        types.add::<Owner>();
    }
}
```

[`lunarlight-moth-derive`](../../crates/lunarlight-moth-derive/README.md)
is an optional crate that writes the same `impl` from the struct's
fields. Nothing of Moth needs it:

<!-- from: crates/lunarlight-moth-derive/tests/typed.rs -->

```rust
#[derive(Deserialize, Typed)]
pub struct NewNote {
    #[schema(min_length = 1, max_length = 8)]
    pub text: String,
    #[schema(minimum = 1, maximum = 5)]
    pub stars: u8,
    #[serde(default)]
    #[schema(optional)]
    pub tags: Vec<String>,
    #[serde(default, rename = "pinnedBy")]
    #[schema(name = "pinnedBy")]
    pub pinned: Option<Owner>,
    #[serde(default)]
    #[schema(optional, minimum = 0, maximum = 1)]
    pub weight: f64,
    pub owner: Owner,
}
```

- A field's type says its member's: a `String`, a `bool`, a number, a
  `Vec` of one, or another type that is `Typed`, which `uses` adds.
- An `Option` and a field marked `optional` are left out of `required`.
- `name` gives the member the name serde reads it by.
- `min_length`, `max_length` and `format` hold a `String`, and `minimum`
  and `maximum` a number.

The derive knows the keywords above and no other. A closed set of
values, a union and `additionalProperties` stay a schema by hand, and a
rule that does not fit its field is an error while the application is
compiled, at the word that is off.

## A credential

A contract guarded by a credential has each operation sent with it, but
one marked `public()`, such as signing in. It goes in a header of its own
or as a bearer token, as its `Carrier` says:

<!-- from: crates/lunarlight-moth-contract/src/carrier.rs -->

```rust
let contract = Contract::new().guarded_by(Carrier::header("X-Token"))?;
assert_eq!(contract.carrier(), Some(&Carrier::header("x-token")));
assert_eq!(Carrier::bearer().header_name(), "authorization");
```

On an application, `AppContract::guarded_by` says the same. Each client
holds the credential its caller gives it, and none prints it.

## A refusal

An operation names the problems a caller acts on, each by its code and
the status it is answered with, `4xx` or `5xx`:

<!-- from: crates/lunarlight-moth-contract/src/operation.rs -->

```rust
let forget = Operation::delete("forget note", "/notes/{id}").refuses("NOTE_SHIPPED", 409);
let contract = Contract::new().with(forget)?;
let refusal = &contract.operations()[0].refusals()[0];
assert_eq!((refusal.code(), refusal.status()), ("NOTE_SHIPPED", 409));
```

With the `problem` feature, `refuses_with` takes a declared `Code`. Each
client tells a problem of a code its operation names from any other
error: Rust's `Error::Refused`, and the `refusal` of the others'
`ClientError`.

## A list

A body or an answer may be a list, as a route that lists answers. The
type named is the type of each item:

<!-- from: crates/lunarlight-moth-contract/src/operation.rs -->

```rust
let list = Operation::get("list notes", "/notes").answers_list::<Note>(200);
let success = &list.successes()[0];
assert_eq!((success.answer(), success.is_list()), (Some("Note"), true));
```

`body_list` says the same of a body. Each client takes and answers a
list of the type:

| Language | A body | An answer |
| --- | --- | --- |
| Rust | `&[Note]` | `Vec<Note>` |
| TypeScript | `readonly Note[]` | `Note[]` |
| PHP | `array`, as `list<Note>` | `array`, as `list<Note>` |
| Python | `list[Note]` | `list[Note]` |

A client refuses an answer that is no list, or that holds an item that
is not of its type. PHP's refuses a body that is no list of its type
before it is sent.

Each item is an object, or one of a few. A list of texts, of maps or of
lists is refused, as an item that is an object can gain a field without
breaking a client.

## A stream of events

An operation may answer with a stream of server-sent events, each one's
data JSON of a type. A stream is its operation's one success:

<!-- from: crates/lunarlight-moth-contract/src/operation.rs -->

```rust
let follow = Operation::get("follow notes", "/notes/events").streams::<Note>(200);
let success = &follow.successes()[0];
assert_eq!((success.answer(), success.form()), (Some("Note"), Form::Events));
```

Each client hands the stream over unread, through a transport that
streams: Rust's `Streams`, PHP's `Streams` and Python's `Streams` add
`open` to `send`, and TypeScript hands over the body `fetch` streams. The
answer comes as `Events` of the event's type, whose `read` reads one
event's data in TypeScript, PHP and Python. Heartbeats and resuming are
read by the caller's own code.

## A file

An operation may answer with a file, held in memory or streamed, as the
contract chooses:

<!-- from: crates/lunarlight-moth-contract/src/operation.rs -->

```rust
let export = Operation::get("export note", "/notes/{id}/export").answers_file(200, Held::Memory);
assert_eq!(export.successes()[0].form(), Form::File(Held::Memory));
```

A client answers a file in memory as a `Download`: its bytes, its name
as `content-disposition` gives it, and its content type. A streamed file
comes as the `Opened` answer a stream of events comes in, with its name
and content type beside the body.

A file may be of one content type, which each client asks for in
`accept`:

<!-- from: crates/lunarlight-moth-contract/src/operation.rs -->

```rust
let picture = Operation::get("show picture", "/notes/{id}/picture")
    .answers_file_of(200, Held::Memory, "image/PNG");
assert_eq!(picture.successes()[0].content_type(), Some("image/png"));
```

A file told with `answers_file` is of any content type: OpenAPI writes
it as `application/octet-stream`, and a client asks for `*/*`.

A content type is a type and a subtype, without parameters. One that is
not is refused as `Kind::Media`. So is JSON, `application/json` or a
media type of the suffix `+json`, and `text/event-stream`.

## Hold a release to its contract

Keep the OpenAPI document you released. In CI, read it back with
`Contract::read`, and `diff(&released, contract).holds()` fails where a
change would break a client written against it: a field taken away, a
type narrowed, a route gone.

A body and an answer are each an object, or a list of objects, so a
field can be added without breaking anyone.

One value that comes to be a list, or a list one value, breaks a client.
So does a file of one content type that comes to be of another.

## A document of another writer

`Contract::read` takes only the documents this crate writes.
`Contract::read_any` reads any OpenAPI 3.1 or 3.0 document, so a client
can be written for a service that is not yours:

<!-- from: crates/lunarlight-moth-contract/src/any/skipped.rs -->

```rust
let (contract, skipped) = Contract::read_any(r#"{
    "openapi": "3.0.3",
    "info": {"title": "Notes", "version": "1"},
    "servers": [{"url": "https://notes.example"}],
    "paths": {"/notes": {"delete": {"responses": {"204": {"description": "Gone."}}}}}
}"#)?;
assert_eq!(contract.operations()[0].name(), "delete notes");
assert_eq!(skipped.len(), 1);
assert_eq!((skipped[0].at(), skipped[0].reason()), ("/servers", Reason::Unheld));
assert_eq!(skipped[0].to_string(), "a contract holds no such part: /servers");
```

It keeps what a contract holds and lists the rest. Each `Skipped` has
the JSON Pointer of the part and a `Reason`, whose `name()` is a word in
snake case such as `unheld`, `media_type` or `operation`.

Show the list, or fail on it. `Reason::narrows` is true where a client
would call the service otherwise than the document says: an operation, a
parameter or a type is missing, a credential is not sent, or JSON of a
media type of its own is sent as `application/json`.

What is kept:

- Each schema under `components.schemas`, as a type. A 3.0 schema is
  translated: `nullable`, `format: binary`, `format: byte` and a boolean
  `exclusiveMinimum` become their 3.1 forms. `example` becomes
  `examples`.
- Each operation whose body is a JSON object or a list of objects, and
  whose answers are those, a stream of `text/event-stream`, or a file.
- A route that lists: an `array` whose `items` are objects is a list of
  them, written in place or as a component.
- A media type of the suffix `+json`, such as
  `application/vnd.api+json`, as the JSON it is. A contract holds no
  media type of its own, so a client sends and asks for
  `application/json`, and the media type is listed as `sent_as_json`.
- An answer of another media type alone, as a file of that content type:
  `image/png`, `text/plain`, `application/pdf`. It is held in memory, or
  streamed where its media type says `x-streamed: true`.
- Parameters of the path and of the query, as text.
- One credential: a key in a header, or a bearer token.

An operation keeps its `operationId` where no other operation has one
that reads alike. Any other is named from its method and path: the
method, then each word of the path in small letters, with `by` before a
parameter. `GET /notes/{id}` is `get notes by id`, and `GET /` is
`get root`.

Two names made alike are numbered in the order the document writes
them: `get a b`, then `get a b 2`.

A `$ref` is followed to a component of its kind, through sixteen
references at most. One that leaves the document, names nothing, or
comes round is listed, and what holds it is left out.

The document is at most a megabyte, 128 levels deep and 1024
operations. A larger one is refused, as is any version but 3.1 and 3.0.

## Clients

`Client::new(language).files(contract)` writes a client's files. The
types come from `lunarlight-codegen`, and the operations sit beside them
over a transport you hand in:

<!-- from: crates/lunarlight-moth-contract/src/client.rs -->

```rust
let contract = Contract::new().with(Operation::delete("forget note", "/notes/{id}"))?;
let files = Client::new(Language::Python).files(&contract)?;
let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
assert_eq!(paths, ["__init__.py", "client.py", "types/__init__.py"]);
assert!(files[1].text.contains("def forget_note(self, id: str) -> None:"));
```

Each client refuses an answer that is not of its type. The TypeScript one
reads a number as JavaScript does, so an integer is one no larger than
`Number.MAX_SAFE_INTEGER`.

The specification is [moth.md](../spec/moth.md#the-contract).
