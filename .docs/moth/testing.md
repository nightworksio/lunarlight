# Testing a Moth application

A Moth application is tested in the test's own process, with no server,
no runtime and no network: `TestHost` runs it, and the kit's fakes stand
in for every port.

## `TestHost`

`TestHost` runs an application as every host runs it: its start steps,
its guards and its pipeline. A handler built of fakes answers when it is
first polled, so a test needs no executor:

<!-- from: crates/lunarlight-moth/src/test_host.rs -->

```rust
let app = App::new(()).get("/hello", hello)?;
let Poll::Ready(host) = lunarlight_port::poll_once(TestHost::start(app)) else {
    return Err("an application with no start steps starts when it is first polled".into());
};
let request = http::Request::get("/hello").header("host", "localhost").body(Vec::new())?;
let Poll::Ready(answer) = lunarlight_port::poll_once(host?.answer(request)) else {
    return Err("a handler that answers at once answers when it is first polled".into());
};
assert_eq!(answer.status(), 200);
assert_eq!(answer.body(), b"hello");
```

`App::answer` alone answers a request too, without the start steps.
`lunarlight_testkit::answered` polls a future once and fails where it
waits.

## A request written part by part

`host.get`, `post`, `put`, `patch` and `delete` begin a request, and
`request` one of any method. Each part is added by a method that hands
the request back:

<!-- from: crates/lunarlight-moth/src/test_host.rs -->

```rust
let answer = host.get("/notes").query("tag", "a b").query("tag", "c&d").answer()?;
answer.status(200)?.json_at("/tags", &json!(["a b", "c&d"]))?;
```

| Method | What it adds |
|---|---|
| `query(name, value)` | a pair of the query, percent-encoded |
| `header(name, value)` | a header; a name given twice is sent twice |
| `json(&value)` | the value as JSON, as `application/json` |
| `form(&[(name, value)])` | a form's fields, percent-encoded |
| `part(name, value)` | a field of a form posted in parts |
| `file(name, file_name, media, bytes)` | a file of such a form |
| `body(media, bytes)` | any bytes, said to be `media` |
| `acting(&actor)` | what says who the request is made as |

- A request is sent to `localhost` unless it has a `Host` of its own.
- `answer()` polls the application once, as a test of fakes needs.
  `send()` is the future, for a test whose runtime drives a port.
- A part that cannot be written is told when the request is sent, as an
  `AskError`: a path that is no target, a header that is none, a value
  that is no JSON, or an application that waits.

A form's fields, sent to a handler that takes a `Form`:

<!-- from: crates/lunarlight-moth/src/test_host/request.rs -->

```rust
let answer = host.post("/notes").form(&[("title", "milk & eggs")]).answer()?;
answer.status(200)?.text("added milk & eggs")?;
```

## What an answer is held to

An answer is a `TestAnswer`. Each check hands the answer back where it
holds, so checks follow one another with `?`:

<!-- from: crates/lunarlight-moth/src/test_host/answer.rs -->

```rust
let answer = TestAnswer::new(response);
answer
    .status(200)?
    .header("content-type", "application/json")?
    .json_at("/tags/1", &json!("b"))?;
```

| Check | Holds where |
|---|---|
| `status(code)` | the status is `code` |
| `header(name, value)` | a header `name` has the value |
| `no_header(name)` | there is no header `name` |
| `text(text)`, `body(bytes)` | the body is that, byte for byte |
| `json_at(pointer, &value)` | the body's JSON holds `value` at the JSON Pointer |
| `problem(type)` | it is a problem document of that `type` |
| `member(name, &value)` | the body's object has the member, such as a problem's own |
| `errors(&[(pointer, reason)])` | it is a `422` whose `errors` are those places, in order |
| `redirect(location)` | it is a `3xx` whose `Location` is that |
| `file(name, bytes)` | it is a file of that name and those bytes |

`json()` hands back the body as JSON, and `response()` the response, for
what no check reads.

A check that does not hold is an `Unmet`. It says what was expected and
shows the answer, so a failed test is read without running it again:

```text
expected the status 201
the answer is:
200 OK
content-type: text/plain

hello
```

The value of a `Set-Cookie` and of a challenge is withheld there. A body
is shown by its first 2048 characters.

## Events and sockets

An answer that is a stream of events is read to its end, and its body is what
was written. Where the test itself publishes, `opened()` in place of `answer()`
leaves the stream open, and `events()` hands over its `Writing`: each `piece()`
is an event.

`upgrading()` asks for a WebSocket, and `socket()` is the client's end of it.
It is `lunarlight-socket`'s `WebSocket`, and the route's work runs as the test
uses it:

<!-- from: crates/lunarlight-moth/src/test_host/socket.rs -->

```rust
let mut socket = host.get("/echo").upgrading().answer()?.socket()?;
answered(socket.send(SecretText::plain("hi")))??;
assert_eq!(answered(socket.receive())??, Received::Text("hi".to_owned()));
answered(socket.finished())?;
```

