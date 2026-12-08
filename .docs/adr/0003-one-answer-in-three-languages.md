# ADR-0003: One answer in three languages, held by shared vectors, with Rust the engine wherever a binding loads

**Status:** Accepted
**Date:** 2026-12-04

## Context

Some of the components are engines that NightWorks needs outside Rust.
PHP applications redact their logs and read bank statements. TypeScript on
Workers verifies webhooks from many vendors. Each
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

A host that can load the extension or the module has two implementations
to choose from, the binding and the package's own code. Which of them
answers there has to be one rule, or the same application answers by one
on this server and by the other on the next.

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

5. **An engine change brings its vectors in the same change.** CI fails a
   pull request, and a push to `main`, that changes an engine's `src/` and
   not its vectors, unless a commit names it in a line
   `Vectors: unchanged (<component>[, <component>...]), <why>`, which
   waives those components and no other. `just ci` holds the same against
   `origin/main`.

6. **The format is held once, in Rust,** by `lunarlight-arch`, before any
   implementation reads a file.

7. **Rust is the engine wherever a binding loads.** Where the extension or
   the module carries a component (SPEC 2.3), the package hands its work to
   it, and the package's own PHP or TypeScript is the fallback for a host
   that cannot load it. The package asks which one answers: the extension
   registers a version for each component it carries and the module answers
   them from `versions()`, and a package hands its work only to a binding
   that carries its component at the package's own version. A binding of
   another version is not used, and the package answers itself.

8. **A test proves the hand-off.** The two implementations give the same
   answers, so no answer shows which of them gave it, and a package whose
   hand-off is broken passes every vector with its own code. So the vectors
   run again through the binding, inside a count of every call into it. In
   TypeScript the module is handed over wrapped in that count and the
   package's own engine is replaced by one that throws: a case that leaves
   the count where it was fails, and in a third run, with a module that
   says another version, a case that calls into it fails. In PHP the
   extension's `guard` build keeps the count, by class and method, and lets
   a setting stand in for a component's version. A package that hands its
   work over runs its whole suite with the binding and without it, and
   coverage and the mutants are judged over both runs together.

## Alternatives

**Only the Rust engine, reached through the extension and wasm.** There
would be one implementation and nothing to drift. It lost on the two hosts
above: a phone that cannot load the extension, and a Worker that will not
pay for the module. The polyfill has to exist, so it has to be held to the
same answers.

**The package's own code first, and the binding only where an application
asks for it.** A package would then work the same on every host by default.
It lost because the default is what runs: two engines would answer in
production, and a difference no vector holds yet would show between two
hosts of one application. With Rust first, the package's own code answers
only where nothing else can.

**Trust the hand-off without a count.** The vectors pass with and without
the binding, so a second run of them looks like proof. It lost because a
package that never calls the binding passes that run too.

**Each implementation with its own tests, ported by hand.** This is what separate
projects end up with, and it is the cause of the problem in SPEC 1.3.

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

**A package's fallback is tested as hard as its hand-off.** On a host with
the binding the package's own code does not run, so only the suite keeps it
right: the run without the binding is held to the same vectors, coverage
and mutants as the run with it.

**A binding and its packages are released together.** A package uses only a
binding of its own version, so an extension left behind by a Composer
update stops being used, silently and safely, until it is updated too.

**The waiver in decision 5 is trust.** A commit can claim its change cannot
alter an answer. The claim is in the history for a reviewer to read, which
is the most a script can ask for.

## Related

- [`vectors/README.md`](../../vectors/README.md): the format and how an implementation is found
- SPEC 1.1, SPEC 2.1, principle 7, and SPEC 2.3, which has the table of what each binding carries
- [ADR-0007](0007-rust-only-components-and-twins.md): which components have twins at all
