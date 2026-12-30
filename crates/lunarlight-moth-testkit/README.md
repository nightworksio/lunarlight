# lunarlight-moth-testkit

Moth's test doubles: what a test of an application acts with, as
`lunarlight-testkit`'s fakes are what a test of a component stands in
for its ports with.

- `TestSession`: a session begun for a test in the store the
  application admits sessions from, and the actor a request of the
  core's `TestHost` is made as, so that a test acts as whoever is signed
  in through the application's own admission and guards.

A double is no part of an application, so it is in no crate an
application ships: this one is only ever a dev-dependency, and
`lunarlight-arch` fails the build of a crate that names it as any
other kind.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
open source under the [MIT licence](../../LICENSE-MIT) or the
[Apache License 2.0](../../LICENSE-APACHE), as you choose.
