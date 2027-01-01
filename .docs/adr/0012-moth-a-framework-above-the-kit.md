# ADR-0012: Moth, a framework above the kit

**Status:** Accepted
**Date:** 2026-12-13

## Context

Lunarlight's components are taken one at a time, and none decides how an
application is shaped (SPEC 1.1). That is why a project can take one
without taking the rest, and it stays so.

The projects that build on Lunarlight still each write the same
application around the components: a router, the wiring of ports to the
adapters of the host they run on, the jobs a cron starts, the checks
before a webhook's handler, the problem every error answers as, the
contract their clients are generated from.

One of them runs the same
application natively, on Workers and on Spin, and writes that wiring
three times. A fix in one project's version reaches none of the others,
which is the problem SPEC 1.3 names for the components themselves.

A framework needs what the kit refuses: outside crates that are not on
ADR-0001's lists, runtimes, and decisions about an application's shape.

## Decision

1. **Moth is a framework above the kit, in this repository.** Its crates
   are `moth`, a feature crate per part an application may leave out, a
   host crate per host, a shared host crate below the hosts of one runtime
   where they do alike, and `moth-cli`, the tool that drives an
   application, beside the hosts, each published as a component is, as
   `lunarlight-` and its name: `lunarlight-moth`, `lunarlight-moth-sql`,
   `lunarlight-moth-tokio`. No crate of the kit names one of them, and
   `lunarlight-arch` holds it. Moth is optional: the kit is whole without
   it.

2. **One application, any host.** An application is declared once and runs
   natively, on Cloudflare Workers, on Spin, on Fastly Compute and on AWS
   Lambda. The core owns the router, over the `http` crate's types; a host
   only turns its request into one and a response back. A host that lacks
   a part an application asks for fails the build.

3. **The core keeps the kit's rules.** `moth` and its feature crates build
   for both wasm32 targets and name no runtime; only a host crate does.
   Handlers return `impl Future + Send`, as the kit's ports do
   (ADR-0002).

4. **An outside crate is named in a row.** Each crate's row in the
   architecture table lists the outside crates it may use, and the test
   fails any other.

5. **The application writes its wires.** Its `Context` holds its ports,
   built by each host; handlers take its parts by extractors, which the
   compiler checks. What it cannot check, a session no admission finds,
   the start refuses before a request is served. There is no container,
   and no procedural macro an application needs: builders, and declarative
   macros as `port!` is. The derives of `moth-derive` are optional, and
   each writes an `impl` that is written by hand against public API.

6. **The kit's bar, and conformance for vectors.** Moth is held to every
   rule of SPEC 4. In place of the vectors, one suite runs the same
   application against each real host in CI. A crate of Moth that speaks a
   wire protocol keeps shared vectors of it all the same, under
   `vectors/<component>/`, as a component does: what it reads and writes
   on the wire, such as a `traceparent` or the OTLP a set of spans is sent
   as, is the same answer whatever reads it, though no twin does.

7. **Rust only.** Moth has no extension classes and no TypeScript twin.

8. **An engine is a component, and a feature crate joins it.** What a
   part does without a request or an application is a component of the
   kit, which a program takes with no crate of Moth: a queue's tries, a
   migration's run, a workflow's steps, a mail's sending, a sign-in. A feature
   crate holds what names an application, a request or a handler, and
   nothing else.

   It re-exports none of its engine, so each type has one name and an
   application names both crates. No crate of Moth re-exports a component.
   A host is the one exception, for what it is built on: an adapter, a
   backend, or the host crate the hosts of its runtime share. An
   application on that host then names one crate for its host.

   A type that several engines share goes to the component below them that
   decides it: the failure of a piece of work, and whether it is tried
   again, is `pace`'s. Which crate holds what is in [Moth's
   engines](../spec/moth-engines.md).

   Sign-in is one component, `signin`, whose passwords, providers and
   passkeys are features a program leaves out. What each way of signing in
   speaks is a component of its own, usable alone: `crypto`'s `password`,
   `session`, `token`, `oauth`, `webhook` and `webauthn`.

   `signin` is what keeps them between two requests and ends together what
   one person holds: a password reset ends their sessions, their bearer
   tokens and their links, by one number kept for each person.

## Alternatives

- **The kit becomes the framework.** It would force a shape on every
  project that takes a single component, which is the one thing SPEC 1.1
  promises it does not do.
- **A repository of its own.** A clean split, but each change that needs
  the kit and the framework together would be two pushes and a release
  between them, and no architecture test could hold the line between them.
- **A native server framework over `axum`.** Faster to build, but it
  leaves Workers, Spin, Fastly and Lambda to each application, and the
  wiring for them is what the projects repeat.
- **`axum` everywhere.** `axum` and `tower` would become part of the core,
  and running them on Workers and Spin takes trimming the core would then
  carry.
- **Handlers that need not be `Send`.** Simpler on wasm, but each of the
  kit's ports would need a second form, and a native host would run one
  executor per core.
- **The engines in the feature crates.** One crate less for each, but a
  program with a queue and no Moth would build a router to have one, and
  a change to the framework would be a change to every engine.
- **The engines as features of `store` and `mail`.** `store` is the ports
  a backend implements, and each of its backends would build a queue and
  a workflow. `mail` is an engine with twins, which does no I/O of its
  own; what sends through a clock, a dialer and a client is an edge.
- **A crate for each way of signing in.** A program would take one way by
  its crate and not by a feature. But all of them begin a session, count
  tries and keep one-time records alike, and a reset ends what each has
  begun. The records, the cookies and that number would be public API
  between the crates, for a caller to misuse, and one refusal would be
  five. The features leave out as much.
- **A container that resolves services by type.** A missing service would
  be found while the application runs instead of when it builds.
- **Attribute macros, and derives an application needs.** Familiar, but
  each is a procedural macro crate that slows every build and hides code
  from an editor. So the two derives are one crate nothing names.

## Consequences

- Moth stands on components of the kit made for it: the `http` crate
  conversion (P9.94), the JSON Schema contract (P9.74), the code emitters
  (P9.93), the inbound rate limit (P9.96) and the store's lease (P9.97).
- An application names an engine's crate beside the feature crate that
  joins it, as `lunarlight-queue` beside `lunarlight-moth-queue`.
- SPEC 2.2's diagram has Moth's five lines, and `lunarlight-arch`'s table
  its rows, its outside-crate lists and its hosts' targets.
- CI runs the conformance suite against five hosts.
