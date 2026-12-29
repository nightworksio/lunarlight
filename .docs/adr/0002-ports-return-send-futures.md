# ADR-0002: Ports return `Send` futures, with no `async-trait` and a `Dyn` wrapper per port

**Status:** Accepted
**Date:** 2026-12-04

## Context

A port is a trait a component reaches the outside world through: `Http`,
`Secrets`, `Clock`, `Timer`, `Random`, `Seen`. Most of them wait on
something, so their methods are asynchronous.

The components run on hosts that agree on very little. A native server
runs on tokio with many threads. A Cloudflare Worker has one thread
and no tokio. A Spin component has `wasi:http` and its own executor. A
component that names a runtime runs on that runtime only, and a core crate
must build for `wasm32-unknown-unknown` and `wasm32-wasip2`
([ADR-0001](0001-independent-components-in-layers.md)).

There are two common answers. One is `async-trait`. The other is plain traits
whose methods return `impl Future + Send`, with an object-safe wrapper beside
each. Lunarlight has to pick one, because a port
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
   `lunarlight-port` writes it: its `port!` macro takes the trait and writes
   the twin, the twin's two `dyn` impls and the forwards, so no port can
   leave one out. It is a declarative macro in a crate with no
   dependencies, so it builds wherever the port does.

4. **A port is a service or a connection, and `port!` writes both.** A
   service (`Http`, `Clock`, a store) is shared by many tasks at once: it
   is `Sync`, its methods take `&self`, and it is forwarded for `&`, `Box`
   and `Arc`. A connection (a stream, a WebSocket) is one conversation that
   one task holds and moves between threads: it is `Send`, its waiting
   methods take `&mut self`, because a read and a write each change it, and
   it is forwarded for `&mut` and `Box` alone. A service hands out a
   connection boxed as its twin, `Box<dyn Dyn…>`, so neither form needs an
   associated type.

5. **A single-threaded host says so at its own edge.** A Worker's futures
   are not `Send`. The adapter for that host wraps them, and the claim that this is sound is made once, in the
   adapter, where it is true.

## Alternatives

**`async-trait`.** It is the familiar choice. It lost
because it boxes every future on every call, including for callers that
never need a trait object, and because it is a macro on every port and
every implementation that hides the real signature. Rust expresses this
without the macro.

**A connection written as a service, with a lock inside it.** Every
method would take `&self`, so one form would do. It lost because a
connection is never read by two tasks at once, so the lock would be paid
on every read for nothing, and a reader that is cancelled would hold it
while its future is dropped.

**`async fn` in traits, as the language has it.** It is the simplest to
write. It lost because the future such a method returns is not known to be
`Send`, so a tokio application could not spawn anything that uses a port.
Writing the return type out is the only way to promise it.

**Futures that are not `Send`, so Workers need no wrapper.** It lost because
it moves the cost from one adapter to every native user: a server that
spawns its work across threads could then use no port at all.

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
reaches one of the thirteen crates of ADR-0001's decision 5, `tokio`,
`async-trait`, `reqwest` and `hyper` among them, and CI builds every core
crate for both wasm32 targets.

**A project whose ports use `async-trait` changes their shape when it adopts a
component.** That is part of its adoption work, not a cost hidden here.

## Related

- [ADR-0001](0001-independent-components-in-layers.md): which crates are core and which are runtime adapters
- SPEC 2.1, principles 2 and 3
