# lunarlight-moth-derive

Moth's derives: each writes an `impl` an application otherwise writes by
hand, a line for each field of a struct.

Nothing needs this crate. Each trait a derive writes is written by hand
against public API, as the documentation of its own crate shows first,
and a derive writes that same `impl` and nothing else.

## A row by the names of its columns

`lunarlight-sql` reads a row into a struct by the names of its
columns, a line for each field:

```rust
use lunarlight_sql::{Columns, Named, SqlError};

struct Note {
    id: i64,
    owner: String,
    rank: Option<i32>,
}

impl Named for Note {
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
        Ok(Self {
            id: columns.get("id")?,
            owner: columns.get("owner_name")?,
            rank: columns.get("rank")?,
        })
    }
}
```

`Named` writes those lines, each column by its field's name unless
the field's `#[column(…)]` names another:

```rust
use lunarlight_moth_derive::Named;
use lunarlight_sql::{Columns, Named, SqlError, Value};

#[derive(Debug, PartialEq, Named)]
struct Note {
    id: i64,
    #[column(name = "owner_name")]
    owner: String,
    rank: Option<i32>,
}

let names = ["rank".to_owned(), "id".to_owned(), "owner_name".to_owned()];
let row = vec![Value::Null, Value::Integer(7), Value::Text("ada".to_owned())];
let note = Note::named(&mut Columns::new(&names, row)?)?;
assert_eq!(note, Note { id: 7, owner: "ada".to_owned(), rank: None });
```

## A type's schema

`lunarlight-moth-contract` holds a body to the JSON Schema its type
says through `lunarlight-typed`'s trait, a constant written beside the
type:

```rust
use lunarlight_typed::Typed;

struct NewNote {
    text: String,
    stars: Option<u8>,
}

impl Typed for NewNote {
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {
            "text": {"type": "string", "minLength": 1, "maxLength": 80},
            "stars": {"type": "integer", "format": "uint8", "minimum": 1, "maximum": 5}
        },
        "required": ["text"]
    }"#;
}
```

`Typed` writes it from the fields, each rule a word of the field's
`#[schema(…)]`, and the schema with no white space:

```rust
use lunarlight_moth_derive::Typed;
use lunarlight_typed::Typed;

#[derive(Typed)]
struct NewNote {
    #[schema(min_length = 1, max_length = 80)]
    text: String,
    #[schema(minimum = 1, maximum = 5)]
    stars: Option<u8>,
}

assert_eq!(NewNote::NAME, "NewNote");
assert_eq!(
    NewNote::SCHEMA,
    concat!(
        r#"{"type":"object","properties":{"#,
        r#""text":{"type":"string","minLength":1,"maxLength":80},"#,
        r#""stars":{"type":"integer","format":"uint8","minimum":1,"maximum":5}"#,
        r#"},"required":["text"]}"#,
    )
);
```

## What a derive refuses

A derive reads a struct as it is written and knows no type by more
than its name. What it cannot write well it refuses while the
application is compiled, at the place that is off, with what to write
there: a word it does not know, a rule the field's type takes none
of, a bound the type does not hold. A struct it does not read, one
that takes a parameter or has no named field, keeps its `impl` by hand.

## Where it stands

No crate of Moth names this one, for its tests either: it stands above
every other in the architecture table, alone, and an application that
wants the shorter spelling names it beside the crate whose trait it
derives. Its row lists the three outside crates a procedural macro is
written with, `proc-macro2`, `quote` and `syn`.

A procedural macro is built for the machine that compiles an
application and runs in the compiler, so this is no core crate: no
wasm32 build compiles it, and it is in no application that runs.

The `impl` a derive writes names its trait by the crate's own name,
`::lunarlight_sql::Named` and `::lunarlight_typed::Typed`, so the
application names that crate in its manifest under the name it is
published by, whether it is an application of Moth's or not.

A program that has the trait under another path, such as
`lunarlight::typed` through the umbrella, says on each struct which path
that is, written as it is for any path:

```rust
use lunarlight_moth_derive::Typed;
use lunarlight_typed::Typed;

#[derive(Typed)]
#[schema(crate = "lunarlight_typed")]
struct City {
    city: String,
}

assert_eq!(City::NAME, "City");
```

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
open source under the [MIT licence](../../LICENSE-MIT) or the
[Apache License 2.0](../../LICENSE-APACHE), as you choose.