## Acting as someone signed in

A request is made as someone by an `Actor`, which puts what says so on
its headers. `lunarlight-moth-testkit` gives one, a `TestSession`: a
session begun in the store the application admits sessions from.

<!-- from: crates/lunarlight-moth-testkit/src/session.rs -->

```rust
let (sessions, random) = (Sessions::new(), FakeRandom::seeded(7));
let begun = TestSession::start(&sessions, &kv, &random, &clock, "account-7");
let account = answered(begun)??;
host.get("/me").acting(&account).answer()?.status(200)?.text("account-7")?;
host.get("/me").answer()?.status(401)?;
```

- The session is one as any other, so the request passes the
  application's own admission and guards, and the test proves them.
- `account.session().csrf()` is the token a form sends back.
- No build that ships takes it. Take it among the dev-dependencies:

```sh
cargo add --dev lunarlight-moth-testkit
```

An actor of your own is a type with one method, `signs`, such as one
that sets an `Authorization` of a token signed with a test's key.

## The fakes

Build the context over [`lunarlight-testkit`](../../crates/lunarlight-testkit/README.md)'s
fakes, each in memory and doing what its port says:

| Fake | Stands in for |
|---|---|
| `StoppedClock`, `StoppedTimer` | the time, and a wait, moved by the test |
| `FakeRandom` | random bytes, from a seed |
| `FakeKv` | the key-value store |
| `ScriptedSql`, or SQLite in memory | the SQL database |
| `ScriptedHttp` | a service, told what it will be asked and what to answer |
| `FakeSecrets` | the secrets port |
| `FakeSeen` | the store a webhook is accepted once through |
| `FakeFiles` | files below a directory |

Rows for a test are made by a `Factory` of
[`lunarlight-sql`](sql.md#rows-for-a-test), from a seeded
`FakeRandom`.

The audit log in a test, over a fake store, clock and random bytes:

<!-- from: crates/lunarlight-audit/src/lib.rs -->

```rust
let clock = StoppedClock::at("2026-12-16T09:00:00Z".parse()?);
let audit = Audit::new("audit", FakeKv::default(), clock, FakeRandom::seeded(7));
answered(audit.record("user:7", "note.delete", "note:12"))??;
```

## A recorded service

A cassette of [`lunarlight-cassette`](../../crates/lunarlight-cassette/README.md)
replays the exchanges recorded against a real service, with its secrets
scrubbed. A `Replay` is an `Http`, so it goes where the client would:

<!-- from: crates/lunarlight-cassette/src/lib.rs -->

```rust
let replay = Replay::new(Cassette::from_json(file, Limits::new())?);
// What is tested is handed `&replay`, which is an `Http`.
```

[Testing](../components/testing.md) says more of the fakes and of
cassettes.

## One suite for every host

`lunarlight_moth::conformance`, with the `limit` and `idempotency`
features, is the one application every host is held to. The suite in `vectors/moth/hosts/`
runs it in `TestHost` and inside each real host: hyper, workerd, Spin,
Viceroy and the Lambda runtime emulator.

[A host of your own](own-host.md) passes the same suite, from a repository of its own too. Its
test builds the application of `conformance`, and hands its script
`conformance::SUITE`, the path of the script that asks the cases:

<!-- from: crates/lunarlight-moth/src/conformance.rs -->

```js
// tests/conformance.mjs, run as `node conformance.mjs "$SUITE"`
const suite = await import(pathToFileURL(process.argv[2]));
const send = suite.overHttp(port);
await suite.listening(send);
suite.said(await suite.conform(send, { clients: false, leave: false }));
```

`conforms_in_node!` of `lunarlight-testkit` runs such a script within a limit
of time and reads what it said. Take the crates from the repository, by `git` or
by a path, as the cases are the repository's.

| Pass | Where your host |
|---|---|
| `unwinds: false` | ends with a panic |
| `packs: false` | has a platform that packs its answers |
| `streams: false` | hands over a request or an answer whole |
| `holds: false` | lets go of each request once it is answered |
| `files: false` | gives its application no files |
| `clients: false` | is told no client's address, as `wasmtime serve` is not, which `moth-wasi`'s suite is asked under |
| `leave: false` | cannot let go of a client that takes nothing; otherwise what `leaving` makes |

A host that holds a connection serves `conformance::holding(app)`, added last,
which has a stream of events and a socket. The suite asks for the stream with
the rest, and `talking(port)` asks for the socket.

A host told no address is asked what it answers without one. No `Peer` is
there, a `Forwarded` is not believed, a rate limit by the client holds nobody,
and an `Idempotency-Key` kept by the client is refused. Hold both by another
subject there, such as an account.

The specification is [moth.md](../spec/moth.md#testing), and
[moth-requests.md](../spec/moth-requests.md#a-tests-requests) for a
test's requests and its answers' checks.
