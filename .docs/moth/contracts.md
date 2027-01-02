# Contracts and clients

[`lunarlight-moth-contract`](../../crates/lunarlight-moth-contract/README.md)
turns the routes you describe into a contract of
[`lunarlight-contract`](../../crates/lunarlight-contract/README.md)'s: an
OpenAPI document, a check that a change breaks no client, and clients in
Rust, TypeScript, PHP and Python.

## Describe a route

A type says its name and its JSON Schema by hand, as `Typed`, or has
them [derived](#derive-a-types-schema). Each route a client calls is
described after it is added, as an `Operation`:

<!-- from: crates/lunarlight-moth-contract/src/lib.rs -->

```rust
use lunarlight_contract::{Contract, Operation, diff};
use lunarlight_moth::App;
use lunarlight_moth_contract::AppContract;
use lunarlight_typed::Typed;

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

let released = Contract::read(&contract.openapi("Notes", "1.0.0"))?;
assert!(diff(&released, contract).holds().is_ok());
```

The contract writes its document and a client in each language:

<!-- from: crates/lunarlight-contract/src/lib.rs -->

```rust
let openapi = contract.openapi("Notes", "1.0.0");
assert!(openapi.contains(r##""$ref": "#/components/schemas/Note""##));

let released = Contract::read(&openapi)?;
assert!(diff(&released, &contract).holds().is_ok());
assert!(diff(&released, &Contract::new()).holds().is_err());

let files = Client::new(Language::TypeScript).files(&contract)?;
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

<!-- from: crates/lunarlight-contract/src/operation.rs -->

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

A status that is no success may hold an answer too. A save that comes after
another's is answered `409` with the note that is there, so its caller can
show both. Say so with `declines`:

<!-- from: crates/lunarlight-contract/src/operation/declined.rs -->

```rust
// The note as it is saved, or as another saved it before.
let save = Operation::put("save note", "/notes/{id}")
    .body::<Note>()
    .answers::<Note>(200)
    .declines::<Note>(409);
```

Each client then answers with the note of either status and tells you which.
Any other failure is an error, and so is a problem (RFC 9457) on `409`.

A type that names another adds it with `uses`, so the contract holds
every type its schemas name:

<!-- from: crates/lunarlight-typed/src/types.rs -->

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

- `message`, left out here, says what `title` and `detail` do in no language:
  the id of each and its arguments.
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

## Hold a body to your own rules

A schema says what a value is, and not that an end is after its start or
that an address is free. A route names such rules itself, as `Rules`, and
puts them before its handler:

<!-- from: crates/lunarlight-moth-contract/src/rule.rs -->

```rust
let rules = Rules::<Hotel, Booking>::new()
    .holds("ends_before_start", |booking, faults| {
        if booking.end <= booking.start {
            faults.at(&Pointer::root().child("end"));
        }
    })
    .asks("room_taken", Free);

let hotel = Hotel { rooms: Arc::new(Rooms(vec!["12".to_owned()])) };
let app = App::new(hotel).post("/bookings", rules.before(book)?)?;
```

- `holds` is a rule over the value alone, a function. `asks` is one that
  waits for a store, a type that implements `Ask`.
- Each has a kind, a word of yours in snake case. It is the `reason` of
  each place the rule names, in the same `422` a schema's places are in,
  within the same bounds.
- A kind that is a keyword of a schema, `type` or `required`, is refused
  by `before`, as a client could not tell the two apart.

A rule that asks is handed one part of the context, which the context
`Holds` as it does a handler's `Part`:

<!-- from: crates/lunarlight-moth-contract/src/rule.rs -->

```rust
impl Ask<Booking> for Free {
    type Part = Arc<Rooms>;
    type Failed = StatusCode;

    fn ask<'a>(
        &'a self,
        rooms: Arc<Rooms>,
        booking: &'a Booking,
        faults: &'a mut Faults,
    ) -> Asking<'a, StatusCode> {
        Asking::new(async move {
            if rooms.0.contains(&booking.room) {
                faults.at(&Pointer::root().child("room"));
            }
            Ok(())
        })
    }
}
```

The schema comes first, and a body that is off it is held to no rule:
there is no value yet. Then every rule over the value runs. Only where
none is broken are the ones that ask asked, in turn, so a body that is
refused anyway costs the store nothing.

A store that fails has not refused the value. `ask` answers its
`Failed`, a `503` or a problem of your own, and that is the answer.

### A rule decides no race

Two requests may ask at once whether a room is free, and both be told it
is. A unique constraint of the database is what decides which is first.
Keep the constraint, and answer its refusal as the rule would have, with
`Invalid::by_rule` and the rule's own kind:

<!-- from: crates/lunarlight-moth-contract/src/valid.rs -->

```rust
let place = Pointer::root().child("address");
let refused = Invalid::by_rule("address_taken", &place);
assert_eq!((refused.kind(), refused.status().as_u16()), ("invalid_body", 422));
```

A client then reads one document, whichever of the two said it. The rule
is there to name every fault of a form at once, and the constraint to be
right.

### Name the kinds in the contract

`Operation::ruled(&rules)` describes the body, that it is checked, and the
kind of each rule. OpenAPI writes the `reason` of a place as one of those
kinds or any other text, since a schema's keywords are reasons too. `diff`
lists a kind that came or went, and neither breaks a client.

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
it, so the application's start does: it is refused `unwired`, and says
the route and the same of the format.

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
    pub tags: Vec<String>,
    #[serde(default, rename = "pinnedBy")]
    pub pinned: Option<Owner>,
    #[serde(default)]
    #[schema(minimum = 0, maximum = 1)]
    pub weight: f64,
    pub owner: Owner,
}
```

