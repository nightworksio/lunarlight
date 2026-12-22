# Contracts and clients

[`lunarlight-moth-contract`](../../crates/lunarlight-moth-contract/README.md)
turns the routes you describe into a contract: an OpenAPI 3.1 document,
a check that a change breaks no client, and clients in Rust, TypeScript,
PHP and Python.

## Describe a route

Moth has no procedural macro, so a type says its name and its JSON Schema
by hand, as `Typed`. Each route a client calls is described after it is
added, as an `Operation`:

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

The refusal passes through the pipeline as any other. Name a code for
it by `refused::<Invalid>()` and your own problem carries the same two
members. The log line says how many places are off, and never where: a
pointer is made of the body's own keys.

Describe the route with `.checked()` and the OpenAPI document writes the
`422`. Each client reads the places with `invalid()`, on its error, or
on its answer in Rust.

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

## Hold a release to its contract

Keep the OpenAPI document you released. In CI, read it back with
`Contract::read`, and `diff(&released, contract).holds()` fails where a
change would break a client written against it: a field taken away, a
type narrowed, a route gone.

A body and an answer are each an object, so a field can be added without
breaking anyone.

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
