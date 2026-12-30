# Lunarlight — TODO, P10: Moth (agent: per item)

Part of [TODO.md](../../TODO.md). What Moth is, its crates and their rules
are in [.docs/spec/moth.md](../spec/moth.md) and
[ADR-0012](../adr/0012-moth-a-framework-above-the-kit.md). The boxes are
ranked with the feature boxes by who can adopt them (TODO.md's order); the
first application is a forge bot that runs natively, on Workers and on
Spin. Before P10.2: P9.94. Before P10.24: P9.74 and P9.93. Before P10.14:
P9.96 and P9.100. Before P10.18: P9.97.

## Skeleton

- [x] **P10.1 Moth's place in the architecture.** (M, `lunarlight-architect`)
      `lunarlight-arch`'s table holds Moth's rows: `moth`, each feature
      crate and each host crate, with the outside crates each may use; a
      rule fails a crate of the kit that names one of Moth's, a core or
      feature crate that reaches a runtime or does not build for both
      wasm32 targets, and an outside crate a row leaves out. SPEC 2.2's
      diagram gains Moth's line, and SPEC 3 its crates. Empty crates, the
      CI jobs for them, and their changelog scopes.

## The core

- [x] **P10.2 The router and the context.** (L) `moth`: routes over `http`
      crate types with `http`'s templates, an application's `Context`, its
      extractors, and `App`'s builders; the error of each refusal its own
      kind.
- [x] **P10.3 The pipeline.** (M) Problems through `problem`, request ids,
      every log line through `redact`, a body limit; each on by default and
      taken out by name.

- [x] **P10.26 Groups and middleware.** (M) `App::group`: routes under a
      shared prefix, guards, rate limits counted by each route's
      template, and middleware, nestable, the table flat; and
      `App::before`, middleware of the application's own, asked after
      every guard and admission, which may answer in the handler's
      place, with `before_fn` for a function.

## Hosts

- [x] **P10.4 `moth-tokio`.** (M) A native process over `hyper`, with
      `egress-reqwest` and `egress-tokio`, `store-postgres` and
      `store-sqlite`, and a timer for scheduled jobs.
- [x] **P10.5 `moth-workers`.** (M) Workers over `worker`, with
      `egress-workers`, `store-d1` and `store-durable-object`, cron
      triggers, Workers Queues and connections held in a Durable Object.
- [x] **P10.6 `moth-spin`.** (M) Spin over `wasip2` and `wit-bindgen`, as
      the kit's Spin adapters, with `egress-wasi`, `store-spin`, Spin's
      SQLite and its cron trigger.
- [x] **P10.7 `moth-fastly`.** (M) Fastly Compute over `fastly`, with
      `store-fastly-kv`: `lunarlight-moth-fastly` takes `fastly`, so it is a
      workspace of its own under `standalone/`, as `store-fastly-kv` is.
- [x] **P10.8 `moth-lambda`.** (M) AWS Lambda over the kit's
      `aws-lambda` runtime, with `store-dynamodb`, SQS and EventBridge
      rules. The owner's choice: the kit's own runtime, not AWS's
      `lambda_runtime`.
- [x] **P10.9 The test host and host conformance.** (L) A host in the
      test's process over `testkit`'s fakes and `cassette`'s recordings,
      and one suite CI runs against every real host: natively, in
      `workerd`, in Spin, and in Fastly's and Lambda's local runtimes.

## Entry points

- [x] **P10.10 Scheduled jobs.** (S) A `schedule` and a handler, mapped by
      each host to its trigger.
- [x] **P10.11 Queues.** (M) `moth-queue`: a typed queue, its retries by
      `backoff` and `pace`, and a message set aside after its last try;
      Workers Queues, SQS, and a table natively and on Spin.
- [x] **P10.12 Inbound webhooks.** (S) A route verified by `webhook`'s
      scheme before its handler runs.
- [x] **P10.13 Commands.** (M) `moth-cli`: the application as a
      command-line program, over `clap`.

## The pipeline's parts

- [x] **P10.14 Guards.** (M) CORS, the Origin and DNS-rebinding guard, and
      the inbound rate limit of P9.96, on every host by P9.100. Whether a
      limit lets a request through when its store fails is set per limit
      in the app (the owner, 2026-12-14): closed for one that guards a
      sign-in, open for one that is a courtesy; store stays neutral.
- [x] **P10.15 Auth.** (L) `moth-auth`: bearer tokens by `token`, OAuth
      and OpenID Connect sign-in by `oauth` and `webhook`'s ID tokens,
      passkeys by `webauthn`, and cookie sessions with a CSRF check.
      `Bearers` and `Sessions` are admitted by `App::admitting` alike on
      every host, and each host's suite serves doctor's report behind a
      bearer token. Decided with the
      owner on 2026-12-15: a `Bearer` or `Session` guard on an app that
      wired no admission answers 500 and logs why, since it is the app's
      setup fault.
- [x] **P10.16 Streams and connections.** (M) Server-sent events through
      `sse`, and WebSockets through `socket`, on each host that holds a
      connection.

## Data

- [x] **P10.17 The store per host.** (S) Each host gives the `store` port
      its backend.
- [x] **P10.18 SQL and migrations.** (L) `moth-sql`: hand-written SQL with
      typed parameters over postgres, sqlite, D1 and Spin's SQLite, and
      versioned migrations run by a command or at start.
- [x] **P10.30 Rows, pages and factories.** (M) `moth-sql`: a row read
      into a struct by the names of its columns, with no macro and a
      trait a derive can write; pages by number and by a signed cursor,
      each answered as JSON a contract describes; factories that make
      and insert a test's rows from a seeded source; and a guide from
      an ORM's habits to SQL. The owner's choice (2026-12-22): hand
      SQL stays, with no query builder and no models. The derive is a
      crate of its own (P10.35).
- [x] **P10.31 Sign-in by a password.** (M) `moth-auth`: `Passwords`
      over the application's own accounts: an account asked for, signed
      in to with each guess counted against its address, a password
      changed, a reset and a verification by a link whose token is kept
      as its hash, lasts for a time and is taken once, the account's
      sessions ended by a reset and a change, and a port the
      application sends through, with one that records for a test. A
      mailer is a part of its own, P10.38.
- [x] **P10.32 Policies.** (S) `moth-auth`: a `Policy` of who may do
      what to which thing, an `Allowed` argument a handler asks it by,
      a thing denied answered `403` and a thing hidden `404` as one
      that is not there, and a rule a test asks with no host.
- [x] **P10.19 Workflows.** (L) `moth-workflow`: steps that survive a
      restart, over the store's lease (P9.97) and over Cloudflare's
      Workflows.
- [x] **P10.20 Files.** (S) The `files` port per host: a directory, R2 and
      S3.

## Observing

- [x] **P10.21 Health and `doctor`.** (S) Liveness, readiness and
      `doctor`'s report, behind an auth guard.
- [x] **P10.22 Tracing.** (M) `moth-otel`: spans over OTLP, each attribute
      through `redact`.
- [x] **P10.23 Metrics and an audit log.** (M) Counters and histograms as
      Prometheus text and through Analytics Engine, and who did what to
      what, kept in the store.

## The contract

- [x] **P10.24 The contract and its clients.** (L) `moth-contract`: the
      routes' types as a contract in `schema`'s subset (P9.74), OpenAPI
      3.1, a diff that fails a breaking change, and clients in Rust,
      TypeScript, PHP and Python by `codegen`'s emitters (P9.93).
- [x] **P10.27 A checked body.** (M) `Valid<T>` in `moth-contract`: a
      body held to its type's schema, answered `422` with one problem
      whose `errors` names every place it is off and whose `errors_cut`
      says whether there are more; `Operation::checked` describes it,
      OpenAPI and `diff` take it, and each client reads it. A feature
      crate's refusal carries members of its problem document.
- [x] **P10.28 Forms, uploads, redirects and files.** (M) `Form<T>` over
      `http`'s form reader and `Multipart` over its reader of
      `multipart/form-data` (RFC 7578), bounded and with vectors, a fuzz
      target and the PHP and TypeScript twins; a `Redirect` that leads to
      a path of the application's own or to a listed origin alone; and a
      `File` with its type, its name as RFC 8187 writes it, `nosniff`,
      its `ETag` and `Last-Modified`, the conditions of RFC 9110 a
      request asks of them, and one range through `http`'s `range`.
- [x] **P10.38 Mail.** (M) `moth-mail`: a `Mailer` of a sender, the
      domain its messages' ids are written at and a transport, an SMTP
      server over the host's dialer or providers' HTTP APIs over its
      HTTP client asked in turn; a mail the application composed, each
      address one mailbox and the whole held to a bound; and, behind
      its `auth` feature, `moth-auth`'s `Sender`, each notice written
      from the application's wording with the link escaped in its HTML
      part and a sign-in link's mail sent as it is. A notice with no
      wording is refused as the mailer is made, and an error names
      neither an address nor a link.
- [x] **P10.39 What every host answers alike.** (M) In `moth`: a body
      its host could not read whole is a refusal of the application's,
      `late` (408) or `broken` (400), given an `Unread` through
      `App::answer_unread`, after the guards and before the rate limits;
      `App::refusals`, the application's own writing of a refusal, which
      cannot lose the `Allow`, the `Retry-After`, a challenge, the CORS
      or the request's id, and whose kind is logged at its own level
      whatever answers it; and `App::fallback`, one handler of each path
      no route matches, held by the guards, limits, admissions and
      middleware a route is, its path no metric's label, a path routed
      for other methods still `405`, with the request whole as an
      extractor.
      The native host, Workers, Spin and Fastly each hand a broken body
      to the application, vectors under `hosts/fallback/` and
      `hosts/refusals/` hold every host, and the program's `routes` lists
      the fallback last. The native host alone waits a bounded time for a
      body, so it alone says `late`.
- [x] **P10.40 A native server that stands alone and is bounded.** (M) In
      `moth-tokio`: `Connections`, each number with a default: 512
      connections at a time, the next one waiting; 256 streams and
      WebSockets among them, one more answered `Unserved::Crowded`; a
      time for a head, a body, a write that stalls and a connection's
      life, which a stream outlives; and a short rest after a failed
      accept.
      `Protocols`, HTTP/1.1 alone unless HTTP/2 is named; `Server`, which
      serves with no database and refuses an application that consumes a
      queue; and the `host` feature, on by default, without which no
      database and no client is compiled.
- [x] **P10.29 A test's requests and answers.** (S) On `TestHost`, a
      request written part by part, with a query, headers, a body of
      JSON, of a form's fields or of a form's parts; an answer held to
      its status, a header, its JSON at a pointer, a problem's type and
      members, a `422`'s `errors`, a redirect's place and a file; and a
      request made as an `Actor`, which `moth-auth` gives as a session
      behind its `testing` feature.
- [x] **P10.35 Derives.** (M) `moth-derive`, one optional crate that no
      crate of Moth names: `Named` from a struct's fields, with a column
      of another name and an optional one, and `Typed` with the keywords
      a schema of plain fields holds by hand. Each writes the `impl`
      written by hand against public API, which stays the documented
      form, and refuses what it cannot write at the place that is off.
      The owner's choice: one crate for both, and no core crate depends
      on it.
- [x] **P10.36 A checked body's formats.** (S) `Valid<T>` in
      `moth-contract` holds a body to each `format` its schema names
      that `schema` asserts: a string not of it is a place of the
      reason `format` in the `422`. The owner's choice: `Valid`
      enforces formats.
- [x] **P10.37 A declared schema's formats are known ones.** (S)
      `moth-contract` refuses a type an application declares whose
      schema names a `format` it does not know for a value of its type:
      `Kind::Format`, with an `Unknown` of the type, the pointer, the
      name and the nearest known one. A string's are `schema`'s
      `FORMATS`, a whole number's `codegen`'s `WIDTHS`, the one list a
      generator reads too, and a number's `float` and `double`.
      `Valid` answers `500` for such a type, and a document read keeps
      what it names. The owner's choice: an unknown format is refused.

## A first project

- [x] **P10.33 A starter.** (M) `moth-cli`'s `moth new NAME [--host
      HOST]`: a small, complete project written through the files port
      into a directory of its own, for the tokio host: a group of routes
      behind a middleware, a checked body, a table with its migration
      and its row, a test over `TestHost` and its released contract. Its
      name is held to a crate's and to a directory's on every platform,
      a directory that holds something is left as it is, and the project
      is built and run as the tokio host's test `tests/starter`.
- [x] **P10.34 A tutorial.** (S) `.docs/moth/tutorial.md`: from `moth
      new` to a deployed endpoint, each block a run of lines of the
      project `new` writes, which `docs.py` and a test of it hold.

## What an application on it still needed

- [x] **P10.97 Sign-in with no store that is current.** (L)
      `IrrevocableSessions` and `ReplayableProvider` in `signin`: a session
      and a sign-in at a provider, a device's among them, sealed in the
      browser's cookie under `CookieKeys`, and `AppAuth::irrevocable_sessions`
      in `moth-auth` for the same extractors. Each is bound to its cookie and
      its provider, ends by its own time, opens under a key before the one it
      is replaced by, and is refused `overfull` past what a browser keeps.
      What is lost without a store is in each type's name and on the sign-in
      page. The owner's choice: such a sign-in is built, and not refused.
- [x] **P10.98 The hosts' suite asked from another repository.** (S)
      `conformance::SUITE` is the path of the script that asks a host the
      cases, `clients: false` says a host is told no client's address, and
      `hosts/unaddressed/` holds what such a host answers. The test host
      answers every other case with and without an address.
- [x] **P10.99 A future that yields on Compute.** (S) `moth`'s `run` runs a
      future to its answer on a host with no executor, for Spin and Fastly
      alike: the start, the answer, a body's pieces, the work after an answer
      and a queue's consumers go on where they wake themselves. Work after an
      answer that is cut leaves a line in the log on both.
- [ ] **P10.100 A cron trigger that fires one job.** (S) `Worker::cron` names
      the job a trigger fires by the text its deployment writes, and the
      trigger of the rest passes that job over.
- [x] **P10.101 A schedule of EventBridge Scheduler.** (S) `moth-lambda`
      fires a job by the event of the schedule of its name, as by a rule's.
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
      `moth-tokio` takes the `Wake` off an answer and runs its job at its
      instant on the runtime, as the Fetch hosts do within `waitUntil`, and
      a shutdown waits for it as for the work after an answer.

## Adoption

- [ ] **P10.25 The first application.** (M, `lunarlight-adopter`) A draft
      pull request that runs the forge bot on Moth on its three hosts,
      and what it found routed here as boxes.
      Decided (2026-12-14): it starts once P10.9, P10.14, P10.16,
      P10.21 and P10.23 are built, so the application is written once
      against the framework as it is.
