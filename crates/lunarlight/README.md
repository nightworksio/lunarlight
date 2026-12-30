# lunarlight

Above the layers: every Lunarlight component in one dependency, each
under its short name.

The components are crates of their own, and an application can take any
of them alone.

This crate is a convenience over them, not a requirement: it holds no
code, and re-exports each component behind a Cargo feature of the
component's short name, so `lunarlight::redact` is `lunarlight-redact` and
`lunarlight::egress_reqwest` is `lunarlight-egress-reqwest`. A component
is the same crate whether it is taken alone or through here.

## A first program

```sh
cargo add lunarlight --no-default-features --features redact,secret
```

It knows a password, and takes it out of a line before the line is
written:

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

## Everything by default, a variant on request

Every component, every part and every adapter is on by default, but for
the SHA-1 parts (below). A variant names the ones it wants:

```sh
cargo add lunarlight --no-default-features --features redact,webhook
```

A component's feature turns on its crate alone. A part that the crate
makes optional is a feature of its own, `<component>-<part>` after the
crate's feature, which turns on the component and that part:
`webhook-sign` signs where `webhook` verifies, `http-http` hands a
request and an answer to and from the `http` crate's, and
`messageformat-dates` formats a date with ICU's data. Every part is on
by default, so a variant that names `webhook` alone carries no signer.
The three features that reach across the components (below) are no
parts.

The one exception is SHA-1, which is broken for anything that must
resist a collision: `crypto-native-sha1`, `crypto-rustcrypto-sha1` and
`crypto-webcrypto-sha1` are parts a build turns on by name, for a format
that still names it, and the default leaves them out.

A feature per layer turns on that layer's components: `base`, `values`,
`engines`, `edges` and `proof`. The layers below come in only as those
components name them, so `engines` compiles the values an engine reads
with and no other. A layer's feature takes its core crates and its
backends, and none of its runtime adapters, so each builds for
`wasm32-unknown-unknown` and `wasm32-wasip2`.

## Adapters

An adapter is a feature like a component. `crypto-native`,
`egress-reqwest`, `egress-tokio`, `trace-grpc`, `mcp-tokio`,
`store-postgres` and `store-sqlite` reach a runtime or a C library that
no wasm32 target has, so they are compiled off wasm32 alone and the
default builds on every target.

The adapters of Workers and of Spin are empty off their host.

`lunarlight-egress-fastly` and `lunarlight-store-fastly-kv` are each a
workspace of its own and are taken alone, and `lunarlight-testkit` is
only ever a dev-dependency, so none of them is here. Nor are the host
crates `native`, `stop-tokio` and `open`, which carry out no component's
port: the adapters that need one name it.

## Across the components

- `problem` turns on `lunarlight-problem`, and the conversion of the
  errors of every other component that is on into a `Problem`. The
  errors of the base components are converted by `lunarlight-problem`
  itself, each behind a part of its own, as `problem-bytes` converts
  those of `bytes`.
- `js`, which is off by default, turns on the `js` feature of each
  component that has one, for a JavaScript host on
  `wasm32-unknown-unknown`.
- `system`, which is off by default, turns on the `system` feature of
  each component that has one: the host's own source behind a port,
  such as `rand`'s `SystemRandom`, which an application names and a
  component does not.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
