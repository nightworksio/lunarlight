# lunarlight-moth-contract

Moth's contract: each route's request and response types read as a
contract in the JSON Schema subset `schema` reads, written as an `OpenAPI`
3.1 document, held by a diff against the contract last released that
fails a change that would break a client, and written as a client in
Rust, TypeScript, PHP and Python through `codegen`'s emitters.

A feature crate is a part an application may leave out, so it names
`moth` and the components and no other feature crate, builds for both
wasm32 targets, and reaches no runtime. Its row in the architecture table
lists no outside crate.

The crate is empty: it is TODO's P10.24.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
