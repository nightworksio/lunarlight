# Lunarlight's documentation

[README.md](../README.md) is the overview. These pages hold the detail.

## Start in your language

| Language | Page |
|---|---|
| Rust | [start/rust.md](start/rust.md): the crates, features, a first program |
| PHP | [start/php.md](start/php.md): `ext-lunarlight` with PIE, the Composer package, logs redacted |
| TypeScript | [start/typescript.md](start/typescript.md): the packages, and the WebAssembly module |
| WebAssembly, C, Python, Go, Swift, Java, Kotlin | [start/other-languages.md](start/other-languages.md) |

[languages.md](languages.md) says how each language carries the engines,
and [components.md](components.md) which carries which component.
[stability.md](stability.md) says what a version promises, which platforms
are served, and how each is tested.

## Components by layer

Each layer depends only on the ones below it. A link leads to the usage
page of the component's area; [components/](components/README.md) lists
the areas.

**Base**, layer 0:

- [`secret`](components/secrets.md#secret): a credential that prints as
  its name, never its value.
- [`withheld`](components/secrets.md#withheld): credentials taken out of
  another system's words.
- [`shown`](components/secrets.md#shown): text written so a terminal shows
  what it is.
- [`clock`](components/time.md#clock), [`rand`](components/time.md#rand),
  [`port`](components/time.md#port): the time, random bytes and the
  port macro, all handed in.
- [`backoff`](components/time.md#backoff): waits that double, a breaker,
  a token bucket.
- [`lock`](components/time.md#lock): an async lock with no runtime, and
  one for each key.
- [`calendar`](components/time.md#calendar): the Gregorian calendar as
  numbers.
- [`ip`](components/http.md#ip), [`idna`](components/http.md#idna):
  addresses and domain names read one way.
- [`glob`](components/text.md#glob), [`named`](components/text.md#named),
  [`lines`](components/text.md#lines): globs, closed sets of names, places
  in a text.
- [`unicode`](components/text.md#unicode): what Unicode says of a
  character, from one set of tables.
- [`said`](components/text.md#said): what was said to a person, as an id
  and its arguments beside the English.
- [`textmark`](components/text.md#textmark): a name put around a text so
  that nothing of it is seen, and read back from a page.
- [`cbor`](components/formats.md#cbor), [`units`](components/formats.md#units),
  [`number`](components/formats.md#number),
  [`bytes`](components/formats.md#bytes): CBOR, sizes, exact numbers,
  binary fields.
- [`encoding`](components/formats.md#encoding): base64, hexadecimal and
  percent-encoding.
- [`slack`](components/services.md#chat): Slack's address and error codes.

**Values**, layer 1:

- [`http`](components/http.md#http), [`url`](components/http.md#url),
  [`sse`](components/http.md#sse), [`socket`](components/http.md#socket):
  requests, URLs, events and connections as values and ports.
- [`crypto`](components/crypto.md#crypto) and three adapters: signatures,
  keys, JWS, X.509, password hashes.
- [`json`](components/formats.md#json), [`yaml`](components/formats.md#yaml),
  [`toml`](components/formats.md#toml),
  [`wrangler`](components/formats.md#wrangler),
  [`xml`](components/formats.md#xml), [`csv`](components/formats.md#csv),
  [`gitconfig`](components/formats.md#gitconfig),
  [`tar`](components/formats.md#tar),
  [`gzip`](components/formats.md#gzip),
  [`schema`](components/formats.md#schema),
  [`typed`](components/formats.md#typed),
  [`codegen`](components/formats.md#codegen): formats read with spans and
  edited in place.
- [`locale`](components/text.md#locale): language tags and the best
  match.
- [`settings`](components/secrets.md#settings): an application's settings
  read once into its own type, with every fault told at once.
- [`re2`](components/text.md#re2): a regular expression written for a
  program in Go, as the Rust one that matches the same.
- [`merge`](components/text.md#merge): two maps or two texts merged over
  what both started from.
- [`directive`](components/code.md#directive): a tool's directives in
  comments and the lines each covers.
- [`schedule`](components/time.md#schedule): cron and quiet hours in a
  time zone.
- [`ident`](components/money.md#ident): IBAN, VAT, phone and more.
- [`version`](components/code.md#version): versions read and ordered.
- [`cloudevents`](components/webhooks.md#cloudevents): an event in the
  envelope every system reads.
- [`problem`](components/observing.md#problem),
  [`trace`](components/observing.md#trace): errors that explain, and
  OpenTelemetry.
- [`log`](components/observing.md#log): a program's log lines, scrubbed,
  as words or JSON lines.
- [`exposition`](components/observing.md#exposition): metrics in the texts
  Prometheus scrapes.

**Engines**, layer 2:

- [`redact`](components/secrets.md#redact): credentials out of text, JSON
  and streams.
- [`webhook`](components/webhooks.md#webhook),
  [`openid`](components/webhooks.md#openid),
  [`signature`](components/webhooks.md#signature): deliveries verified,
  ID tokens checked, messages signed.
- [`token`](components/crypto.md#token),
  [`webauthn`](components/crypto.md#webauthn),
  [`sigstore`](components/crypto.md#sigstore),
  [`tuf`](components/crypto.md#tuf),
  [`session`](components/crypto.md#session),
  [`webpush`](components/crypto.md#webpush): signed tokens, passkeys,
  trusted files, sessions, push.
- [`statement`](components/money.md#statement): bank statements in one
  model.
- [`messageformat`](components/text.md#messageformat),
  [`catalog`](components/text.md#catalog): translated messages, and a
  crate's own in a file for each language.
- [`markdown`](components/text.md#markdown): Markdown with spans.
- [`prose`](components/text.md#prose): whether a text is prose or a
  token.
- [`config`](components/formats.md#config): `.env`, INI and TOML edited
  in place.
- [`feed`](components/web.md#feed), [`crawl`](components/web.md#crawl),
  [`jsonld`](components/web.md#jsonld), [`hls`](components/web.md#hls):
  the web read within bounds.
- [`browser`](components/web.md#browser): a browser driven over its
  WebSocket, and screenshots of a page's marked elements.
- [`spa`](components/apps.md#spa): a built single-page app, served from
  memory.
- [`client`](components/apps.md#client): what its page asks the API, typed.
- [`contract`](components/apps.md#contract): an API's routes as OpenAPI,
  held to the last release, and its clients.
- [`shortcuts`](components/page.md#shortcuts),
  [`parts`](components/page.md#parts), [`dom`](components/page.md#dom): the
  keyboard, the focus and the parts of a page in a browser.
- [`oauth`](components/services.md#oauth), [`aws`](components/services.md#aws),
  [`llm`](components/services.md#llm), [`mail`](components/services.md#mail),
  [`gateway`](components/services.md#gateway),
  [`mcp`](components/services.md#mcp),
  [`forge`](components/services.md#forge),
  [`registry`](components/services.md#registry),
  [`oci`](components/services.md#oci),
  [`translate`](components/services.md#translate): services as requests
  and answers.
- [`facts`](components/code.md#facts),
  [`codeowners`](components/code.md#codeowners),
  [`ci`](components/code.md#ci): source code, owners and CI.

**Edges**, layer 3:

- [`egress`](components/egress.md#egress) and its adapters: where a
  request may go.
- [`pace`](components/egress.md#pace): how fast and how many.
- [`store`](components/storage.md#store),
  [`files`](components/storage.md#files) and their backends: state.
- [`cache`](components/storage.md#cache): a value kept for a time, worked
  out once.
- [`audit`](components/storage.md#audit): who did what to what, and when.
- [`activitypub`](components/web.md#activitypub): an inbox and its
  deliveries.
- [`chat`](components/services.md#chat): one post to any chat.
- [`promql`](components/observing.md#promql): Prometheus' questions answered
  over any store of samples.
- [`queue`](components/work.md#queue): messages tried again and set
  aside.
- [`ledger`](components/work.md#ledger): a scheduled job run once,
  however many processes find it due.
- [`workflow`](components/work.md#workflow): steps that survive a
  restart.
- [`mailer`](components/work.md#mailer): mail sent over SMTP or a
  provider's API.
- [`signin`](components/work.md#signin): sessions and sign-ins, kept in
  your store.
- [`signin-mailer`](components/work.md#signin-mailer): a sign-in's
  notices, sent as mail.
- [`webhook-sender`](components/work.md#webhook-sender): your own
  webhooks, sent to each subscriber.
- [`sql`](components/storage.md#sql): SQL written by hand, and
  migrations.
- [`native`](components/egress.md#native),
  [`trace-grpc`](components/observing.md#trace): what native hosts share,
  and what each client of a native server may hold at a time.
- [`claim`](components/storage.md#claim): a lock held across processes, in a
  file that says who holds it.
- [`daemon`](components/work.md#daemon): a program kept running by systemd,
  launchd or Windows' Task Scheduler.
- [`open`](components/web.md#open): a page of this machine, opened in the
  person's browser.
- [`prompt`](components/secrets.md#prompt): questions asked at a terminal,
  and a secret typed with its echo off.
- [`mcp-tokio`](components/services.md#mcp-tokio): a program that is a Model
  Context Protocol server.
- [`stop-tokio`](components/work.md#stop-tokio): done once the process is
  told to stop.
- [`apart`](components/work.md#apart): a future run by its own request in an
  isolate of Cloudflare Workers.

**Proof**, layer 4:

- [`testkit`](components/testing.md#testkit): fakes and conformance
  suites.
- [`cassette`](components/testing.md#cassette): recorded exchanges,
  replayed.
- [`doctor`](components/observing.md#doctor): a report of checks.

## Moth

[Moth](moth/README.md) is a framework built from the components: one
application on any host.

- [Getting started](moth/getting-started.md) and
  [hosts](moth/hosts.md): tokio, Workers, Spin, Fastly and Lambda.
- [Routing and handlers](moth/routing.md), [auth](moth/auth.md),
  [sign-in](moth/sign-in.md),
  [queues](moth/queues.md), [workflows](moth/workflows.md),
  [webhooks](moth/webhooks.md),
  [SQL](moth/sql.md), [from an ORM to SQL](moth/from-an-orm.md), [events and sockets](moth/streams.md).
- [Contracts and clients](moth/contracts.md),
  [commands](moth/commands.md), [observing](moth/observing.md),
  [testing](moth/testing.md).

## Guides and notes

- [guides/ask-from-a-script.md](guides/ask-from-a-script.md): registries,
  versions and forges asked from a script in any language.
- [guides/ci-baseline.md](guides/ci-baseline.md): the CI baseline for a
  project that builds on Lunarlight.
- [guides/main-stays-green.md](guides/main-stays-green.md): how `main`
  stays green, and where each thing that could redden it is caught.
- [guides/messages.md](guides/messages.md): how a crate keeps what it says
  to people, and how a translation is made.
- [guides/release-train.md](guides/release-train.md): the release train,
  which cuts a release from the newest green commit, for Lunarlight and
  for a project that calls the kit.
- [guides/publishing.md](guides/publishing.md): what each release
  publishes to every registry, and the owner's setup of each.
- [guides/come-back-to-a-list.md](guides/come-back-to-a-list.md): a long
  list that is where it was left after back, a reload or a link.
- [guides/ask-as-a-person-types.md](guides/ask-as-a-person-types.md): a
  search, or a name that is checked, while somebody types.
- [guides/keep-unsaved-text.md](guides/keep-unsaved-text.md): a text that
  outlives the session it was written in.
- [guides/try-a-page.md](guides/try-a-page.md): the parts of a page and
  the shortcuts, tried by hand with a keyboard and a screen reader.
- [webhook-vendors.md](webhook-vendors.md): how each vendor proves that a
  delivery is its own.
- [nativephp.md](nativephp.md): whether a NativePHP application can load
  `ext-lunarlight`.
- [guides/websockets-in-php.md](guides/websockets-in-php.md): a
  WebSocket opened from PHP through the egress policy.
- [layout.md](layout.md): where each crate, binding, package and tool
  lives in the repository.

## The specification

[SPEC.md](../SPEC.md) holds the design, its layers and its rules, and
links each layer's page:

| Page | What it describes |
|---|---|
| [l0.md](spec/l0.md) | L0, the base |
| [l0-text.md](spec/l0-text.md) | L0, what a text is read by |
| [l1.md](spec/l1.md) | L1, the values |
| [l1-formats.md](spec/l1-formats.md) | L1, the formats |
| [l1-schemas.md](spec/l1-schemas.md) | L1, schemas and the code written from them |
| [l1-names.md](spec/l1-names.md) | L1, versions, identifiers and URLs |
| [l1-archives.md](spec/l1-archives.md) | L1, the archives |
| [l1-crypto.md](spec/l1-crypto.md) | L1, crypto |
| [l2.md](spec/l2.md) | L2, the engines |
| [l2-text.md](spec/l2-text.md) | L2, the engines that read what people write |
| [l2-cloud.md](spec/l2-cloud.md) | L2, the engines that speak to clouds and registries |
| [l2-web.md](spec/l2-web.md) | L2, the engines that read the web |
| [l2-services.md](spec/l2-services.md) | L2, the engines that speak to services |
| [l2-forge.md](spec/l2-forge.md) | L2, the engine that speaks to a forge |
| [l2-chat.md](spec/l2-chat.md) | L2, the engines that speak to chats |
| [l2-signin.md](spec/l2-signin.md) | L2, the engines of sign-in |
| [l2-app.md](spec/l2-app.md) | L2, the engines of an app in the browser |
| [l2-page.md](spec/l2-page.md) | L2, the engines of a page |
| [l2-metrics.md](spec/l2-metrics.md) | L2, the engine of metrics |
| [l2-contract.md](spec/l2-contract.md) | L2, the engine of an API's contract |
| [l3.md](spec/l3.md) | L3, the edges |
| [l3-storage.md](spec/l3-storage.md) | L3, the edges that keep data |
| [l3-files.md](spec/l3-files.md) | L3, the edge that keeps files |
| [l3-work.md](spec/l3-work.md) | L3, the edges that carry an application's work |
| [l3-signin.md](spec/l3-signin.md) | L3, sign-in |
| [l4.md](spec/l4.md) | L4, proof |
| [fuzz.md](spec/fuzz.md) | The fuzz targets, and what each holds |
| [bindings.md](spec/bindings.md) | The bindings, language by language |
| [moth.md](spec/moth.md) | Moth, the framework above the kit |
| [moth-engines.md](spec/moth-engines.md) | Moth's engines, which are components of the kit |
| [moth-hosts.md](spec/moth-hosts.md) | Moth's hosts |
| [moth-functions.md](spec/moth-functions.md) | Moth's hosts of functions, AWS Lambda and Azure Functions |
| [moth-auth.md](spec/moth-auth.md) | Moth's auth |
| [moth-logs.md](spec/moth-logs.md) | what a line of a Moth application's log holds, what is left out of one, and where each host writes it |
| [moth-mcp.md](spec/moth-mcp.md) | how an assistant calls a Moth application's functions over the Model Context Protocol |
| [moth-app.md](spec/moth-app.md) | how a Moth application serves a built single-page app |
| [moth-locale.md](spec/moth-locale.md) | how a Moth application answers in the language of whoever reads it |
| [moth-wiring.md](spec/moth-wiring.md) | how what a Moth application is made of is joined, and when a wire left out is found |
| [moth-requests.md](spec/moth-requests.md) | Moth's groups, middleware, forms, redirects, files and a test's requests |
| [site-json.md](spec/site-json.md) | `site.json`, what a release says of itself for the site, and where each of its fields is read from |

[vectors/README.md](../vectors/README.md) is the contract every
implementation passes.

## Decisions

[adr/README.md](adr/README.md) indexes the Architecture Decision Records:
each decision where a reasonable engineer could have chosen otherwise,
with the alternatives and why they lost.

Among them: [ADR-0012](adr/0012-moth-a-framework-above-the-kit.md) on Moth,
[ADR-0013](adr/0013-a-blocking-websocket-in-the-extension.md) on PHP's
WebSocket, and
[ADR-0014](adr/0014-the-release-train-is-a-kit-workflow.md) on the
release train.

## Brand

[brand/](brand) holds the marks, headings and social images of Lunarlight
and Moth, and `brand.py`, which draws them.

## Work in progress

[TODO.md](../TODO.md) says what is built and what is being built, and
[todo/](todo) holds its lists.
