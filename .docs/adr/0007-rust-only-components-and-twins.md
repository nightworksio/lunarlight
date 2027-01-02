# ADR-0007: A component reaches PHP and TypeScript only where an application in that language needs its answer

**Status:** Accepted
**Date:** 2026-12-06

## Context

[ADR-0003](0003-one-answer-in-three-languages.md) holds every
implementation of a component to the same vectors. It does not say which
components reach another language.

A TypeScript twin is a second
codebase, and the extension's classes are glue to keep, each tested and
mutation-tested as hard as the crate, so "every component in every
language" would multiply the work for components nobody calls from PHP or
TypeScript.

The components differ in who calls them. A webhook is verified inside the
PHP or TypeScript application that receives it. A source file is read for
its facts by a tool, and the tools are Rust.

## Decision

1. **A component reaches PHP, through the extension, and has a TypeScript
   twin, where an application in that language needs its answer while it
   runs.** That is the engines an application calls
   (`redact`, `webhook`, `statement`, `messageformat`), `locale`, the
   requests and sessions it holds with other services (`oauth`, `mail`,
   `gateway`, `forge`, `activitypub`), the values those are written with
   (`secret`, `clock`, `shown`, `backoff`, `problem`, `json`, `http`,
   `codegen`, `schedule`, `crypto` and its adapter), the text an
   application reads where it runs (`yaml`, `sse`, `config`), and the
   formats that cross between languages (`cassette`, `doctor`). `glob` and
   `codeowners` are PHP's alone: a PHP application asks who owns the paths
   a change touches, as the forge asks it, and no TypeScript application
   asks it.

2. **A component is Rust only where its callers are Rust tools, or where
   the other language has its own.** `facts` and `markdown` serve tools
   that read and change files. `lines` and `xml` are what those tools read
   with, and PHP and TypeScript have readers of XML of their own. `xml`'s
   reader of HTML reaches TypeScript, as the reader `jsonld`'s package
   finds a page's blocks with. `json`
   reaches them because a reply from another service is read alike in
   every language, and TypeScript edits a file in place as Rust does, so
   that an editor's buffer and a tool agree on every byte; the canonical
   form stays Rust's.
   `feed`, `aws`, `signature`, `hls`, `oci`, `sigstore` and `tuf` have
   callers in Rust alone, and so have `exposition` and `promql`: what scrapes metrics
   and answers questions about them is a server, and an application in
   another language writes its own through `trace` and asks over HTTP.
   `contract` is Rust only too: what compares an API's documents and
   writes its clients is a tool of the build, and the clients it writes
   are each language's own.
   `version` and `ci` have a part with callers in TypeScript too,
   and their packages carry that part alone: `version` a dependency bot's
   titles, the patterns a configuration writes for them and its messages,
   and `ci` the run's ID token, which a job in any language asks for. The
   ports and the edges (`rand`, `port`,
   `egress`, `pace`, `store`, `files`) are shapes of a Rust program, not
   answers; `clock` reaches them only as the clock an application reads,
   and `http` only as the values it reads and checks.

3. **In PHP the extension is the component, and a TypeScript twin that has
   an engine in Rust hands its work to it** through the module, where the
   module carries the component. The extension carries `redact`,
   `webhook`, `statement`, `messageformat` and `locale`, and a component of
   decision 1 it does not carry has no PHP. The module carries `redact`,
   `webhook` and `statement`, and `token`, `session` and `webauthn` for
   sign-in on Workers (ADR-0015): in TypeScript `messageformat` and
   `locale` are small and fast on their own, and crossing into the module
   would cost more than the work. Every other twin is small in TypeScript, reads
   text where the application is, or spends its time waiting on a
   network, so it is TypeScript alone. SPEC 2.3 has the table.

4. **A Rust-only component still has vectors,** in `vectors/<component>/`,
   wherever its answers are data. They hold the answers the extension or a
   twin would give, so either starts from them. `xml`'s are of HTML: what
   `HtmlEscape` writes, and what a page says read as HTML. `re2`'s are what
   Go matches by an expression, and not the Rust expression it is written as.

5. **What takes a Rust-only component to another language is a caller.**
   When an application in PHP or TypeScript needs the answer at run time,
   the component reaches that language, through the extension or a twin,
   and gets its row in SPEC 2.3.

## Alternatives

**Every component in every language.** It would make the three languages
symmetric. It lost on cost: `facts` alone stands on three parsers that
have no TypeScript counterpart, and in PHP each component carried is glue
and tests to keep, for answers no PHP application asks for.

**Twins only through the bindings, with no code of their own.** Every
component would then reach PHP and TypeScript at the price of glue. It is
what PHP takes. It lost in TypeScript on size: a Worker would carry a
parser of Markdown to read a language tag.

**Decide per request, with no rule.** It lost because the question comes
back with every new component, and the answer should not depend on who
asks.

## Consequences

**A Rust-only component is written as if it had twins:** its errors are
kinds a vector can name, and its vectors are data another language can
read.

**A tool in PHP or TypeScript that needs a Rust-only component** makes the
case for the extension to carry it or for a twin, or calls a Rust binary.

## Related

- [ADR-0003](0003-one-answer-in-three-languages.md): what a twin is held to
- SPEC 2.2, where each component says which it is, and SPEC 2.3
