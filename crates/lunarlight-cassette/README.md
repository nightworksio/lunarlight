# lunarlight-cassette

Layer 4, proof: recording HTTP exchanges to a file with the secrets
scrubbed, and replaying them.

A test against a real service is slow and needs a credential. A recording
of one is neither, provided the credential never reaches the file.

```rust
use lunarlight_cassette::{Cassette, Limits, Replay};
use lunarlight_http::{Method, Request};

let file = r#"{ "version": 1, "exchanges": [{
    "request": { "method": "GET", "url": "https://api.example/notes", "headers": [],
                 "body": { "text": [] } },
    "response": { "status": 200, "headers": [], "body": { "text": ["[]"] } }
}] }"#;
let replay = Replay::new(Cassette::from_json(file, Limits::new())?);
// What is tested is handed `&replay`, which is an `Http`.
assert!(replay.finish().is_err(), "the test has not asked for its notes");
```

## What is here, and what is not

- `Recorder`, an `Http` around another that keeps what it sends, and
  `Scrub`, which says what is kept of it and what is replaced, with `Ids`
  for the ids that change with every recording.
- `Cassette`, which is read from a file's text within `Limits` and
  written to it.
- `Replay`, an `Http` that answers from a cassette, and `Matching`, which
  says which requests are the same.
- No files. A component reads none, so the text comes from the caller and
  goes back to it.

## The format

`schemas/cassette.schema.json` describes it, for a reader in any language.
This reads and writes version 1, `VERSION`, and refuses a file of any
other: a reader that guesses may replay it wrongly. Version 1 gains only
optional fields, which a reader passes over, so every reader of it reads
every file of it. Anything else is version 2. The PHP and TypeScript readers
answer the vectors in `vectors/cassette/` as this crate does.

## The leak gate

Scrubbing looks for what it knows, and what it does not know stays. So a
recording is not handed over while the gate finds in it a secret that was
sent, one the caller named, or a credential in a header or beside the name
of one. The gate is `lunarlight_redact::Gate`, which shares no code with
what removes credentials, and reads a text as JSON, URLs, XML, Base64 and
hexadecimal write one. A secret that
nobody named, in a place nothing tells of, is found by neither: read a new
recording before it is committed.

With the `problem` feature, which is off by default, a `ReadError` and a
`Refused` each explain themselves as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
