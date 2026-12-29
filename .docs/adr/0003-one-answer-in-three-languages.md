# ADR-0003: One answer in three languages, held by shared vectors, with Rust the engine wherever a binding loads

**Status:** Accepted
**Date:** 2026-12-04

## Context

Some of the components are engines that NightWorks needs outside Rust.
PHP applications redact their logs and read bank statements. TypeScript on
Workers verifies webhooks from many vendors.

In PHP an engine is the Rust
crate, reached through the extension. In TypeScript it exists twice more:
a pure-TypeScript package, and the wasm build of the crate (SPEC 1.1). A
Worker may not want the weight of a wasm module for one HMAC, so the
TypeScript package is, on purpose, a second implementation of the same
rules.

Independent implementations drift. For these engines drift is a security
bug: a webhook that verifies in TypeScript and is refused in Rust. And a
binding can drift from its crate: an extension that hands a value over
wrongly answers differently from the crate it wraps.

A host that can load the module has two implementations to choose from, the binding and the package's own code. Which of them
answers there has to be one rule, or the same application answers by one
on this server and by the other on the next.

## Decision

1. **Every engine has vectors in `vectors/<component>/`.** A vector is one
   JSON file with `component`, `case`, `input` and `expect`, as
   [`vectors/README.md`](../../vectors/README.md) defines.

2. **Every implementation runs the same files.** No implementation keeps a
   private copy, a translation or a subset. What a language does not
   carry is marked where the vectors are, by a `CRATE-ONLY.md` or a
   `PASSED-OVER-BY-<carrier>.md` that `lunarlight-arch`'s table names,
   and never by a list in a runner, which `vector_lists.py` refuses.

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

7. **Rust is the engine wherever a binding loads, and in PHP it is the
   only one.** A PHP application loads the extension, and a host that
   cannot load it is not served. In TypeScript, where the module carries a
   component (SPEC 2.3), the package hands its work to it, and the
   package's own TypeScript is the fallback for a host that cannot load
   it. The package asks which one answers: the module answers
   the versions of the components it carries from `versions()`, and a
   package hands its work only to a module that carries its component at
   the package's own version. A module of another version is not used, and
   the package answers itself.

8. **A test proves the hand-off.** In TypeScript, the two implementations
   give the same answers, so no answer shows which of them gave it, and a package whose
   hand-off is broken passes every vector with its own code. So the vectors
   run again through the binding, inside a count of every call into it. In
   TypeScript the module is handed over wrapped in that count and the
   package's own engine is replaced by one that throws: a case that leaves
   the count where it was fails, and in a third run, with a module that
   says another version, a case that calls into it fails.

9. **Every binding runs the vectors of what it carries.** The extension
   answers them in PHP, through its classes, with the library cargo built,
   and the module through `bindings/wasm/vectors.sh`, so a binding that
   hands a value over wrongly fails the case that value is in.

## Alternatives

**A pure-PHP twin beside the extension, for a host that cannot load it.**
Each engine would answer wherever PHP runs. It lost on cost and on the
hosts it served. A twin is a second codebase as large as the crate,
mutation-tested as hard. The hosts that need it are shared hosting, which
NightWorks does not serve, and NativePHP, whose desktops are not supported
and whose phones cannot be assumed to load an extension.

**Only the Rust engine in TypeScript, reached through the module.** There
would be one implementation and nothing to drift. It lost on a Worker that
will not pay for the module. In PHP it is what was taken.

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

**Generate the TypeScript from the Rust.** It lost because no generator
produces idiomatic, reviewable TypeScript from Rust, and code nobody can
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

**A TypeScript package's fallback is tested as hard as its hand-off.** On a
host with the binding the package's own code does not run, so only the
suite keeps it right: the run without the binding is held to the same vectors, coverage
and mutants as the run with it.

**The extension and `nightworksio/lunarlight` are released together,** and
Composer refuses an extension of another version. A TypeScript package
uses only a module of its own version, so a module left behind by an npm
update stops being used, silently and safely, until it is updated too.

**The waiver in decision 5 is trust.** A commit can claim its change cannot
alter an answer. The claim is in the history for a reviewer to read, which
is the most a script can ask for.

## Related

- [`vectors/README.md`](../../vectors/README.md): the format and how an implementation is found
- SPEC 1.1, SPEC 2.1, principle 7, and SPEC 2.3, which has the table of what each binding carries
- [ADR-0007](0007-rust-only-components-and-twins.md): which components reach PHP and TypeScript at all
