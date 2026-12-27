# Lunarlight — TODO, P10: what Moth gains next (agent: per item)

Part of [TODO.md](../../TODO.md), after [the parts it has](moth.md).

Every part here follows one rule. It is explicit and typed, and works alone:
an engine is a component of the kit, and a thin crate joins it to Moth. It
follows an open standard where there is one. It holds no global state, finds
nothing by a name's convention, and wires nothing the application did not
write. What is missing is refused as the application starts.

## The rule kept by what is there

- [ ] **P10.41 The parts work without the framework.** (XL) The engines of the
      queue, SQL, the workflow, mail and sign-in are components of the kit,
      which name no crate of Moth: `queue`, `sql`, `workflow`, `mailer`,
      `signin` and `signin-mailer`, as
      [Moth's engines](../spec/moth-engines.md) says. `moth-queue`,
      `moth-sql`, `moth-workflow` and `moth-auth` join each to an application
      and hold nothing else. `lunarlight-arch` holds the line. What is left
      is a run of the whole gate over it.
- [x] **P10.42 Missing wiring is refused at the start.** (M) An application
      whose route takes what nothing gives it, a bearer token, a session, a
      verified webhook or a parameter its path does not name, does not start,
      and says which route and what is missing. No such fault is left to a
      request.
- [x] **P10.43 What an application keeps, its host runs.** (S) A host that
      cannot run the workflows or the queues an application keeps refuses to
      start it, by a kind, on every host.
- [x] **P10.44 A host takes no default in silence.** (S) `moth-spin` is handed
      what reads its settings, as the native host is, and a database that is
      not named is refused, or named by the application.
- [x] **P10.45 No state of the process, no open bag.** (M) `moth-contract`
      keeps each schema of an application with the route that reads it and
      not in a `static`. What a feature crate adds to an application is a
      typed part of it, in place of a map by type. The one start of an
      isolate that a platform forces says so.
- [x] **P10.46 A signed token in a standard form.** (M) `token` writes and
      reads JWT (RFC 7519) held to RFC 8725, which another library can
      check: one algorithm, the key's, which no token chooses; a type of its
      own for each purpose; an issuer and an audience checked where the
      application names them; and one text for each token, by whose hash it
      is spent.

## HTTP, safer and nearer to its standards

- [x] **P10.47 Security headers.** (S) Every answer carries a strict set by
      default: a Content-Security-Policy (CSP 3) with a nonce for each answer,
      `Strict-Transport-Security` (RFC 6797) over TLS, `nosniff`, a referrer
      policy and no framing. Each is changed by a typed builder, for a group
      too, and a part left out is left out by name.
- [x] **P10.48 The client behind a proxy.** (S) `Peer` is the client that
      `http`'s proxy reader finds in `Forwarded` (RFC 7239) or the header the
      application names, where the connection comes from a proxy it trusts.
      None is trusted by default. Limits, logs and the audit read it.
      `App::trusting` names them on every host, and a native process's
      environment does too.
- [x] **P10.49 HTTP caching.** (M) An answer says how long it is kept and by
      whom (RFC 9111), carries an entity tag made from its body or given, and
      a conditional request is answered `304` or `412` (RFC 9110). An answer
      to someone signed in is private unless it says otherwise.
- [x] **P10.50 Compressed answers.** (M) `gzip` writes as well as reads. A
      host that has no compression of its own compresses by `Accept-Encoding`
      (RFC 9110), above a size, never an answer that is compressed already,
      and never one that holds a secret beside what a client sent.
      `gzip` writes, whole or in pieces, and `http`'s `coding` chooses and
      writes `Vary` and the weak `ETag`. `moth`'s `Compression` packs what is
      sure to hold no client's secret, a handler says otherwise with
      `Packed`, and a host whose platform packs says `Runs::packs`.
- [x] **P10.51 Limits a client can see.** (S) A limited route names what is
      left and when it is whole again, in the `RateLimit` fields of the IETF
      draft, whose version is named in one place.
- [x] **P10.52 Large bodies as a stream.** (L) A handler reads a body, and
      answers with one, piece by piece, within bounds of size and time. A host
      that cannot says so as the application starts.
      `moth`'s `BodyStream` and `AnswerStream`, `Runs::streams` on every host
      but Lambda, and what reads a body whole says `Wiring::whole_body`.
- [x] **P10.53 A crash answered as a `500`.** (S) A panic in a handler is a
      problem document (RFC 9457) and a line in the log with the request's id
      on the native host, and shows nothing of itself. A wasm host, whose
      instance ends, says what it does.

## The contract

- [x] **P10.54 A route that is retired.** (S) A route is marked deprecated,
      with the day it goes and what follows it: `Deprecation` (RFC 9745),
      `Sunset` (RFC 8594), a `Link`, and `deprecated` in the document. The
      diff refuses a route taken out before its day.
- [x] **P10.55 Rules of the application's own.** (M) A rule over a checked
      value, or one that asks a store, answers in the same `422` beside the
      schema's faults, each by its JSON pointer. A rule is a value the route
      names, run in the order written.
- [x] **P10.56 OpenAPI 3.2.** (M) The document describes a stream's events by
      `itemSchema` and the webhooks an application sends. 3.1 stays what is
      written unless 3.2 is asked for, and both are read.

## Work in the background

- [x] **P10.57 A message in a standard envelope.** (M) A queue carries
      CloudEvents 1.0, with the W3C Trace Context, so another system reads it
      and a trace follows a request into its job. The reader and the writer
      are a component of the kit, `lunarlight-cloudevents`, in every
      language.
- [x] **P10.58 A message sent with its data.** (M) A message is a statement of
      the same transaction as the data it belongs to, where the queue is a
      table in that database; elsewhere a relay sends it from an outbox, once
      at least and in order.
- [x] **P10.59 Webhooks that go out.** (M) A subscriber's deliveries are
      signed by Standard Webhooks, retried with a growing wait, given up on by
      a rule, kept as a record without their secrets, and sent only to public
      addresses.
- [x] **P10.60 Commands for what failed.** (S) `moth-cli` lists the messages
      set aside with why, sends one or all again, and lets one go.
- [x] **P10.61 One event, several receivers.** (M) An event goes to each
      receiver the application lists in one place, each retried alone. None is
      discovered.

## Accounts and access

- [x] **P10.62 A second factor.** (M) A sign-in is confirmed by a code of an
      authenticator app (RFC 6238), used once, or by a recovery code, kept as
      a hash and used once. Tries are limited by account, the secret is sealed
      at rest, and a half sign-in opens nothing but that step.
- [x] **P10.63 Access keys people make.** (M) A key has a name, scopes, an
      expiry and a last use, is shown once, listed and revoked, and kept as a
      hash. A route names the scope it asks, and one that is missing is
      `insufficient_scope` (RFC 6750).
- [x] **P10.71 A notice sent once the answer is.** (M) `Passwords` and
      `MagicLinks` take an `Outbox` alone, a bounded list in memory over what
      sends a notice, so that no answer waits for a mail and says by its time
      whether an address has an account. The host sends it after the answer
      and within its grace, one that is lost is told by its kind and why, and
      a full outbox answers a known address as an unknown one.
- [x] **P10.64 Tokens of a company's sign-in server.** (M) An API takes the
      access tokens of an issuer it names: JWTs by RFC 9068, or opaque ones
      asked after by RFC 7662. It names its issuers by RFC 9728.
      `oauth` has `AccessTokens`, `Introspector`, `ProtectedResource` and
      `BearerChallenge`, in Rust and TypeScript. An issuer that does not
      write its tokens by RFC 9068 is named with its `TokenForm`; `vendors`
      has those of Keycloak, Microsoft Entra ID, Auth0 and Okta, none of
      which takes an ID token.
      `moth-auth`'s `AppAuth::access_tokens` admits them and serves the
      metadata, and a route takes an `AccessToken` that names its scopes, a
      refusal answered with the challenge. `moth-mcp`'s tools are guarded by
      it. A token bound by DPoP (RFC 9449) is refused.
- [x] **P10.65 Tools for assistants.** (M) `mcp`'s server is mounted at a
      route, behind the `Origin` guard and the tokens of P10.64, each tool a
      typed function the application lists.

## Data, files and people

- [x] **P10.66 A cache.** (M) A component of its own over `store`: a value
      kept for a time, worked out once however many ask, and served stale
      while it is worked out again, as RFC 5861 means it. A key names whom a
      value is for where it is not for everyone.
- [x] **P10.67 Uploads straight to storage.** (M) The files port signs a link
      by which a client puts or gets one object for a time, held to a size, a
      media type and a checksum. A directory of the host answers by a signed
      route.
      The kit's half is `files`' three ports, `files-s3`'s `S3Links` and
      `R2Links`, the `Grants` a signed route checks, and `StagedFiles`, a file
      written in pieces. Moth's is `moth-files`, the route that serves a
      directory by its grants.
- [ ] **P10.68 The reader's language.** (M) `moth-locale` finds a request's
      language in its path, a cookie or `Accept-Language`, by RFC 4647 among
      those an application has, and hands it to a handler as a value. Pages,
      mails and each refusal and problem are told in it, by `catalog`'s
      `Catalogs` over `messageformat`.
- [ ] **P10.95 The reader's language where no request is.** (M) A notice of
      sign-in is sent once its request was answered. It carries the language
      the application keeps of whoever it is for, and a
      link the request's where none is kept, by `Outbox::read_in`. None is
      guessed from an address. `signin-mailer` and
      a link's mail have a wording for each. The refusals of `signin`,
      `moth-contract` and `moth-files` are messages.

## An app in the browser

- [x] **P10.80 A built single-page app is served.** (M) Its files are handed
      over as bytes. One whose name holds its content's hash is kept for a
      year, and the page is asked for again each time. Brotli and gzip are
      made beforehand and chosen by `Accept-Encoding`. A path the app does
      not name, and a file that is not there, is a `404` and never the page.
      The page's policy is made of the page: its own files, its own inline
      scripts by their hashes, its own WebAssembly, and nothing else.
      `spa` is the engine, which knows no Moth, and `moth-spa` joins it: a
      route for each file and path, so one that hides another is refused as
      the application is built.
- [x] **P10.81 A browser asks its application.** (M) `client` sends and reads
      an application's own types over the `Http` port, and `egress-fetch`
      gives that port over a page's `fetch`. A `Problem` (RFC 9457) is read
      back, a session that ended is told from a refusal, a failure and being
      offline, and a caller names the statuses it reads beside success. A
      question is given up as its page is left, as a newer one is asked, and
      by a time limit. `moth-contract` describes such a status, and its
      written clients read it alike.
- [x] **P10.82 From a crate to the files that are served.** (M) `bundle`, a
      native tool, makes a crate for the browser into files: `wasm-bindgen`
      and `wasm-opt` at pinned versions held to their hashes, each file named
      by its hash, the page written with those names, the encodings, and the
      list `spa` reads. The same input is the same bytes, a module past the
      caller's budget fails, and a failure names its step.

## On every host

- [x] **P10.83 A queue without a database.** (M) `Backlog` is what a host
      polls, and `queue_conformance` holds each to the same promises: the
      table, `KvQueue` in a key-value store, and `MemoryQueue`, which says
      that a stop loses what it holds. A store that does not promise one
      winner is refused, or taken by a name that says what that means. A
      native process, Spin, Workers and Fastly each poll one.
- [x] **P10.84 Jobs at a fixed interval.** (S) `schedule`'s `Interval` is an
      instant every so many minutes, counted from the Unix epoch, so that a
      restart moves none and two processes name the same ones, in Rust, PHP
      and TypeScript. `App::schedule` takes it beside a cron schedule, on
      every host with a timer. What each host does with a run that outlasts
      its interval, with a sleep and with two processes is stated and tested.
- [x] **P10.93 A Durable Object's alarm, and calls to it.** (M) An object's
      one alarm is set, moved, read and cleared, and its work is done at
      least once: again as Cloudflare retries it, after a wait the failure
      names, or never. A Worker's call to an object and its reply are typed
      by one trait at both ends, and an error says where the call stopped.
- [x] **P10.94 Settings from Spin's variables and Fastly's stores.** (S)
      Each is read through the one reader of `settings`, a secret as it is
      read. A name that cannot be written there, a setting in both of
      Fastly's stores and a store that does not answer are told at the
      start, with every other setting that is wrong.

## Running it

- [x] **P10.69 Logs a machine reads.** (M) A line has typed fields, the trace
      and the span it belongs to, by OpenTelemetry's log model, written as
      text, as JSON or over OTLP. Each field passes the redactor.
- [x] **P10.70 Settings as one type.** (M) An application reads its settings
      once at the start into a type it wrote, from a reader it hands in, and
      every one that is missing or wrong is listed at once, none by its value.
      `settings` is the reader, over `secret`'s port, and the `Config` of
      `moth-tokio` and of `moth-spin` is read through it, so that a host tells
      its own settings and the application's in one error.

- [x] **P10.72 A page opened in the person's browser.** (S) `open`, a host
      crate of its own, hands a loopback page to the platform's opener as an
      argument and never through a shell, waits a bounded time, and says why
      where there is no browser, as over SSH.
- [x] **P10.73 A mailer from the environment.** (S) `mailer`'s `Ways` names
      what a program can send through, SMTP, a provider's API or either, and
      the environment which of them, each credential a secret and every fault
      told at once.
- [x] **P10.74 A mailer's settings read as any other's.** (S) `Ways::mailer`
      asks each variable of `settings`' `Reader`, the one that reads the
      program's others, and answers its `Fault`, so every fault is told in
      one error with theirs.

`Idempotency-Key`, which belongs among these, is P9.142.

## A web application's page

Each engine takes values and answers values, and names no framework and no
browser type. `dom` joins them to a page, and a crate a framework is named by
joins that to the framework. What a screen reader says of them is tried by
hand, on [a page made for it](../guides/try-a-page.md).

- [x] **P10.85 Keyboard shortcuts.** (M) One list of typed values, each with
      its keys, what it does and its scope. A clash, and a key the browser or
      a screen reader has, are refused as it is listed. A text that is typed
      is left alone but for a key with a modifier, and an input method always.
      Sequences have a time, and the list is there for a help page.
      `shortcuts`, its vectors and its twin, and `dom`.
- [x] **P10.86 A list, a dialog and the focus.** (L) A list of thousands has
      one stop of Tab, draws what is near the view and keeps its place by a
      row's key. A dialog gives the focus back, and after any action the
      focus goes where the caller says, or to the next place that is there.
      Arrows follow the direction that is shown, and a text says its language.
      `parts`, its vectors and its twin, and `dom`.
- [x] **P10.87 Tabs, a notice and a field.** (S) Tabs show one panel, a notice
      is read aloud where the focus is not, and a field is read with its
      label, its help and its error.
- [x] **P10.88 An answer asked for while a person types.** (S) It is asked for
      once they pause, an older one is dropped, and the last good one shows
      meanwhile. Being checked, checked and not known are told apart, and
      each is said once.
- [x] **P10.89 Leaving a text that is not saved.** (S) One guard over a link,
      back and the closing of the tab, which says what a browser lets each
      do.
- [x] **P10.90 The page joined to Leptos.** (S) The list of shortcuts, a scope
      and the parts as signals that end with the part of the page that made
      them, over `reactive_graph`, which is Leptos' own and holds its signals.
      `leptos`.
- [x] **P10.91 The page opened by a browser in CI.** (M) The runner's own
      Chrome opens `lunarlight-dom`'s example and is driven by the keyboard
      alone. Tab stops at each part once. The focus is seen, and goes where it
      is to after a dialog, a deletion and a filter. Nothing acts behind a
      dialog, on a letter in a field or during a composition. The rows of a
      long list say their place, arrows follow the direction that is shown,
      and a text that is not saved is asked about. Each part has its role,
      name and states in the tree a screen reader is handed.
- [x] **P10.92 A long list that is come back to.** (S) A `Mark` of a list is
      read before the page is left and given to the one made anew. The row
      that was active is where it stood before any is measured, with the one
      tab stop on it, and its neighbour is where it is gone. Vectors hold it
      over 5,000 rows of unlike heights, and Chrome over back and a reload.
- [ ] **P10.96 A text that is copied.** (S) The clipboard is looked for and
      asked within the press. Where the text is not on it the answer says why,
      by what the page was, and a field's text is selected for the person to
      copy. No answer holds the text. `parts`, its vectors and its twin, and
      `dom`; Chrome with the permission granted, denied and no clipboard.
