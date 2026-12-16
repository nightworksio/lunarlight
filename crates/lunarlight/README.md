# lunarlight

Above the layers: every Lunarlight component in one dependency, each
under its short name.

The components are crates of their own, and an application can take any
of them alone.

This crate is a convenience over them, not a requirement: it holds no
code, and re-exports each component behind a Cargo feature of the
component's short name,

so `lunarlight::redact` is `lunarlight-redact` and
`lunarlight::egress_reqwest` is `lunarlight-egress-reqwest`. A component
is the same crate whether it is taken alone or through here.

## Everything by default, a variant on request

Every component and every adapter is on by default. A variant names the
ones it wants:

```toml
[dependencies]
lunarlight = { version = "0.0.0", default-features = false, features = ["redact", "webhook"] }
```

A component comes whole, with every feature of its own but the three
that reach across the components (below): `http` hands a request and
an answer to and from the `http` crate's, `markdown` writes HTML and
`webhook` signs as well as it verifies.

A feature per layer turns on that layer's components: `base`, `values`,
`engines`, `edges` and `proof`. The layers below come in only as those
components name them, so `engines` compiles the values an engine reads
with and no other. A layer's feature takes its core crates and none of
its adapters, so each builds for `wasm32-unknown-unknown` and
`wasm32-wasip2`.

## Adapters

An adapter is a feature like a component. `crypto-native`,
`egress-reqwest`, `egress-tokio`, `store-postgres` and `store-sqlite`
reach a runtime or a C library that no wasm32 target has, so they are
compiled off wasm32 alone and the default builds on every target.

The adapters of Workers and of Spin are empty off their host.

`lunarlight-egress-fastly` and `lunarlight-store-fastly-kv` are each a
workspace of its own and are taken alone, and `lunarlight-testkit` is
only ever a dev-dependency, so none of them is here.

## Across the components

- `problem` turns on `lunarlight-problem`, and the conversion of the
  errors of every other component that is on into a `Problem`.
- `js`, which is off by default, turns on the `js` feature of each
  component that has one, for a JavaScript host on
  `wasm32-unknown-unknown`.
- `system`, which is off by default, turns on the `system` feature of
  each component that has one: the host's own source behind a port,
  such as `rand`'s `SystemRandom`, which an application names and a
  component does not.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
