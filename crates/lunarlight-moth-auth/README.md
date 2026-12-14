# lunarlight-moth-auth

Moth's auth: bearer tokens checked by `token`, sign-in by OAuth and
OpenID Connect through `oauth` and `webhook`'s ID tokens, passkeys through
`webauthn`, and sessions in a cookie of `http`'s, with a CSRF check on
every request that changes something.

Each is a component's work, wired into the pipeline here. A feature crate
is a part an application may leave out, so it names `moth` and the
components and no other feature crate, builds for both wasm32 targets,
and reaches no runtime. Its row in the architecture table lists no
outside crate.

The crate is empty: it is TODO's P10.15.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
