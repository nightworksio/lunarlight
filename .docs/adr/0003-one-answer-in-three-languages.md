# ADR-0003: One answer in three languages, held by shared vectors

**Status:** Accepted
**Date:** 2026-12-04

## Context

Three of the components are engines that NightWorks needs outside Rust.
Beatrax is PHP and redacts its logs and reads bank statements. Euclid is
TypeScript on Workers and verifies webhooks from about fifteen vendors. Each
engine therefore exists up to five times: the Rust crate, a pure-PHP
package, the PHP extension built from the Rust crate, a pure-TypeScript
package, and the wasm build of the Rust crate (SPEC 1.1).

The pure-language packages are not optional extras. NativePHP on a phone
cannot be assumed to load a custom extension, so the PHP package alone has
to be correct. A Worker may not want the weight of a wasm module for one
HMAC. So there are, on purpose, independent implementations of the same
rules.

Independent implementations drift. For these engines drift is a security
bug: a webhook that verifies in TypeScript and is refused in Rust, or a
token the PHP redactor leaves in a log that the Rust one removes.

## Decision

1. **Every engine has vectors in `vectors/<component>/`.** A vector is one
   JSON file with `component`, `case`, `input` and `expect`, as
   [`vectors/README.md`](../../vectors/README.md) defines.

2. **Every implementation runs the same files.** No implementation keeps a
   private copy, a translation or a subset.

3. **An expected failure is an error kind, never a message.** `expect` is
   `{ "ok": … }` or `{ "error": "<kind>" }`, and the kind is one
   `snake_case` name shared by all languages. The wording of a message
   stays each language's own.

4. **A vector that one implementation fails blocks the merge.** `just
   vectors` finds every implementation that exists, runs it, and fails if
   any fails. It passes while an implementation does not exist yet, and it
   refuses a vector no runner reads and a runner that reads no vector.

5. **An engine change brings its vectors in the same pull request.** CI
   fails a pull request that changes an engine's `src/` and not its
   vectors, unless a commit says `Vectors: unchanged, <why>`.

6. **The format is held once, in Rust,** by `lunarlight-arch`, before any
   implementation reads a file.

## Alternatives

**Only the Rust engine, reached through the extension and wasm.** There
would be one implementation and nothing to drift. It lost on the two hosts
above: a phone that cannot load the extension, and a Worker that will not
pay for the module. The polyfill has to exist, so it has to be held to the
same answers.

**Each implementation with its own tests, ported by hand.** This is what
the four projects have now, and it is the cause of the problem in SPEC 1.3.

**Generate the PHP and TypeScript from the Rust.** It lost because no
generator produces idiomatic, reviewable PHP from Rust, and code nobody can
review is the wrong place for signature checks.

**Expect exact error messages.** It would catch more differences. It lost
because every wording improvement would become a change in three languages,
and the messages would stop improving.

## Consequences

**A behaviour that is not in a vector is not promised across languages.**
When an adoption finds a difference, the fix starts by adding the vector
(SPEC 5).

**Vendors' published test vectors go in as they are published,** so the
engines are held to the vendor's own answers where the vendor gives them.

**The first Rust runner arrives with the first engine (P2),** and the PHP
and TypeScript runners with P4. Until then `just vectors` runs nothing and
says so.

**The waiver in decision 5 is trust.** A commit can claim its change cannot
alter an answer. The claim is in the history for a reviewer to read, which
is the most a script can ask for.

## Related

- [`vectors/README.md`](../../vectors/README.md): the format and how an implementation is found
- SPEC 2.1, principle 7, and SPEC 2.3
