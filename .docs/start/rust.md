# Lunarlight in Rust

The Rust crates are the engines. Each component is a crate of its own,
`lunarlight-<name>`, and `lunarlight` re-exports all of them.

## Install

Nothing is on crates.io yet: until 0.1.0, take the crates from git. One
component:

```toml
[dependencies]
lunarlight-redact = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-secret = { git = "https://github.com/nightworksio/lunarlight" }
```

Or `lunarlight`, with only the components you name, or a whole layer:

```toml
[dependencies]
lunarlight = { git = "https://github.com/nightworksio/lunarlight", default-features = false, features = ["redact", "webhook"] }
# lunarlight = { git = "…", default-features = false, features = ["engines"] }
```

`lunarlight::redact`, `lunarlight::webhook` and the rest are then each
crate under its short name. The toolchain is Rust 1.98 or later, edition
2024.

Once 0.1.0 is released, every crate is on crates.io:

```sh
cargo add lunarlight-redact lunarlight-secret
cargo add lunarlight --no-default-features --features redact,webhook
```

For tests, take `lunarlight-testkit` from git as a dev-dependency: it has
a fake for every port, and it is never on crates.io. [Testing](../components/testing.md) shows them.

## A first program

A credential held in a `Secret` cannot be printed by accident:

<!-- from: crates/lunarlight-secret/src/lib.rs -->

```rust
let token: Secret<String> = Secret::named("API_TOKEN", "not-a-real-token");
assert_eq!(format!("{token:?}"), "[REDACTED:API_TOKEN]");
assert_eq!(format!("sent with {token}"), "sent with [REDACTED:API_TOKEN]");
assert_eq!(serde_json::to_string(&token)?, r#""[REDACTED:API_TOKEN]""#);
assert_eq!(token.expose(), "not-a-real-token");
```

And a line that holds one anyway is cleaned before it is written:

<!-- from: crates/lunarlight-redact/src/lib.rs -->

```rust
let redactor = Redactor::builder()
    .known(vec![Secret::named("DATABASE_PASSWORD", "hunter2")])
    .named_known(true)
    .build()?;

// By value, under the name it was learned by, and by key.
let line = redactor.text("login failed for hunter2");
assert_eq!(line, "login failed for [REDACTED:DATABASE_PASSWORD]");
```

## How the crates fit together

- **No runtime.** A core crate names no executor, and builds for
  `wasm32-unknown-unknown` and `wasm32-wasip2`. A port returns
  `impl Future + Send`, and your adapter runs it.
- **Ports in, values out.** A component is handed a `Clock`, a `Random`,
  an `Http` or a `Kv`; it never reaches for the host's own.
- **Requests as values.** An engine that talks to a service writes a
  `Request` and reads a `Response`; you send it through any client, with
  the [egress policy](../components/egress.md) in front.
- **Errors that explain.** Each reader's error is a kind and a place,
  never the input, and with the `problem` feature it becomes a
  [`Problem`](../components/observing.md#problem).

## Where next

- [The components](../components/README.md), area by area, with examples.
- [Moth](../moth/README.md), for a whole application on any host.
- [.docs/components.md](../components.md), every crate by layer.
- Each crate's README, under `crates/lunarlight-<name>/`, is its crate
  doc.
