# Lunarlight in Rust

The Rust crates are the engines. Each component is a crate of its own,
`lunarlight-<name>`, and `lunarlight` re-exports all of them.

## Install

Take `lunarlight` with only the components you name:

```sh
cargo add lunarlight --no-default-features --features redact,secret
```

`lunarlight::redact`, `lunarlight::secret` and the rest are each a crate
under its short name. A feature may also name a whole layer, such as
`engines`. Or take the crates alone:

```sh
cargo add lunarlight-redact lunarlight-secret
```

The toolchain is Rust 1.98 or later, edition 2024.
[Stability](../stability.md) says how that moves, and what a 0.x version
promises.

For tests there is `lunarlight-testkit`, which has a fake for every port:

```sh
cargo add --dev lunarlight-testkit
```

Take it at the version of the other crates, whose ports its fakes
implement. [Testing](../components/testing.md) shows them.

## A first program

It knows a password, and takes it out of a line before the line is
written:

<!-- from: crates/lunarlight/src/lib.rs -->

```rust
use lunarlight::redact::{Redactor, RuleError};
use lunarlight::secret::Secret;

fn main() -> Result<(), RuleError> {
    let password = Secret::named("DATABASE_PASSWORD", "hunter2");
    let redactor = Redactor::builder()
        .known(vec![password])
        .named_known(true)
        .build()?;

    // login failed for [REDACTED:DATABASE_PASSWORD]
    let line = redactor.text("login failed for hunter2");
    println!("{line}");
    Ok(())
}
```

A `Secret` cannot be printed by accident: `println!("{password}")` writes
`[REDACTED:DATABASE_PASSWORD]`, and `password.expose()` alone gives the
value. [Secrets and redaction](../components/secrets.md) has the rest.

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
