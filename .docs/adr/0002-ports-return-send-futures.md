# ADR-0002: Ports return `Send` futures, with no `async-trait` and a `Dyn` wrapper per port

**Status:** Accepted
**Date:** 2026-12-04

## Context

A port is a trait a component reaches the outside world through: `Http`,
`Secrets`, `Clock`, `Timer`, `Random`, `Seen`. Most of them wait on
something, so their methods are asynchronous.

The components run on hosts that agree on very little. Herald's native
binary runs on tokio with many threads. A Cloudflare Worker has one thread
and no tokio. A Spin component has `wasi:http` and its own executor. A
component that names a runtime runs on that runtime only, and a core crate
must build for `wasm32-unknown-unknown` and `wasm32-wasip2`
([ADR-0001](0001-independent-components-in-layers.md)).

Herald and Lemonfiber solved this differently. Lemonfiber's ports use
`async-trait`. Herald's are plain traits whose methods return
`impl Future + Send`, with an object-safe wrapper generated beside each
(`herald-ports::erased`). Lunarlight has to pick one, because a port
written both ways is two ports.

## Decision

1. **A port is a plain trait, and each asynchronous method returns
   `impl Future<Output = …> + Send`.** There is no `async-trait`, and no
   `async fn` in a port's trait, because `async fn` in a trait cannot
   promise `Send`.

2. **No core crate depends on a runtime.** A port never names `tokio`, a
   spawn, a channel or a timer type. Waiting is itself a port, `Timer`.

3. **Each port has an object-safe `Dyn…` wrapper,** generated beside it, for
   the caller that needs `Box<dyn …>`: a list of checks, a client chosen at
   run time. The wrapper boxes the future. The trait itself never does.

4. **A single-threaded host says so at its own edge.** A Worker's futures
   are not `Send`. The adapter for that host wraps them, as Herald's wasm
   driver does, and the claim that this is sound is made once, in the
   adapter, where it is true.

## Alternatives

**`async-trait`.** It is the familiar choice and Lemonfiber uses it. It lost
because it boxes every future on every call, including for callers that
never need a trait object, and because it is a macro on every port and
every implementation that hides the real signature. Rust now expresses this
without the macro.

**`async fn` in traits, as the language has it.** It is the simplest to
write. It lost because the future such a method returns is not known to be
`Send`, so a tokio application could not spawn anything that uses a port.
Writing the return type out is the only way to promise it.

**Futures that are not `Send`, so Workers need no wrapper.** It lost because
it moves the cost from one adapter to every native user: Herald's server
spawns its work across threads, and could then use no port at all.

**A runtime of Lunarlight's own, or a trait over runtimes.** It lost because
"no component decides how your application is shaped" is the product
(SPEC 1.1). A runtime trait is a framework by another name.

## Consequences

**A port's signature is longer to read** than an `async fn`. Its
implementations are usually an `async` block, so the cost is in the trait
alone.

**The same port serves tokio, Workers and Spin,** with nothing boxed unless
the caller asks for a trait object.

**`lunarlight-arch` holds decision 2,** by refusing any core crate that
reaches `tokio`, `async-std`, `async-trait`, `reqwest` or `hyper`, and CI
builds every core crate for both wasm32 targets.

**Lemonfiber's ports change shape when it adopts a component.** That is
part of its adoption work (TODO P5.3), not a cost hidden here.

## Related

- [ADR-0001](0001-independent-components-in-layers.md): which crates are core and which are runtime adapters
- SPEC 2.1, principles 2 and 3
