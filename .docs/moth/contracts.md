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

A document `Contract::read` reads keeps each format it names, since
another wrote it. Only what you declare is held.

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
