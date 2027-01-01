---
goal: Test it all
---

# Testing with Lunarlight

Every port has one fake, every port with a contract has a suite each
implementation must pass, and every engine answers shared vectors in each
language. A test of code built on Lunarlight needs no network, no
runtime and no real clock.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`testkit`](#testkit) | fakes, scripted clients, conformance suites, golden files | yes | | |
| [`cassette`](#cassette) | HTTP exchanges recorded with secrets scrubbed, and replayed | yes | yes | yes |
| [the vectors](#the-vectors) | the cases every language answers alike | all | all | all |

## `testkit`

Take it as a dev-dependency, at the version of the other crates, whose
ports its fakes implement:

```sh
cargo add --dev lunarlight-testkit
```

A fake does what its port says, in memory:
`StoppedClock`, `StoppedTimer`, `FakeRandom`, `FakeSecrets`, `FakeResolver`,
`FakeKv`, `FakeFiles`, `FakeCrypto` and more. A future made of fakes
answers at once, so `answered` polls it with no runtime.

A clock and a timer that let a minute pass at once:

<!-- from: crates/lunarlight-testkit/src/time.rs -->

```rust
let clock = StoppedClock::default();
let timer = StoppedTimer::new(&clock);
// A test that only wants the waits to be over lets them be.
timer.run(timer.sleep(Duration::from_secs(60))).await;
assert_eq!(clock.now().as_second(), 60);
assert_eq!(timer.waits(), [Duration::from_secs(60)]);
```

A scripted client is told what it will be asked and what to answer, and
`finish` says where the two differed:

<!-- from: crates/lunarlight-testkit/src/http.rs -->

```rust
use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_testkit::ScriptedHttp;

let notes = "https://api.example/notes";
let http = ScriptedHttp::default()
    .failing(Method::Get, notes, UnansweredKind::TimedOut)
    .answering(Method::Get, notes, Response::new(200, Headers::new(), "[]"));
// What is tested is handed `&http` here, and asks twice.
```

A connection scripted line by line, for a protocol such as SMTP:

<!-- from: crates/lunarlight-testkit/src/dialer.rs -->

```rust
let dial = Dial::plain("mail.example", 587).unwrap();
let dialer = ScriptedDialer::default().opening(
    &dial,
    ScriptedStream::default()
        .answers("220 mail.example\r\n")
        .expects("EHLO me\r\n"),
);
```

`ScriptedSql`, `ScriptedInfer`, `ScriptedWebSockets` and the rest work
the same way, and each can answer late, never, or break off.

### Conformance suites

A port's signature says what may be called; a suite says what must be
true afterwards, once, for every implementation:

<!-- from: crates/lunarlight-testkit/src/conformance.rs -->

```rust
conformance::suite! {
    /// What every [`Counter`] does.
    pub fn counter<C: Counter>: a_number_is_given_out_once
}

async fn a_number_is_given_out_once<C: Counter>(counter: &C) -> Result<(), Failure> {
    ensure(counter.next().await != counter.next().await, "the same number came twice")
}
```

Every store backend, every egress adapter and every Moth host runs the
suite of its port. Beside them: `golden` and `mutate` for a format's
files, `tables` for the constants a twin reads, and `live`, the gate
before a test that reaches a real service. See the
[crate README](../../crates/lunarlight-testkit/README.md) and
[the spec](../spec/l4.md).

## `cassette`

A test against a real service is slow and needs a credential; a
recording of one is neither, as long as the credential never reaches the
file. A `Replay` is an `Http`:

<!-- from: crates/lunarlight-cassette/src/lib.rs -->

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
```

In PHP a `Recorder` sends each `Http\Request` through a callable of the
application's, and a `Replay` answers one:

<!-- from: bindings/php/tests/CassetteClassesTest.php -->

```php
$replay = new Replay(new Cassette($written), new Matching(headers: ['authorization']));
self::assertSame('ok', $replay->send(self::signed())->body()?->expose());
$replay->finish();
```

The file format is version 1, and fields are only ever added to it as
optional ones. See the
[crate README](../../crates/lunarlight-cassette/README.md),
[the spec](../spec/l4.md) and [`vectors/cassette`](../../vectors/cassette).

## The vectors

`vectors/<component>/` holds the cases every implementation answers: the
Rust crate, the PHP extension, the TypeScript package and the wasm
module. Each case is a JSON file of what is given and what is expected.

- A change to an engine changes its vectors in the same push, and every
  implementation passes them.
- A twin reads the crate's constants from its `tables.json`, never from
  Rust source.
- A crate with a package in another language has that file, but the few
  that declare no public constant: `twins` of `lunarlight-arch` names one
  that does not.
- A test of each package, in every language, reads the file its crate
  writes, unless the package repeats no constant: `twins` names one that
  does neither, and keeps the list of those that repeat none.
- [`vectors/ENGINES`](../../vectors/ENGINES) lists the engines held to
  this.

[vectors/README.md](../../vectors/README.md) says how a case is written,
and [SPEC.md](../../SPEC.md) section 4 how a component is proven.
