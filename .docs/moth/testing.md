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

## The fakes

Build the context over [`lunarlight-testkit`](../../crates/lunarlight-testkit/README.md)'s
fakes, each in memory and doing what its port says:

| Fake | Stands in for |
|---|---|
| `FakeClock`, `FakeTimer` | the time, and a wait, moved by the test |
| `FakeRandom` | random bytes, from a seed |
| `FakeKv` | the key-value store |
| `ScriptedSql`, or SQLite in memory | the SQL database |
| `ScriptedHttp` | a service, told what it will be asked and what to answer |
| `FakeSecrets` | the secrets port |
| `FakeSeen` | the store a webhook is accepted once through |
| `FakeFiles` | files below a directory |

The audit log in a test, over a fake store, clock and random bytes:

<!-- from: crates/lunarlight-moth/src/audit.rs -->

```rust
let clock = FakeClock::at("2026-12-16T09:00:00Z".parse()?);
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

`lunarlight_moth::conformance`, with the `limit` feature, is the one
application every host is held to. The suite in `vectors/moth/hosts/`
runs it in `TestHost` and inside each real host: hyper, workerd, Spin,
Viceroy and the Lambda runtime emulator.

A host of your own passes the same suite: run the application of
`conformance` in it, and answer the cases.

The specification is [moth.md](../spec/moth.md#testing).