- A field's type says its member's: a `String`, a `bool`, a number, a
  `Vec` of one, or another type that is `Typed`, which `uses` adds.
- An `Option`, a field serde gives a default or may leave out, and a
  field marked `optional` are left out of `required`.
- serde's `rename` and `rename_all` name a member, and `skip` leaves it
  out. A `name` that is not serde's is an error. A serde word that shapes
  the body otherwise, `flatten` or `tag`, asks for a schema by hand.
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

<!-- from: crates/lunarlight-contract/src/carrier.rs -->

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

<!-- from: crates/lunarlight-contract/src/operation/success.rs -->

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

Where your application asks who sent a request
[before a route](routing.md#who-may-know-what-is-there), a stranger is
refused on every path but the open ones. Name that refusal once, after
`App::admitting_first`, and each operation it may answer has it:

<!-- from: crates/lunarlight-moth-contract/src/app.rs -->

```rust
let app = App::new(())
    .admitting_first::<Office>(&["/sign-in"])?
    .refusing_first("NOT_OF_THE_OFFICE", 401)?
```

The code is one of a problem of your own, or one `App::codes` names for the
refusal of `moth-auth`. An application that admits somebody first and names
no refusal cannot describe a route they are asked for on, and does not start
where it described one before, so none is left out of the document.

## A list

A body or an answer may be a list, as a route that lists answers. The
type named is the type of each item:

<!-- from: crates/lunarlight-contract/src/operation/success.rs -->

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

<!-- from: crates/lunarlight-contract/src/operation/success.rs -->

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

OpenAPI 3.1 writes the event's type as the `schema` of
`text/event-stream`, and has no word for an item of a stream.
[OpenAPI 3.2](#openapi-31-or-32) says each event in full.

## A webhook you send

An application lists each webhook it sends, by its name and the type of
its body. Nothing finds them for you:

<!-- from: crates/lunarlight-moth-contract/src/app.rs -->

```rust
let app = App::new(()).sends(Delivery::of::<Shipped>("order.shipped"))?;
let contract = app.contract().ok_or("the application sends a webhook")?;
assert_eq!(contract.deliveries().len(), 1);
```

The document names each under `webhooks`, a `post` a subscriber
implements. Sending one is your own code, and no client is written of it.
`diff` holds a webhook that is no longer sent, or whose body changes for
whoever reads it, to break a client.

## OpenAPI 3.1 or 3.2

`openapi` writes OpenAPI 3.1, which most tools read. Ask for 3.2 with
`openapi_in`:

<!-- from: crates/lunarlight-contract/src/openapi.rs -->

```rust
let document = Contract::new().openapi_in(Version::V3_2, "Notes", "1.0.0");
assert!(document.starts_with("{\n  \"openapi\": \"3.2.1\","));
assert_eq!(Contract::read(&document)?, Contract::new());
```

In 3.2 a stream of events has an `itemSchema`: an object whose `data` is a
string of JSON of the event's type. `unsaid` lists what a version leaves
out, each with its place and the reason `unsaid`:

<!-- from: crates/lunarlight-contract/src/openapi/events.rs -->

```rust
let unsaid = contract.unsaid(Version::V3_1);
assert_eq!(unsaid[0].reason(), Reason::Unsaid);
```

A contract is the same whichever version it was written in, so one
released as 3.1 is compared with one written as 3.2, and a client of
either is the same.

## A file

An operation may answer with a file, held in memory or streamed, as the
contract chooses:

<!-- from: crates/lunarlight-contract/src/operation/success.rs -->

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

<!-- from: crates/lunarlight-contract/src/operation.rs -->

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

A route that is going, as `Group::retired` has it, is `deprecated` in the
document with its day. `diff_on` takes the time as well, and lets the route
be taken out on that day and no sooner:

<!-- from: crates/lunarlight-contract/src/diff.rs -->

```rust
let going = Retirement::read("2026-06-30T00:00:00Z", Some("2027-06-30T00:00:00Z"))?;
let released = Contract::new().with(Operation::delete("forget note", "/v1/notes/{id}").retired(going))?;
let day = SystemTime::UNIX_EPOCH + Duration::from_secs(1_814_313_600);
let before = day - Duration::from_secs(1);
assert!(diff_on(&released, &Contract::new(), before).holds().is_err());
assert!(diff_on(&released, &Contract::new(), day).holds().is_ok());
```

A client marks its function deprecated, with the day it goes and what
follows: `#[deprecated]` in Rust, `@deprecated` in TypeScript,
`#[\Deprecated]` in PHP, and a line of the docstring in Python.

A route held to an `Idempotency-Key`, as `Group::idempotent` has it, names
that header in the document, and the `kind` of each problem a key is refused
by. `diff` fails a key newly required, and one no longer asked for.

A client's function takes the key as an argument, `idempotency_key` or
`idempotencyKey`: always, or as one you may leave out where the route's key
is `optional`. The client never makes one up. Make one for each request with
`IdempotencyKey`, by `random`, or in Rust by `from_random` of bytes you drew,
and keep it: send the request again with the same key, or it is carried out
twice.

## A document of another writer

`Contract::read` takes only the documents this crate writes.
`Contract::read_any` reads any OpenAPI 3.2, 3.1 or 3.0 document, so a client
can be written for a service that is not yours:

<!-- from: crates/lunarlight-contract/src/any/skipped.rs -->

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
- A stream of a 3.2 document by its `itemSchema`, where its events' data
  is JSON of a `contentSchema`.
- Each webhook whose body is JSON of a component.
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

The document is at most a megabyte, 128 levels deep, 1024 operations
and 1024 webhooks, and the components its references name are 32
megabytes, each counted as often as it is named. Raise the limit a longer
document passes with `Contract::read_any_within(document,
Limits::new().bytes(4 * 1024 * 1024))`.

A larger one is refused, as is any
version but 3.2, 3.1 and 3.0. An operation of `query`, or of a
method `additionalOperations` names, is listed as an operation left out.

## Clients

`Client::new(language).files(contract)` writes a client's files. The
types come from `lunarlight-codegen`, and the operations sit beside them
over a transport you hand in:

<!-- from: crates/lunarlight-contract/src/client.rs -->

```rust
let contract = Contract::new().with(Operation::delete("forget note", "/notes/{id}"))?;
let files = Client::new(Language::Python).files(&contract)?;
let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
assert_eq!(paths, ["__init__.py", "client.py", "types/__init__.py"]);
assert!(files[1].text.contains("def forget_note(self, id: str) -> None:"));
```

An app in a browser sends its written client through the client of its page,
[`client`](../components/apps.md#client), which keeps the session's token and
the time limits:

<!-- from: crates/lunarlight-contract/tests/in_a_page.rs -->

```rust
let url = self.0.url(&request.target)?;
let mut asked = lunarlight_http::Request::new(method, url).accepting(request.accept);
if let Some(body) = request.body {
    let json = SecretText::plain(media::JSON);
    asked = asked.replacing("content-type", json).body(body);
}
if let Some(key) = &request.idempotency_key {
    asked = asked.replacing("idempotency-key", SecretText::plain(key.as_str()));
}
let answer = self.0.send(asked).await?;
let Some(body) = &answer.body else {
    return Err(ClientError::too_long(&answer));
};
```

Each client refuses an answer that is not of its type. The TypeScript one
reads a number as JavaScript does, so an integer is one no larger than
`Number.MAX_SAFE_INTEGER`.

The specification is [moth.md](../spec/moth.md#the-contract).
