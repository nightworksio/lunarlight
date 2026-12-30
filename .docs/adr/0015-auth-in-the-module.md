# ADR-0015: Sign-in runs through the module, and a package can refuse to answer without it

**Status:** Accepted
**Date:** 2026-12-19

## Context

[ADR-0007](0007-rust-only-components-and-twins.md) keeps a component that
is small in TypeScript out of the wasm module: crossing into the module
costs more than the work, so `token`, `webauthn` and `crypto` are pure
TypeScript, and only the engines whose answers are large or many
(`redact`, `webhook`, `statement`) are carried.

A sign-in service is made of exactly those small pieces: a token in a
link, a one-time code in a mail, a session's id and its limits, the check
that a request came from the service's own pages, a passkey's
registration and sign-in, and a signature on each call between services.
Each is cheap. Together they decide who is let in.

[ADR-0003](0003-one-answer-in-three-languages.md) holds every
implementation to the same vectors, but a vector holds only what it
names. Where two implementations can answer in production, a difference no
vector holds yet shows on one host and not on the next.

For a redactor that is a leaked line; for sign-in it is a door that opens
on one host and not on another. The owner asked for one answer in
production, the Rust one, for every piece of sign-in, and for a way to be
sure of it.

## Decision

1. **The module carries sign-in.** `token`, with its one-time codes and
   its TOTP codes;
   `webauthn`, the passkey ceremonies of a relying party; `session`, a
   session's id, its limits and the cross-site check; and `webhook-sign`
   and `webhook-id-token` beside `webhook`, the signature of a call
   between services and the check of an ID token a sign-in service is
   handed. Each is a feature of the module and of the bridge, and `auth`
   turns them all on.
   This overrides ADR-0007's reason for `token` and `webauthn`, crossing
   costs more than the work, for these components alone: the cost of a
   crossing is paid so that the Rust crate is the one engine, and the
   reason is the one answer, not the speed.

2. **A package can require the module.** Each package the module carries
   for sign-in takes it as every package does, `useWasm(module)`, and
   answers with its own code where it was given none. Given
   `{ required: true }`, or through `requireWasm(module)`, it throws where
   the module is refused, and from then on throws `ModuleRequired` from
   every call the module carries rather than answering with its own code.
   An application that must not run on the twin says so once at start-up,
   and a module that is missing, of another version or built without the
   engine stops it there.

3. **The twins stay.** Each TypeScript package keeps its own code, held
   to the same vectors, for a host that does not require the module, and
   so that a difference shows in a test before it shows in production.

4. **What is new is built as every component is.** One-time codes go into
   `token`, since a code is kept and checked as a token's hash is, with
   the same key rules, and so do TOTP codes (RFC 6238), the second factor
   an authenticator app shows: a code is worked out from a secret and the
   time, and the caller's record of the last step it took makes it hold
   once, as its record of a one-time code does. The session's id, its limits and the cross-site
   check are `session`'s, a component of the engines' layer with no store
   and no cookie, which `signin` uses
   and the TypeScript twin answers. Each has its vectors in
   `vectors/<component>/`, and each feature of the module its size budget.

5. **The module's build for sign-in ships with each release.**
   An application that builds where no Rust is installed takes the
   built module and the packages it needs from
   `@nightworksio/lunarlight-auth`, at the release's version, which
   CI builds from the release's tag, attests and attaches to the
   release with a manifest of every file's SHA-256. It installs the
   tarball by its address there. Nothing a workstation builds is
   shipped.

## Alternatives

**Leave sign-in in TypeScript.** It is smaller and faster to call. It lost
because two engines would answer in production, which ADR-0003 already
refused for the engines it carries, and sign-in is where a difference
costs most.

**The module alone, with no twin.** There would be nothing to drift. It
lost because the twin is what a Worker that cannot afford the module
runs, and what shows a difference in the suite before a release.

**Fall back silently, as every other package does.** It lost because a
module that fails to load would go unnoticed, and the twin would answer
in production with nobody knowing. A required module fails at start-up,
where it is seen.

**A component of its own for codes.** It lost because a code is minted
from random digits and kept as a keyed hash, which is what `token` holds
already, and a second component would repeat its key and purpose rules.

## Consequences

**SPEC 2.3 names the module for `token`, `webauthn` and `session`.** Their
packages hand their work to it as `webhook`'s does, and their vectors run
a second time through it inside a count of every call.

**A Worker that requires the module pays its size.** The `auth` build has
a budget of its own, measured as every other feature's is.

**`signin` keeps its store and its cookies,** and asks `session` for
an id, its hash, whether a session's time is up, and whether a request
came from the application's own pages.

## Related

- [ADR-0003](0003-one-answer-in-three-languages.md): one answer, held by vectors
- [ADR-0007](0007-rust-only-components-and-twins.md): which components reach TypeScript, and why the module carries few
- SPEC 2.3, which has the table of what each binding carries
