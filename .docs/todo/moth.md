# Lunarlight — TODO, P10: Moth (agent: per item)

Part of [TODO.md](../../TODO.md). What Moth is, its crates and their rules
are in [.docs/spec/moth.md](../spec/moth.md) and
[ADR-0012](../adr/0012-moth-a-framework-above-the-kit.md). The boxes are
ranked with the feature boxes by who can adopt them (TODO.md's order); the
first application is a forge bot that runs natively, on Workers and on
Spin.

## What an application on it needs

- [ ] **P10.102 A host of the application's own over Fetch or `wasi:http`.**
      (S) Which part of `moth-workers` and `moth-spin` an application needs to
      serve itself on such a runtime, with no host crate for one. The owner's
      choice: one shared module of the core, P10.103, and what the hosts of a
      runtime do alike in a shared host crate below them, so that none names
      another. On Fetch that is `moth-fetch-handler`: the application started
      once for an isolate or a process, a `Request` read into it, its answer
      written back, the host's own answer and its lines, which `moth-fetch`
      and `moth-workers` are each written over, and its crate's documentation
      says how one's own host is. On `wasi:http` it is `moth-wasi-http`: a
      request of the incoming handler answered by the application, its answer
      sent and finished, and the work after it done before the handler
      returns, which `moth-wasi` and `moth-spin` are each written over.
- [ ] **P10.103 A request and an answer as plain values.** (M) `moth`'s
      `handover`: `Received`, `TrustedHeaders`, which believe no header until
      one is named, and `Sent`, which announces no length where it sends no
      body. `moth-workers`, `moth-spin` and `moth-lambda` are written over it.
      A guide's page has a host of one's own whole, which the core's tests ask
      the hosts' suite. It adds no host crate and no dependency.
- [ ] **P10.104 One module for every runtime of Fetch.** (L) `moth-fetch`
      serves an application on Workers, Deno, Node and Bun from one wasm
      module that imports nothing of any runtime's. Every port is handed in
      from JavaScript: `fetch`, `secret(name)`, `vars`, `sql(kind)`,
      `kv(kind)`, `ai`, `streams`, and a socket opener, `connect`, as the
      kit's socket port takes one. Each request is handed `waitUntil`, a
      function of a promise (a Worker's `ctx.waitUntil`, elsewhere one that
      catches and logs), which each answer's work after it goes to. An
      answer may carry a `Wake`, a job and an instant, handed to `wake` or,
      where none is, run within `waitUntil`. The host names each job with
      its period and runs one by its name, which Node and Deno call by a
      timer; a Worker's cron of one job is P10.100. `limits()` reads the
      body limit, the connections, the read time and the hold time.
      It stands on `moth-fetch-handler`, P10.102, as `moth-workers` does,
      and neither names the other; `node.js` serves it in Node. The shared
      suite runs it in Node and inside workerd.
- [ ] **P10.105 A plain `wasi:http` host.** (M) `moth-wasi`: a component of
      `wasi:http`'s proxy world that imports its incoming handler, its
      outgoing handler, `wasi:cli`'s environment and `wasi:filesystem`'s
      preopened directories, where a configuration and its files are read,
      and nothing of Spin's: no database, key-value store or cron, and no
      scheduled entry. The answer is sent and its body finished, and then the
      application's work after it is done before the handler returns. A body
      is read to the limit and one byte more, `400` where it cannot be read,
      and a request with no `Host` gains one of its authority. It passes the
      hosts' suite as `wasmtime serve` serves it, with `clients: false`. What
      it shares with `moth-spin` is `moth-wasi-http`, a shared host crate below
      both, so that no host names another, and its outbound HTTP is
      `egress-wasi`'s, which has nothing of Spin's.
- [ ] **P10.106 A native process fires a job an answer wakes.** (S)
      `moth-hyper` takes the `Wake` off an answer, and of a job that
      answers one, and runs its job at its instant by the one task that
      fires the job's schedule or moment. `Host` holds it in the ledger, so
      a shutdown waits for none and the next process runs it; `Server`
      names what a stop loses.

## Adoption

- [ ] **P10.25 The first application.** (M, `lunarlight-adopter`) A draft
      pull request that runs the forge bot on Moth on its three hosts,
      and what it found routed here as boxes.
      Decided (2026-12-14): it starts once P10.9, P10.14, P10.16,
      P10.21 and P10.23 are built, so the application is written once
      against the framework as it is.
