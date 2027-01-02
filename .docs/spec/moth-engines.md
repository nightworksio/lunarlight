# Lunarlight — specification, Moth's engines

Part of [Moth's specification](moth.md). What a part of an application
does without a request is a component of the kit, usable with no crate of
Moth, and a feature crate joins it to an application
([ADR-0012](../adr/0012-moth-a-framework-above-the-kit.md), decision 8).

## Which crate holds what

| Component | Place | What it holds | The feature crate, and what it adds |
|---|---|---|---|
| `pace` | L3, rank 0 | `WorkError`, why a piece of work was not done, and the rule that says whether and when it is tried again | none: `queue`, `workflow` and `mailer` answer with it |
| `queue` | L3, rank 1 | messages, consumers, tries, dead letters, the marks of work done and the queue in a table | `moth-queue`: `AppQueues`, an application's consumers |
| `sql` | L3, rank 1 | typed statements, rows, pages, cursors, factories and the runner of migrations | `moth-sql`: `AppSql`, migrations run as an application starts, and `AppRemoteSql`, the database answered to the application's other hosts |
| `workflow` | L3, rank 1 | steps, their journal, the port of instances and the engine over a store | `moth-workflow`: `AppWorkflows`, an application's workflows and their job |
| `mailer` | L3, rank 1 | the mailer, its transports, its errors and the wording of a notice | none: an application holds a `Mailer` in its context |
| `signin` | L3, rank 1 | sessions, bearer tokens, access keys and their scopes, sign-in by a password, a link, a provider or a passkey, a second factor, the check of a request's origin, policies and every refusal | `moth-auth`: `AppAuth`, which admits a request's session, token and access key, and sends its outbox once it was answered, and the arguments of a handler |
| `signin-mailer` | L3, rank 2 | `Notifier`, which sends the notices of `signin` through a mailer | none: an application makes its `Outbox` over it |
| `webhook-sender` | L3, rank 2 | the webhooks an application sends: their signing, their tries, the rule that switches a subscriber off, and their records | `moth-webhook`: `AppWebhooks`, the job that sends the webhooks the context holds, `Sending`, which a handler takes, and `app.webhook`, a route whose deliveries `webhook` verifies |
| `spa` | L2, rank 0 | a built single-page app: its files, its page, the policy made of it and what each request is answered | `moth-spa`: `AppSpa`, a route for each file and path |
| `contract` | L2, rank 1 | an API's operations and types, its OpenAPI document written and read, the diff against the one released, and its clients in four languages | `moth-contract`: `AppContract`, which holds each operation to a route of the application, `Valid`, and the `Rules` of a body |
| `catalog` | L2, rank 1 | the messages of an application and of the crates it is built with, and what puts one into a language | `moth-locale`: `Languages`, which finds the language of a request, and `Language`, which a handler takes |
| `mcp` | L2, rank 0 | a Model Context Protocol server as a state machine: the revision two sides settle on, what may be asked before a session starts, tools, resources and prompts, and `About`, what a tool is listed as | `moth-mcp`: `Mcp`, an application's tools at a route, each an `async fn` that takes what a handler takes |
| `trace` | L1, rank 3 | spans, metrics and logs as OpenTelemetry carries them, each attribute through a redactor, Trace Context, and their export over OTLP | `moth-otel`: `Trace` and `Traced`, a span for each request and job, and a measure of how long each request took |
| `typed` | L1, rank 4 | `Typed`, a type with its JSON Schema beside it, and `Types`, the types something names | `moth-contract`: each route's types read as a contract, written as an `OpenAPI` document and as clients; `moth-derive` writes a `Typed` impl |
| `files` | L3, rank 0 | the files port, where a path never climbs out and a write is whole or not at all, and `GrantedLinks`, a link that grants what may be done to one file | `moth-files`: `AppFiles` and `Served`, a directory an application serves by its grants |

`spa`, `contract`, `catalog` and `mcp` answer from what they hold, and are
engines; `trace` and `typed` are values, below them. Each of the rest is
an edge: it reads a clock, draws random bytes or reaches a store, a
database, a server or a directory, each through a port it is handed. None
is a runtime's, and each builds for both wasm32 targets.

A rank is what a crate's dependencies give it (SPEC 2.2), its tests' among
them, but for the adapters its tests run over. `queue`, `sql`, `workflow`,
`mailer` and `signin` name `pace`, `store` or both, at rank 0, and
`signin-mailer` names those last two. `webhook-sender` keeps its deliveries
through `queue`.

`queue`, `sql` and `webhook-sender` are tested over SQLite in memory,
`store-sqlite`, which their ranks are not counted from.

`contract`'s tests send a client it writes through `client`, an engine at
rank 0.

## What goes where

- **A new component** where a program without Moth would take the part by
  itself. `queue`, `sql`, `workflow`, `mailer`, `signin`,
  `signin-mailer`, `webhook-sender`, `spa` and `contract` are each one.
- **A component there is** where the type is its subject. `WorkError` is
  read from an answer by `pace`'s own `Retry`, so it is `pace`'s, and no
  engine names another for it.
- **The feature crate** for what names `App`, `Hold`, a start step, a job
  of an application, an extractor, an answer or a route.

A crate of Moth re-exports nothing of a component, which
`lunarlight-arch` holds: an application names `lunarlight-queue` for a
`Consumer` and `lunarlight-moth-queue` for `app.queue(consumer)`.

A host is the one exception: it may hand on what it is built on. An adapter
or a backend is, as `moth-fastly` hands on `store-fastly-kv` as `kv` and the
backend `files-s3` as `files`, and so is the crate the hosts of its runtime
share, as `moth-tokio` hands on `moth-hyper`'s `Server`. An application on
that host then names one crate for it.

An engine hands on of a crate below it only what its own signatures
name, as `queue` does `WorkError`, listed once in its `lib.rs`.

An engine keeps its `problem` feature off, as every component does. The
feature crate that joins it has the feature on, and turns on the
engine's.

## What an engine keeps

What an engine writes to a store or a client is under a name that is part
of its stored form, the same whoever runs it:

- `queue`'s table is `lunarlight_queue`;
- `ledger`'s tables are `lunarlight_cron` and `lunarlight_wakes`, their
  layout under the history `lunarlight-cron`;
- `sql`'s record of migrations is `lunarlight_sql_migrations`, its own
  layout under the history `lunarlight-sql`, and a cursor is signed for
  `lunarlight-sql.cursor.v1`;
- `workflow`'s keys are below `lunarlight-workflow`;
- `webhook-sender`'s tables are `lunarlight_webhook_delivery` and
  `lunarlight_webhook_standing`, beside `queue`'s;
- the ledger of due jobs, which the Spin host keeps, is the table
  `lunarlight_cron`, its layout under the history `lunarlight-cron`;
- `signin`'s keys are below `auth` unless the program names another
  prefix, and its cookies are `__Host-session`, `__Host-sign-in`,
  `__Host-device`, `__Host-passkey` and `__Host-second-factor`. A second
  factor's secret is sealed for `lunarlight-signin.second-factor.v1`.

A store that holds an engine's rows under other names is brought to these
before the program starts, by the SQL its README gives.

## Sign-in

`signin` is one component, and four parts of it are features. What each
way of signing in speaks is a component already: `crypto`'s `password`,
`session`, `token`, `oauth`, `webhook` and `webauthn`. What is left is what
they keep between two requests, in one store, and what ends it together.

It reads and answers the `http` crate's types, so any server that speaks
those stands before it. `moth-auth` holds a type of its own for each
argument of a handler, over the engine's, and `AuthRefusal`, into which
the engine's `SignInError` converts, so that `?` hands it on.
