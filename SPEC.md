# Lunarlight — specification

[TODO.md](TODO.md) says which components are built. Where this and the code
differ, the code is what is, and this file is updated in the same commit.

---

## 1. Product

### 1.1 What it is

Lunarlight is a set of independent Rust components for the things every
NightWorks project rebuilt on its own: secrets that cannot leak through `Debug`,
scrubbing logs and recordings, outbound HTTP that cannot be pointed at the
inside of the network, problems that explain themselves, webhook signatures,
bank statements, translated messages, stores, facts about source code, fakes,
recorded fixtures and `doctor` reports.

**You take what you need, nothing is required, and no component decides how
your application is shaped.** Each component is a crate of its own, whole by
itself.

The `lunarlight` crate is a convenience over them, not a requirement:
it re-exports every component behind a feature of its own name, all on by
default, and a build that wants a few names them with `default-features =
false` (ADR-0011). There is no runtime, no config file and no macro you must
invoke at startup.

The engines (redaction, webhook verification, statement parsing, message
formatting) are written once in Rust and reach the other languages NightWorks writes in:

- **PHP**: one extension, `ext-lunarlight`, built with every component it
  carries or with the ones you pick, whose classes are the API. One
  Composer package, `nightworksio/lunarlight`, requires it at its own
  version and declares its classes, for an analysis and an editor.
- **TypeScript / Workers**: one WebAssembly build, `@nightworksio/lunarlight-wasm`,
  with every engine it carries or the ones you pick, and an npm package per component with the same API, which hands its work to
  the module when it is given one, and runs its own TS only when it is not.

In PHP the Rust crate is the one implementation: the extension's classes
are the crate's, and answer the vectors themselves, and a host that cannot
load the extension is not served (1.4).

In TypeScript, where the module
carries a component, the Rust crate is its engine: the TS code is the
fallback for a host that cannot load it, it gives the same answers, and a
test proves that the package does hand its work to Rust where Rust is
there. Which components each binding carries, and why the module leaves
the rest to TypeScript alone, is in 2.3.

Every implementation answers the same JSON test vectors, so "the same
input gives the same answer in Rust, PHP and TS" is tested, not hoped for.

### 1.2 Who it is for

1. NightWorks' own projects first.
2. Then anyone writing Rust, PHP or Workers code who wants one of these pieces
   without adopting a framework.

### 1.3 Why it is needed

Every project solves these concerns for itself, with slightly different rules,
and a fix in one never reaches the others: ports, secret values and their
redaction, secrets from the environment, egress checks, problems with codes,
webhook signatures, bank statements, fakes and conformance suites, recorded
HTTP fixtures, and `doctor` reports.

### 1.4 Non-goals

- Not an application framework: no DI container, no router, no ORM, no config
  loader that owns your config. Moth, above the kit (2.4), is the framework,
  and nothing in the kit names it.
- No async runtime. Nothing in a core crate depends on tokio.
- Not a general HTTP client. `egress` *wraps* reqwest / fetch / Spin, it does
  not replace them.
- Not a bank connection or PSD2 aggregator. `statement` reads files a bank
  exported, and does not log in anywhere.
- Not for a PHP host that cannot load an extension. Shared hosting, and
  the PHP that NativePHP ships for a desktop or a phone, are not served
  ([.docs/nativephp.md](.docs/nativephp.md)).

### 1.5 Licence and publishing

- Public from the first commit at `github.com/nightworksio/lunarlight`.
- **`MIT OR Apache-2.0`**, as whoever takes it chooses (`LICENSE-MIT`,
  `LICENSE-APACHE`, ADR-0004). `NOTICE.md` holds the attributions of what
  others wrote. `ETHICS.md` is a request about how the code is used, and no
  part of either licence.
- Every release from 0.1.0's first candidate on publishes to every registry:
  - crates.io: every crate but `lunarlight-arch`, `lunarlight-check` and the
    bindings' crates, which say `publish = false`;
  - npm: every TypeScript package, `@nightworksio/lunarlight-<name>`, and the
    WebAssembly module, `@nightworksio/lunarlight-wasm`;
  - Packagist: `nightworksio/lunarlight` and `nightworksio/ext-lunarlight`,
    from repositories of their own that a release writes
    (`nightworksio/lunarlight-php`, `nightworksio/ext-lunarlight`). PIE
    installs the extension from the archives on that repository's release;
  - PyPI: the Python extension, `lunarlight-native`, and each package;
  - the Go module `github.com/nightworksio/lunarlight-go` and the Swift
    package `github.com/nightworksio/lunarlight-swift`, each in a
    repository a release writes with the engine built from its tag;
  - Maven Central: the JVM packages, under `io.nightworks.lunarlight`, which
    `train.yml` leaves out while the owner holds it.
- crates.io, npm and PyPI take trusted publishing (OIDC); the others a key
  of their environment. A release builds and attaches the default of the
  extension and of the wasm module, which is every component each carries;
  a variant is one command (2.3).
  [Publishing](.docs/guides/publishing.md) holds the setup.
- Versioning: the whole workspace moves in lockstep during 0.x, at one
  version for every crate and package. [Stability](.docs/stability.md) says
  what a version promises, and the README how far each language is. Every
  component's CHANGELOG is generated by `git-cliff` scoped to its path.
  The release train (`train.yml`, on the kit's `kit-train.yml`,
  [ADR-0014](.docs/adr/0014-the-release-train-is-a-kit-workflow.md)) cuts
  each release from the newest commit green in the push runs and the
  nightly sweeps, by a pull request whose merge tags it.

---

## 2. Architecture

### 2.1 Principles (each enforced, not just written down)

1. **Independence.** Each component is one crate (plus the extension's
   classes and a TS twin, where 2.3 says so). A component may depend only on components placed lower (2.2):
   in a lower layer, or in its own layer at a lower rank, with the two
   exceptions 2.2 lists. An architecture test reads `cargo metadata` and
   fails on an edge that is not downward, on a rank that is not the one a
   crate's dependencies give it, on a core crate that names a backend
   or an adapter as more than a dev-dependency where its row does not allow
   it, and on
   a core crate that names a host crate as more than a dev-dependency. The table it reads, `crates/lunarlight-arch/src/table.rs`, places
   every crate, and a crate that is not in it fails too. The rules read the root's workspace
   and every workspace of its own the table lists as one (ADR-0006), and
   fail a manifest with a `[workspace]` table that the list leaves out.
2. **No runtime in a core crate.** Every core crate builds for
   `wasm32-unknown-unknown` and `wasm32-wasip2`, and CI checks both. The
   table gives every crate of the five layers one of four roles:
   - A *runtime adapter* reaches a runtime or a host's library (reqwest,
     Workers `fetch`, Spin): a `lunarlight-<component>-<adapter>` crate of
     its own, or a feature off by default. No rule of this principle holds
     it. It may carry out a component of a lower layer: `trace-grpc` is
     the client over tokio that `trace` sends gRPC through, and
     `mcp-tokio` serves `mcp`'s session on a program's own streams.
   - A *backend* carries out a component's port over other ports, and
     reaches no runtime and no host's library: `aws-lambda`,
     `store-dynamodb`, `store-forge`, `store-postgres-dialect`,
     `store-sqlite-dialect`, `files-s3` and `files-forge`. Every rule of a
     core crate holds it, in this principle and the others: the runtimes,
     its layer's list, arithmetic, the conversion of its errors and both
     wasm32 builds. Like an adapter, it is the caller's choice, so a core
     crate names it only where its row says so (2.2).
   - A *host crate* reaches its host for itself and carries out no
     component's port: `native`, what the native adapters share,
     `stop-tokio`, the signals a process stops by, `apart`, a future run by its
     own request in an isolate of Workers, and `open`, which starts
     the person's browser. It is no component: no rule of this principle
     holds it, no core crate names it, and the umbrella carries none.
   - A *core crate* is every other component, and each of Moth's core and
     feature crates and `moth-cli` (2.4).

   The architecture test fails a core crate or a backend that reaches one
   of thirteen crates (runtimes, their executors and reactors,
   `async-trait`, `reqwest`, `hyper`) through its normal dependencies, as
   the committed lockfile resolves them with default features for the
   whole workspace at once, and one that names an outside crate its
   layer's list leaves out. ADR-0001 names both lists.

   A workspace that takes the rules and whose binary turns on a runtime
   feature its core crates share reads each crate's reach as it is built
   alone instead (`Workspace::alone`), and one that holds its build
   scripts to the same lists follows the build-dependencies too
   (`alone_through(Edges::NormalAndBuild)`). Lunarlight reads the union,
   which holds each crate to what any of them turns on.
3. **One async model.** Ports are plain traits whose methods return
   `impl Future<Output = …> + Send`, with no `async-trait`, so they serve
   Workers and Spin as well as tokio. A port is declared with `port!`, which
   writes its object-safe `Dyn…` twin, the `dyn` impl and the forwards for
   `&`, `Box` and `Arc` where it is a service, and for `&mut` and `Box`
   where it is a connection (ADR-0002). The architecture test fails a port
   written outside it, and a boxed future declared by any crate but `port`.
4. **Nothing can leak.** Any type that may hold a credential has a `Debug` and
   `Display` that print `[REDACTED]` or a length, and `Serialize` is behind an
   explicit `expose` call. An architecture test reads every type in a `src/`
   that derives `Debug`, `Display` or `Serialize`, and fails on a named
   field, a variant or a tuple struct over text whose name has a credential's word in it (`password`, `token`,
   `cookie`, `bearer`, `api_key` and `ApiKey` alike, …), unless it holds a
   `Secret`, a `SecretText` or a type built over one, such as `http`'s
   `Credential`, each of whose fields the test holds to the same, or is a
   variant that holds nothing. Nothing else is called by one of those three
   names, by an alias or a `use … as` either. It goes
   by the name, so it is a net under the per-crate tests of P1.1, not a
   proof. A type that holds a URL shows it by
   `SecretText::without_credentials`, never whole: a URL is where a
   credential is given as plain text by mistake, so its query is withheld
   in every language, and whoever needs it whole asks for it by name. The
   test fails a derive over a field named as a URL that holds a
   `SecretText`.
   A secret's bytes leave only through a method whose name starts
   with `expose`, in every language, so every place they do is found by
   its name. Outside `http`, a header whose name carries a credential's
   word is written from a `Credential`, never from a value built from a
   raw secret, and the architecture test names one that is. Across a
   binding, every credential an engine takes crosses the bridge as a
   secret handle in the call's list of secrets, which its JSON names by
   its place there, and never as text in the JSON (§2.3).
5. **Errors explain themselves.** Each component has its own typed error enum.
   With the `problem` feature on, each converts into a `Problem` through
   `Explain::explain(code)`: the code is the caller's.
   It is off by default, so `problem` is never forced on anyone, and the
   architecture test fails a required dependency on it. Moth's crates turn
   it on by default, as an application answers each error as a problem,
   and keep it an optional dependency for one that answers otherwise
   (2.4). The base layer is
   the exception: `problem` depends on `secret`, so `secret` cannot depend on
   `problem` even optionally (cargo refuses the cycle). The conversions of
   the L0 errors therefore live in `lunarlight-problem` itself:
   `SecretError` and the errors of `lines`, every reader's `Refusal` among
   them, always, and the errors of `glob`, `rand`, `ip`, `idna`, `cbor`,
   `units`, `bytes`, `clock`, `lock` and `textmark` behind its features of
   those names.
   Errors are named and shaped one way, and the architecture test holds it.
   A crate's one error is `Error`, and any other of several kinds is
   `<What>Error`. A struct that is one refusal may have a name of its own,
   `NotAHost`, which no other component gives.

   A port's error is `<Port>Error`, or the `<Family>Error` the ports of its
   crate share, as `StoreError` is, and never a bare `Error`.

   Every public error answers `kind() -> &'static str`, the word a vector
   expects. A kind is an enum named `…Kind` that answers `name()`, each
   taking `self` or `&self`. An error whose reasons form an enum answers it
   as `reason()`.

   Every public error and kind enum is `#[non_exhaustive]` but
   `SecretError`, whose four ways are every way a secret is not read, so
   that a match on it answers each.

   An error that quotes another system holds its words in
   `withheld::Quoted`, which withholds them as it is made, and no error's
   code outside `withheld` calls `withheld_text` itself, so a credential
   the other side repeated is not shown.

   Those words are cut by `Withholder::excerpt`, which `Quoted::excerpt`
   uses with the standard marker: it withholds before it cuts and withholds
   the cut again, so no cut leaves part of a credential the withholder
   would have known whole.

   What a service answered is read by one name in every client of one: the
   wait it asked for is `retry_after()`, an `Option<Duration>`
   (`retryAfter` in TypeScript and PHP), and what it said is `said()`, an
   `Option<&Quoted>`.

   A client's error holds both, with the status, the service's code and why
   nothing answered, in one `http::ServiceAnswer`.

   The architecture test refuses a public error or answer that names the
   wait `wait`, `after`, `delay`, `again`, `backoff` or `pause`, or answers
   what was said as a text.
6. **Code quality.** `unsafe` is forbidden, with three
   exceptions: `bindings/php` (ext-php-rs FFI), `bindings/c` (the C ABI)
   and `bindings/wit/component` (the export of the WIT world, which
   wit-bindgen's code holds), where `unsafe` is confined to those crates
   and each block carries a `// SAFETY:` line. Non-test code stops no process: no
   `unwrap`/`expect`/`unwrap_err`/`expect_err`/`unwrap_unchecked`, called
   or named as a path; no `panic!`/`todo!`/`unreachable!`/`unimplemented!`;
   no `assert!`/`assert_eq!`/`assert_ne!` or their `debug_` forms but in a
   constant, which the compiler evaluates; no `process::exit` or
   `process::abort`. A file a crate's row lists in `stops_in` stops it by
   purpose, as a handler a test asks to panic does. No `#[allow]` in `src/`,
   and no `#[expect]`, which is the same suppression. Test code is what
   follows `#[cfg(test)]` on an item, or a `cfg(all(…))` that asks for
   `test` among the rest. The root of every library but the architecture
   tooling's denies `clippy::arithmetic_side_effects`, because an
   overflow panics in a debug build and wraps in a release one: a sum is
   checked or saturating. No test names what it writes by its process's
   id: a fresh runner hands the ids out again, so a test draws the name,
   as testkit's `Scratch` does, and `lunarlight-arch` holds it.

An adapter's type is named `<Host><Port>`, `S3Objects`, and by its host
alone where it carries out a family of ports, `RustCrypto`. The
architecture test holds the first.

A bound a crate fixes is a constant named `MOST_<WHAT>`, and one a caller
sets is a bound of a `Limits`, which has one shape in every crate and twin:
private bounds, `new()` and `Default` giving the reader's own limits, a
setter named after each bound and a `most_<bound>()` that answers it;
`lunarlight-arch` holds both.

A private constant is named so too, and `MOST` stands before a vendor's
name, `MOST_GITHUB_FILES`. A type that is what it bounds has `MOST` alone,
`PageSize::MOST`.

A default of a `Limits` that is a constant by itself has the bound's name
alone, `BYTES` or `DEPTH`, and the crate's `tables.json` holds them all
under `LIMITS`. One no caller can raise is a fixed bound, and keeps its
`MOST_`, as does a default a caller sets on a type that is no `Limits`.

A refusal says the bound that was passed as `most`, a field of its error
and an argument of its message, in every language.

A method that takes a value and answers it with one thing set is named
after the thing, `issuer(…)`, in Rust. A type that answers the thing by
that name too names its setters `with_…`, as an event of a calendar does.
In PHP and TypeScript each is `with…`, as the custom is there.

A public struct with a named public field is `#[non_exhaustive]`, so a
field may be added to it. The ones others write out are listed in the
architecture test, and a field added to one of them is a breaking change.
A struct of unnamed fields, `Json(pub T)`, is taken apart by its pattern
and gains none, so it is not marked.

One convention is kept by review, with no rule
of its own: a reader of bytes checks its length bound before it decodes,
while a reader of a header never refuses for its bytes but skips the entry.

Every editor of a structured text names its edits and refusals as
`lunarlight-json`'s session does.
7. **One answer, three languages.** Every engine component has
   `vectors/<component>/*.json`. The Rust tests, the bridge and the C ABI,
   the PHP extension, the Python packages, the Go module, the Swift
   package, the JVM packages, the TS package and the wasm build all run the
   same files, each for the components it has. A vector that one
   implementation fails fails CI. A project outside the repository is held
   to the same vectors by a runner of its own, written to the contract in
   `vectors/README.md`, which `lunarlight-check` runs.
8. **A README is its crate doc.** A crate's README is its crate doc as
   Markdown, which `lunarlight-arch readme <directory>` prints, unless the
   table's row says it is written by hand. The architecture test fails one
   that is missing or differs, and a PHP or TypeScript package without one.

### 2.2 Layers and components

```
L0 base      .0 port · backoff · named · bytes · calendar · unicode
                encoding · lock · said · number
             .1 withheld · clock · lines · units · idna · glob · ip · cbor
                textmark · forges
             .2 secret · rand · shown
L1 values    .0 problem · directive · vendors
             .1 http · locale · xml · json · yaml · toml · version · schedule
                csv · ident · gitconfig · re2 · tar · gzip · url · merge
                settings
             .2 socket · sse · schema · exposition · crypto · wrangler
                cloudevents
             .3 codegen · trace · crypto-rustcrypto
             .4 typed · log · crypto-native · crypto-webcrypto
L2 engines   .0 slack · redact · openid · statement · messageformat · facts
                markdown · aws · feed · signature · oauth · codeowners · hls · ci
                oci · sigstore · forge · config · token
                webpush · ical · webauthn · session · registry · crawl
                jsonld · translate · mcp · browser · prose · spa · client
                shortcuts · parts
                promql
             .1 webhook · gateway · activitypub · catalog · aws-lambda · mail
                llm
                dom
                contract
             .2 chat · leptos · llm-workers · llm-spin
L3 edges     .0 egress · pace · store · files · open · stop-tokio · prompt
             .1 cache · audit · native · mcp-tokio · egress-fetch · egress-wasi · egress-workers
                egress-fastly · store-postgres-dialect · store-sqlite-dialect
                store-dynamodb · store-forge · store-fastly-kv · files-std
                files-s3 · files-r2 · files-forge · workflow
                claim · daemon
                mailer · signin · tuf · queue · sql · ledger
             .2 egress-reqwest · egress-tokio · trace-grpc · store-js · apart
                store-postgres · store-spin · store-sqlite · signin-mailer
                claim-std · daemon-std · webhook-sender
             .3 store-d1 · store-deno-kv · store-durable-object
L4 proof     .0 cassette · doctor
             .1 testkit
moth core    moth
moth features .0 moth-sql · moth-queue · moth-workflow · moth-webhook
                 moth-auth · moth-otel · moth-contract · moth-files · moth-spa
                 moth-locale · moth-mcp
              .1 moth-testkit
moth shared  moth-wasi-http · moth-fetch-handler · moth-hyper
moth hosts   moth-tokio · moth-fetch · moth-workers · moth-wasi · moth-spin
             moth-fastly · moth-lambda · moth-azure · moth-cli
moth derive  moth-derive
umbrella     lunarlight
bindings     .0 bridge
             .1 php (ext-lunarlight) · c (lunarlight.h) · python (lunarlight-native) · wasm (@nightworksio/lunarlight-wasm) · wit
             .2 wit-component
harnesses    fuzz · redact-probe
tools        check · shots · bundle · ask
```

A component may use anything placed lower: in a lower layer, or in its own
layer at a lower rank. It uses nothing at its own rank or above it.

A rank is written `.0`, `.1` and so on, and it is no choice. A component
that uses none of its own layer is at rank 0. Any other is one rank above
the highest it uses there, whatever kind of dependency it is, a test's too,
but for the adapters its tests run over that its row lists (below). The
architecture test fails a row whose rank is another.

So what is at rank 0 brings nothing of its layer with it: an engine at rank
0 brings no other engine.

What stands above another in its own layer, and why:

- **L0.** `secret`, `clock` and `rand` write their ports with `port`.
  `lines`, `idna`, `glob`, `units`, `ip`, `cbor`, `textmark`, `rand` and
  `secret` say why they refuse what they are given through `said`. `shown` ends a line where
  `lines` ends it. `units` finds a unit by its symbol, and the symbol a
  misspelt one meant, through `named`.
- **L0, over `withheld`.** `rand` holds what a host said as its `Quoted`.
- **L0, over `unicode`.** `idna` reads each character by `unicode`'s
  tables, and `withheld` a word by its classes. `secret` holds a host it
  is bound to to `idna`'s grammar, reads an address as `ip` does, and
  hands on the rules of `withheld` beside its own types.
- **L1, over `problem`.** `problem` and `directive` use none of their
  layer, and every other core crate of the layer uses `problem` behind
  its `problem` feature.
- **L1, over `http`.** `socket` opens a WebSocket with a request's
  headers and names a host as a request does. `sse` sends its last event
  id in a request's header, held to `http`'s rule of one.
- **L1, over `json`.** `schema` reads every document through `json` and
  resolves a `$ref` as `http` resolves a reference. `exposition` writes a
  number as `json` does, and tells a format by the media type `http` reads. `trace` sends an
  export as a request of `http`'s, writes OTLP's JSON as `json` does and
  Prometheus' text through `exposition`.
  `codegen` writes a client's types from the model `schema` reads.
  `cloudevents` reads its document through `json`, holds a URI to
  `http`'s grammar and a moment to `calendar`'s, and carries a span's
  context as `http`'s trace context, so an event needs neither `schema`
  nor `trace`. `typed` reads a type's
  schema through `schema`, and its formats by `codegen`'s widths. `log`
  passes each part of a line through `trace`'s scrubber, and quotes a text
  as `json` does. `wrangler` reads a Worker's Wrangler file through `toml`
  and `json`.
- **L2.** `webhook` checks the token Microsoft's Bot Framework sends under
  `openid`'s rules, behind its `id-token` feature. `gateway` reads Slack's
  error codes from `slack`, the one list `chat` reads too. `catalog` reads
  each message, and holds it to its
  language, through `messageformat`. `activitypub` checks a signature through `signature`.
  `contract`'s tests send a client it writes through `client`.
  `chat` writes a post through `markdown`'s chat profiles, signs a Teams
  bot in through `oauth`, reads what a chat sends in once `webhook` has
  vouched for it, a Teams bot's token as `openid`'s, and reads a Discord
  interaction from `gateway`'s.
- **L2, over `aws`.** `mail` names a refusal of Amazon SES's, and `llm` one
  of Bedrock's, by the error `aws`'s protocol reads, under its one alphabet
  and bound.
- **L3, over `store`.** `cache` keeps its values through `Kv`, and takes
  its turn to work one out by a lease of `store`'s. `audit` keeps its log
  through `Kv`, each entry written once with `set_if`.
- **L3, over `webhook`.** `store`'s `remote`, behind its feature of that
  name, signs and checks each request to a database another host holds,
  and each answer, as `webhook` signs and checks a Standard Webhooks
  delivery, and refuses a replay through its `Seen`.
- **L3.** `native`, what the native adapters share, reads `egress`'s
  policy and resolver behind its `policy` feature, and counts a server's
  clients by the range `ip` says each is. `egress-reqwest`,
  `egress-tokio`, `store-postgres` and `trace-grpc`, the native client
  `trace` sends gRPC through, use `native`.
- **L3, alone.** `open` hands a page of this machine to the platform's
  opener. It starts a process, so no core crate names it. `prompt` asks at
  a terminal and turns its echo off for a secret, which it keeps as
  `secret` does; a terminal is the operating system's, so no core crate
  names it either.
- **L3, on a process's own signals and streams.** `stop-tokio` waits for
  the signals a process stops by. `mcp-tokio` serves `mcp`'s session on a
  program's standard input and output, and stops by it.
- **L3, in an isolate of Workers.** `apart` runs a future by its own request,
  by a timer of `egress-fetch`'s, where several wait for one another on
  `lock`, `pace`, `cache` or `oauth`'s keys. It names none of them.
- **L3, over a database's crate.** `store-postgres-dialect` and
  `store-sqlite-dialect` hold what the backends over one database share.
  `store-postgres` and `store-spin` use the first; `store-sqlite`,
  `store-spin`, `store-d1`, `store-durable-object` and `store-js` the
  second. `store-d1`, `store-deno-kv` and `store-durable-object` use
  `store-js`, the glue they share.
- **L3, over `files`.** `claim` keeps a lock between processes in files,
  through their port. `daemon` writes the definition of a program that
  systemd, launchd or Task Scheduler keeps running through it too.
- **L3, over `pace` and `store`.** `queue` has a message tried again by the
  rule `pace` decides failed work by, and keeps its marks and its table
  through `store`, `sql` runs its statements and its migrations over it,
  and `workflow` keeps its instances in it, each under its lease, and
  tries a step again as `queue` does a message.
- **L3, over `pace`.** `mailer` sends what `mail` writes, and answers a mail
  that was not sent as a failure `pace` decides a try by.
- **L3, over `store`.** `signin` keeps a session, a sign-in under way and a
  limit's count in the store's keys and values, and `tuf` the last files of
  a repository it trusted.
- **L3, over `signin` and `mailer`.** `signin-mailer` sends the notices of
  the first through the second, so that neither names the other.
- **L3, over `queue`.** `webhook-sender` keeps each subscriber's webhooks
  in a queue of `queue`'s table, sends each through `egress` and signs it
  by `webhook`.
- **L3, over `store` and `schedule`.** `ledger` keeps which run of a
  scheduled job is due in a table of `store`'s SQL, and reads each job's
  instants from `schedule`.
- **Not over what its tests run over.** A rank counts a crate's tests,
  except where its row lists an adapter of its layer in `tested_over`: a
  dev-dependency on that adapter does not raise it, as what a test runs a
  crate over is no part of what it ships. The tests of `queue` run over
  `store-sqlite` and `store-spin`, and those of `sql`, `ledger` and
  `webhook-sender` over `store-sqlite`. A normal or a build dependency on
  one is counted.
- **L4, over `doctor`.** `testkit` fakes `doctor`'s `Check`, as it fakes
  every port below it.
- **Moth's features, over `moth-auth`, for its tests.** `moth-testkit`'s
  session for a test is proved through `moth-auth`'s admission.
- **L2, over a page.** `dom` reads a page's events for `shortcuts`,
  and its places, heights, focus and clipboard for `parts`. `leptos` holds both for
  as long as a part of a page lives.
- **Adapters and backends.** An adapter or a backend uses the component
  whose port it carries out, so it stands a rank above it. `aws-lambda`
  carries out Lambda's runtime API over `aws`'s payloads, and
  `store-dynamodb`, `store-forge`, `files-s3` and `files-forge` carry out
  `store`'s and `files`' ports over `aws`'s and `forge`'s requests. `egress-fastly` and `store-fastly-kv` are each in a
  workspace of its own. `crypto-native` uses `crypto-rustcrypto` for what
  neither of its libraries carries out, and `crypto-webcrypto` for what
  the host's WebCrypto does not.

No core crate names an adapter or a backend but as a dev-dependency, unless
its row in the table lists it: it takes the port, and whoever calls it hands
over what carries the port out.

`testkit`'s row lists two, each behind its own feature: `store-spin`, whose
`Bucket`, `Database` and `Server` its fakes are written against, and
`aws-lambda`, whose `Function` and `Serve` its fakes are written against.

No core crate names a host crate but as a dev-dependency, and no row can
allow it: a host crate starts a process, binds a runtime or runs on one
host, so a core crate that named one would no longer build for every host.

Two edges are not downward, and the table lists each:

1. Any component uses `testkit` and `cassette` as dev-dependencies, and
   the fuzz harness uses `testkit` as a dependency of its own, as it does
   `problem` and Moth, whose readers it runs: it is a program of tests that
   nobody takes. `testkit` is never any other kind of dependency, and
   `cassette` as any other kind keeps to its layer.
2. `crypto` uses `crypto-rustcrypto`, a rank above it, as a
   dev-dependency, to answer its vectors. The adapter is built on
   `crypto`, and cargo takes that circle from a dev-dependency alone.

What several components count alike is one component's, which each uses
from below. `backoff` holds the token bucket (`Rate`, `Bucket`) that
`pace` paces requests going out by and `store` limits requests coming in
by. `lines` holds `Measure`, the one way a length is counted as a limit
counts it.

The `lunarlight` crate stands above the five layers (ADR-0011). It names
every component of the root workspace but `testkit`, which only tests take,
and none of the host crates `native`, `stop-tokio`, `apart`, `open` and `prompt`,
which are no component. It re-exports each under its short name behind a
feature of that name, and names nothing else. Its features:

- A feature per layer, `base`, `values`, `engines`, `edges` and `proof`,
  turns on the layer's core crates and backends; a runtime adapter is a
  feature of its own.
- A component's feature turns on its crate alone. Each feature its crate
  makes optional, but its default, its fakes and the features below that
  reach across, is a part, `<component>-<part>`, which turns on the
  component and that feature: `webhook-sign` the signer of
  `lunarlight-webhook`, `messageformat-dates` ICU's dates.
- Every feature is on by default but the SHA-1 parts of the crypto
  crates, which a build names for a format that still asks for it. The
  adapters that need a runtime or a C library, `egress-reqwest`,
  `egress-tokio`, `trace-grpc`, `mcp-tokio`, `store-postgres` and
  `store-sqlite`, are named off wasm32 alone, so the default builds on
  every target.
- `problem` turns on the conversion of every component that is on, and
  `js` the `js` feature of each that has one.

The architecture test fails a component or a part it leaves out of any of
these lists, and one that a binding carries but leaves out of its default
or its layer's feature. The lists of the `lunarlight` crate are written
from the table and the components' manifests by `lunarlight-arch umbrella
--write`, and the test fails one that is not as written.

The bindings and the harnesses, which run the components to prove them (the
fuzz targets, and the probes that answer for Rust in TypeScript tests), stand
above it. They may use any component and the `lunarlight` crate, and none
uses them.

`c`, `python`, `wasm` and `wit` reach every engine through
`bridge`, the surface of JSON and bytes that a host which cannot call Rust
is a layer over, and stand a rank above it. `php` calls each crate's typed
API (ADR-0017).

Above the harnesses, the tools: programs a project that builds on
Lunarlight runs, made of components (`check`, `shots`,
`bundle`, `ask`). They may name any
component, and nothing names them.

Nothing else uses the `lunarlight` crate. `lunarlight-arch` is tooling
outside them: it uses no component but `testkit` and `cassette`, what
tests are written with, and `catalog`, which holds every crate's messages,
each in its tests alone, and `toml`, which it reads the manifests with, and
none uses it.

Each layer's components are described in a file of their own:

- [L0 base](.docs/spec/l0.md) and [what a text is read
  by](.docs/spec/l0-text.md): `secret`, `withheld`, `clock`, `rand`, `port`,
  `lines`, `glob`, `shown`, `backoff`, `named`, `number`, `ip`, `cbor`,
  `units`, `bytes`, `calendar`, `idna`, `encoding`, `unicode`, `lock`,
  `said`, `textmark`, `forges`.
- [L1 values](.docs/spec/l1.md), [those of HTTP](.docs/spec/l1-http.md),
  [those that read and write a written form](.docs/spec/l1-formats.md),
  [schemas and the code written from them](.docs/spec/l1-schemas.md),
  [versions, identifiers and URLs](.docs/spec/l1-names.md), [those that read
  an archive](.docs/spec/l1-archives.md), and [keys, signatures and sealed
  values](.docs/spec/l1-crypto.md): `http`, `socket`, `problem`, `locale`,
  `xml`, `json`, `yaml`, `toml`, `sse`, `version`, `codegen`, `schedule`,
  `csv`, `ident`, `gitconfig`, `re2`, `schema`, `typed`, `url`, `exposition`,
  `trace`, `cloudevents`, `tar`, `gzip`, `merge`, `directive`, `settings`,
  `crypto`, `crypto-rustcrypto`, `crypto-native`, `crypto-webcrypto`,
  `log`, `wrangler` and `vendors`.
- [L2 engines](.docs/spec/l2.md), [those that speak to
  services](.docs/spec/l2-services.md), [to clouds and
  registries](.docs/spec/l2-cloud.md), [to a
  forge](.docs/spec/l2-forge.md) and [to
  chats](.docs/spec/l2-chat.md), [those that read the
  web](.docs/spec/l2-web.md), [those that read what people
  write](.docs/spec/l2-text.md), [those of
  sign-in](.docs/spec/l2-signin.md), [those of an app in the
  browser](.docs/spec/l2-app.md), [those of a
  page](.docs/spec/l2-page.md), [the one of
  metrics](.docs/spec/l2-metrics.md), and [the one of an API's
  contract](.docs/spec/l2-contract.md): `slack`, `redact`, `openid`, `webhook`,
  `statement`, `messageformat`, `catalog`, `facts`, `markdown`, `aws`, `aws-lambda`,
  `feed`, `signature`, `oauth`, `codeowners`, `hls`, `ci`, `oci`, `sigstore`,
  `mail`, `gateway`, `forge`, `config`, `llm`, `llm-workers`, `llm-spin`, `token`,
  `webpush`, `ical`, `webauthn`, `session`, `registry`, `crawl`, `jsonld`,
  `translate`, `mcp`, `browser`, `prose`, `spa`, `client`, `shortcuts`,
  `parts`, `dom`, `leptos`, `promql`, `contract`, `activitypub` and `chat`.
- [L3 edges](.docs/spec/l3.md), [those that keep
  data](.docs/spec/l3-storage.md), [the one that keeps
  files](.docs/spec/l3-files.md), [those that carry an application's
  work](.docs/spec/l3-work.md), and [sign-in](.docs/spec/l3-signin.md): `egress`, `native`, `trace-grpc`, `stop-tokio`, `apart`, `mcp-tokio`, `open`, `prompt`, `pace`, `store`, `cache`,
  `store-js`, `store-postgres-dialect`, `store-sqlite-dialect`, `audit`, `files`,
  `files-std`, `files-s3`, `files-r2`, `files-forge`, `claim`, `claim-std`,
  `daemon`, `daemon-std`, `queue`,
  `sql`, `ledger`, `workflow`, `mailer`, `signin`,
  `signin-mailer`, `tuf`, `webhook-sender`.
- [L4 proof](.docs/spec/l4.md): `testkit`, `cassette`, `doctor`.

### 2.3 Bindings

A binding carries a component where Rust is its engine in that language.
Where the module does, the component's TypeScript package hands its work
over whenever the module loads at the package's own version, and answers
with its own code otherwise. Where the extension does, its classes answer
for the component, and a component it does not carry has no PHP of its
own.

Every binding is glue. PHP's extension, whose classes are PHP's API, is
glue over each crate's typed API, and calls a port only PHP can answer as
the crate calls its port (ADR-0017). Every other binding is glue over
`bridge`, and a port only its host can answer is asked through the
bridge's question loop.

No credential crosses the bridge as text. A key, a token, a value a
redactor knows or a gate looks for, a value learned, a header that carries
one and a URL that does are each a `Secret` handle of the bridge's. It is
in the list of secrets a call is lent beside its request, whose JSON names
each by its place there: `{ "secret": 0 }`, or a text in pieces,
`[{ "plain": … }, { "secret": 0 }]`.

A credential an operation makes or takes out leaves the same way: a
minted token, a one-time code, a session id, what a redactor takes out of
a text and a value's spellings are each a `Secret` handle beside the
answer's JSON, which names it by its place. A spelling is made from the
secret it spells, so it keeps its name, its hosts and its expiry.

A host that holds the bridge's handles lends them, as C
does; one that has none of its own, JavaScript's and Python's, hands each
value in a list beside the request, and the glue holds it as a handle from
there, so no credential is written into the JSON either way.

| Component | TypeScript | PHP (`ext-lunarlight`) | wasm module | C ABI | Python | Go | Swift | JVM | Why |
|-----------|------------|-------------------------|-------------|-------|--------|----|-------|-----|-----|
| `redact` | package | yes | yes | yes | yes | package | package | package | An engine: what it misses is a leaked credential, so one implementation answers wherever it loads. |
| `openid` | package | yes | yes, with `openid` | yes, with `openid` | yes, with `openid` | package | package | package | An engine: what it accepts is a forged sign-in. In the module it is a part of its own, `openid`, so a Worker that verifies vendors' deliveries carries no rules of a token. |
| `webhook` | package | yes, with `webhook-sign` | yes, with `auth`, or with `webhook-id-token` and `webhook-sign` | yes, with `webhook-id-token` and `webhook-sign` | yes, with `webhook-id-token` and `webhook-sign` | package | package | package | An engine: what it accepts is a forged delivery. Signing is a part of its own, `webhook-sign`, so a build that only verifies carries no signer. In the module the check of the Bot Framework's token, and an ID token taken once as a delivery, is one too, `webhook-id-token`, over `openid`; the extension carries both with `webhook`. |
| `statement` | package | yes | yes | yes | yes | package | package | package | An engine: every reader of every bank's dialect, written once. |
| `messageformat` | package | yes | no | yes | yes | package | package | package | An engine: two syntaxes, one validator and CLDR's plural rules. In TypeScript the package is the engine on its own, and the module carries no glue for it. The `placeholder` module is Rust alone, so its vectors (`placeholder/`) are the crate's only. |
| `locale` | package | yes | no | yes | yes | package | package | package | The registry's and CLDR's data, read one way. In TypeScript it is small and fast on its own, and crossing into the module would cost more than the work. |
| `secret` | package | yes | no | yes | yes, the hosts a secret is bound to | package | package | package | Values, small in TypeScript: crossing into the module costs more than the work. In PHP the extension is the one implementation, as it is of every component PHP has. In Python and in Go it is a package of the language's own, and no binding carries a secret. The Python extension and the C ABI read the hosts one is bound to, which are no secret: an A-label is read with IDNA's tables, and neither package holds any of them. |
| `clock` | package | yes | no | no | no | no | no | no | Values, small in TypeScript: crossing into the module costs more than the work. In PHP the extension is the one implementation, as it is of every component PHP has, and its `Clock` is asked as PSR-20's is, so one class of an application's can be both. |
| `shown` | package | yes | no | no | no | no | no | no | Values, small in TypeScript: crossing into the module costs more than the work. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `backoff` | package | yes | no | no | no | no | no | no | Values, small in TypeScript: crossing into the module costs more than the work. In PHP the extension is the one implementation, as it is of every component PHP has, and a breaker and a bucket are told the time by a clock, its `Clock` or PSR-20's. |
| `crypto`, `crypto-rustcrypto` | package | yes | no | no | no | no | no | no | Values, small in every language: in TypeScript crossing into a binding costs more than the work. In PHP the extension is the one implementation, as it is of every component PHP has: its hashes, HMACs and digests are the crate's, a signature is made and checked and a value sealed with aws-lc as a native process does it, and the sealed box, an agreement on P-256 and a push message with `crypto-rustcrypto`, as `crypto-native` hands them on, and a PKCS#12 bundle with `crypto-rustcrypto` too, behind that adapter's own feature; a key is held as the crate holds it, in a secret no printer of PHP reaches. |
| `http` | package | yes | no | yes, byte ranges | yes, byte ranges | package | package | package | Values, small in every language: in TypeScript crossing into a binding costs more than the work. In PHP the extension is the one implementation, as it is of every component PHP has: a header's value, a credential, a cookie, a jar's sessions and a form are held as `secret`'s secrets no printer of PHP reaches, a jar is told the time by a clock, its `Clock` or PSR-20's, and a byte's position past PHP's integers is its decimal digits. The bindings carry the byte ranges alone, the part of `http` the bridge carries: a client of a language's own seeks, and must hold what came back to what it asked for as every language does. |
| `cloudevents` | package | yes | no | yes | yes | package | package | package | An event is a few kilobytes read or written once for each message, which crossing into the module costs more than. In PHP the extension is the one implementation, over the crate itself, and a message's headers are `http`'s. Over the bridge an event crosses as its parts, whose data is the text that writes it, and a package hands over the headers of the event alone, so no credential crosses. |
| `json` | package | yes | no | no | no | no | no | no | A document is read, edited or written once for each file or message, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `problem` | package | yes | no | yes | yes | package | package | package | Values, small in every language: in TypeScript crossing into the module costs more than the work. In PHP the extension is the one implementation, as it is of every component PHP has. The C ABI and Python carry it so a host writes a problem's document, its exit code and a retry's wait as every language does, and Go's package is a layer over it. |
| `trace` | package | yes | no | yes | yes | package | package | package | Traces, metrics and logs, a few attributes told of each piece of work: in TypeScript crossing into the module costs more than the work, and a Worker is a target, so the package is the engine on its own. The extension carries it over the crate, each text through its redactor; the C ABI and Python carry it over the bridge, each text through the bridge's redactor, the host telling the time and handing the random bytes of each span, and Go's package is a layer over the C ABI. A collector's address and headers cross the C ABI as secret handles, and come back as them. |
| `activitypub` | package | yes | no | no | no | no | no | no | Requests and answers and documents: a few kilobytes read or written for each message, which crossing into a binding costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `gateway` | package | yes | no | no | no | no | no | no | Sessions that answer each frame with the effects to carry out: a few kilobytes read for each message, which crossing into a binding costs more than. In PHP the extension is the one implementation, as it is of every component PHP has; the drivers over a socket are Rust's alone. |
| `mail` | package | yes | no | no | no | no | no | no | Messages written, a dialogue and a provider's requests: a few kilobytes read or written for each message, which crossing into a binding costs more than. In PHP the extension is the one implementation, as it is of every component PHP has; `deliver`, over a connection, is Rust's alone. |
| `oauth` | package | yes | no | no | no | no | no | no | Requests and answers, tokens and documents: a few kilobytes read or written for each message, which crossing into a binding costs more than. In PHP the extension is the one implementation, as it is of every component PHP has: a request and an answer are `http`'s, a client a callable that sends a request and answers its response, and every credential a `secret`'s secret no printer of PHP reaches. |
| `forge` | package | no | no | no | no | no | no | no | Requests and answers, sessions and documents: a few kilobytes read or written for each message, which crossing into a binding costs more than. |
| `cassette`, `doctor` | package | yes | no | yes | yes | package | package | package | Formats a test or a tool in any language writes and reads, a report rendered once for each run and a cassette read once for each test, which crossing into the module costs more than. The C ABI and Python carry them over the bridge: a recorder asks the host's own client to send through the question loop, and every secret a report or a request holds is lent beside it. The extension carries them over the crates: a request and an answer are `http`'s, a recorder's client a callable the crate's client port calls, and a secret stays `secret`'s. |
| `egress` | no | yes | no | yes | yes | package | package | package | Where a connection may be made, judged once for each connection, before it is dialled. A host that dials for itself asks the C ABI, its resolver answering through the question loop, as Go's package and Python's do; a TypeScript host's `fetch` dials and resolves for itself. PHP's extension carries the policy, and a WebSocket that `egress-tokio` opens under it, each call blocking (ADR-0013). A tunnel's proxy head is Rust's alone. |
| `egress-tokio` | no | yes | no | no | no | no | no | no | The WebSocket a native process opens under the policy, which PHP's extension carries with each call blocking on a runtime of its own (ADR-0013). TypeScript's host opens its own; every other connection of the adapter, a request or a stream, is Rust's alone. |
| `config` | package | yes | no | no | no | no | no | no | Text read where the application is: a configuration a person wrote, read once or edited a value at a time. The package answers the vectors with its own code. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `codegen` | package | yes | no | no | no | no | no | no | Names, literals and lines written a few at a time by a generator that runs once for each build, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has, and a generator reads a schema's documents through `schema` inside it, which PHP is given no classes of. |
| `schedule` | package | yes | no | yes, with `zones` | yes, with `zones` | package | package | package | A schedule or a window is read once from a configuration and asked a few times for each job or each message held back, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has, and the zones are read from the time zone database it carries, so every machine reads the same rules. Every binding carries it, as it carries every component of the bridge; a zone is read from its file, and with `zones` by its name from the database the build carries. |
| `yaml` | package | yes | no | no | no | no | no | no | Text a person wrote, read once or edited a value at a time, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `toml` | package | yes | no | no | no | no | no | no | Text read where the application is: a manifest or a settings file a person wrote, read once or edited a value at a time, and a string written into one. The package answers the vectors with its own code. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `sse` | package | yes | no | no | no | no | no | no | An event stream is read a chunk at a time as it arrives, and an event written once for each message a server sends, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `socket` | package | yes | no | no | no | no | no | no | A frame is read a chunk at a time as it arrives, and written once for each message sent, which crossing into a binding costs more than; a Worker's `WebSocket` is the host's, and the package is the values a server that frames its own bytes takes. In PHP the extension is the one implementation, as it is of every component PHP has, and it carries what its socket receives besides (ADR-0013). The ports are Rust's alone. |
| `ip` | package | yes | no | no | no | no | no | no | Addresses and ranges, a few bytes read for each request or each entry of a list, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `idna` | package | no | no | no | no | no | no | no | A label is a few dozen characters, checked against tables once for each name, which crossing into a binding costs more than. The package holds the checks of a label and UTS #46's mapping: what `secret` asks of a host on a list, `schema` of a host name in any script and `url` of a host past ASCII. |
| `named` | package | yes | no | no | no | no | no | no | A tool refuses a name it does not know with the name that was meant, once for each mistake, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. The macro that finds a name in a closed set is Rust's alone. |
| `cbor` | package | yes | no | no | no | no | no | no | A passkey's key, an attestation or an extension is a few kilobytes read once for each ceremony, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `bytes` | package | no | no | no | no | no | no | no | A structure's bytes read big-endian are a few bytes read once for each structure, which crossing into a binding costs more than. The package of that name is the crate's twin alone, and reads a structure with `ByteReader`, which refuses through the caller's own refusal. What the other packages share, internal to them, is the package `shared`, the twin of no crate: each of its helpers answers as the crate whose part it is does. |
| `unicode` | package | no | no | no | no | no | no | no | What Unicode says of a character is asked a character at a time, many times for each text, which crossing into a binding costs more than. The package holds the crate's tables once, each an export of its own, with their readers: the classes, a capital's small letter, the clusters of UAX #29 and the columns of a text. The packages that ask any of it ask it there, never the engine's `\p{…}` or `Intl.Segmenter`, which answer by the runtime's Unicode. Python, Go, Swift and the JVM hold the classes `secret` reads in `secret`'s own package. |
| `encoding` | package | no | no | no | no | no | no | no | A key, a digest or a part of a URL is a few bytes written as text or read back once for each value, which crossing into a binding costs more than. The package of that name is what the other packages share, as `shared` is: each writes and reads base64, hexadecimal and percent-encoding through it, and it answers the vectors with its own code. PHP's classes of `crypto` and `http` hand on the spellings the extension carries. |
| `glob` | package | yes | no | no | no | no | no | no | A glob is a few dozen bytes read once from a configuration, and matched against each path or name a walk or a request hands over, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `lines` | package | no | no | no | no | no | no | no | A text is indexed once and asked for a line or a column a place at a time, and measured once for each field held to a limit, which crossing into a binding costs more than. |
| `pace` | package | no | no | no | no | no | no | no | A pace, a retry or a breaker wraps the caller's own sender and works out a few numbers for each request it sends, which crossing into a binding costs more than. |
| `calendar` | package | no | no | no | no | no | no | no | A date is three numbers, counted once for each date read, checked or stepped through, which crossing into a binding costs more than. |
| `units` | package | yes | no | no | no | no | no | no | A size, a length of time or a rate is a number and a unit, a few bytes read or written for each limit or each figure shown, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `csv` | package | yes | no | no | no | no | no | no | A file a person uploads or downloads, read once or written a row at a time, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `merge` | package | yes | no | no | no | no | no | no | Two maps or two texts merged over what both started from, a few kilobytes settled key by key or line by line, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `schema` | package | no | no | no | no | no | no | no | A contract read once and many values checked against it, each a few kilobytes, which crossing into a binding costs more than; a generator reads the types in its own language. |
| `url` | package | no | no | no | no | no | no | no | A URL is read once for each request or link, a few hundred bytes, which crossing into a binding costs more than. The package carries the crate's parser, state for state, so its answer is the same in every runtime, and reads a host past ASCII through `idna`. |
| `ident` | package | yes | no | no | no | no | no | no | An identifier is a few dozen characters a form or a file hands over, read once for each field, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `token` | package | yes | yes, with `auth` or `token` | yes | yes | package | no | no | Sign-in (ADR-0015): one answer in production, so the module mints and reads tokens and one-time codes and the package can require it. Elsewhere in TypeScript a token is a few hundred bytes, made or read once for each request, which crossing into a binding costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. Every binding carries it, as it carries every component of the bridge, so a language with no implementation of its own mints and reads with the engine; every key, token and code crosses as a secret, and one it makes comes back as one. |
| `webpush` | package | yes | no | no | no | no | no | no | A push is one request, written once for each message, which crossing into a binding costs more than; the package signs and seals with its `crypto-rustcrypto`, as the crate does through its ports. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `ical` | package | yes | no | no | no | no | no | no | A calendar file is read once or written once for each feed or invitation, from a few hundred bytes to a few megabytes, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `version` | package | no | no | no | no | no | no | no | What a dependency bot's pull request proposes, read from its title (`Bump`) and its commit message (`Bumps`), a few hundred bytes or a few hundred kilobytes read once for each pull request, which crossing into a binding costs more than; the package carries the titles, the patterns a configuration writes for them and the messages (`bump/`, `pattern/` and `message/`), and reading, ordering and stepping versions are the crate's. |
| `webauthn` | package | no | yes, with `auth` or `webauthn` | yes | yes | package | no | no | Sign-in (ADR-0015): one answer in production, so the module begins and checks the ceremonies and the package can require it. In TypeScript elsewhere a registration or a sign-in is a few kilobytes read once, which crossing into a binding costs more than. Every binding carries it, as it carries every component of the bridge, so a language with no implementation of its own checks a passkey with the engine. Apple's App Attest, Android's key attestation and the metadata they are read from are not carried by the bridge. |
| `session` | package | no | yes, with `auth` or `session` | yes | yes | package | no | no | Sign-in (ADR-0015): one answer in production, so the module draws ids, judges a session's standing and checks a request's origin, and the package can require it. In TypeScript elsewhere each is a few bytes, once for each request, which crossing into a binding costs more than. Every binding carries it, as it carries every component of the bridge; a cookie's id and a form's tokens cross as secrets. |
| `ci` | package | yes, `id_token`, `inert_json` and the log | no | no | no | no | no | no | Its parts are carried apart. The run's ID token (`id_token`) and JSON on one line of a log, within `json`'s limits or ones the caller sets (`inert_json`, `inert_json_within`): the TypeScript package and PHP's extension, as a job in any language asks for its token in one request and writes what it found to its log. A log written in pieces, a secret's masks, a step's outputs, an annotation and a summary: both as well, each pure strings worked out in a few microseconds for each line, and the TypeScript doctor package writes its annotations and its summary with them. The pieces of a line, inert text, a line continued and inline text (`inert/`, `continuing/` and `inline/`): the TypeScript package alone. What a job's variables say of its run, a workflow or an action's `action.yml` read (`workflow`), and GitHub Actions' results service: Rust alone, their vectors the crate's (`CRATE-ONLY.md`). Each is a few kilobytes read once, which crossing into a binding costs more than. |
| `codeowners` | no | yes | no | no | no | no | no | no | A file read once for a repository and asked a path at a time. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `crawl` | package | yes | no | no | no | no | no | no | A robots.txt is read once for each site a crawl visits and asked a path at a time, and a sitemap is read or written once for each crawl, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `jsonld` | package | yes | no | no | no | no | no | no | A page is read once for each visit to it and a block written once for each page served, each a few kilobytes, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `xml` | package | no | no | no | no | no | no | no | The HTML reader alone, which `jsonld` reads a page with: a page is read once for each visit to it, a few kilobytes, which crossing into a binding costs more than. The package carries the reader, `unescape`, the names HTML gives characters and `HtmlEscape`, and answers the vectors of `html/`; reading XML is Rust's alone. |
| `mcp` | package | no | no | no | no | no | no | no | A message of a few kilobytes is read and answered once for each request of a client, which crossing into a binding costs more than. |
| `browser` | package | no | no | no | no | no | no | no | A run is a few commands for each page and waits on the browser between them, which crossing into a binding costs more than. |
| `said` | package | no | no | no | no | no | no | no | An id, a few arguments and a sentence, made once for each message, which crossing into a binding costs more than. The extension's errors carry the ones the crate made. |
| `textmark` | package | no | no | no | no | no | no | no | A text is marked once, by the tool that writes a catalog, and a page read once for each picture of it, which crossing into a binding costs more than. The package is for the script that reads a page where it is. |
| `prose` | package | yes | no | no | no | no | no | no | A label, a message or a key is a few dozen characters, asked once for each text a tool reads and many thousands in a run, which crossing into the module costs more than. In PHP the extension is the one implementation, as it is of every component PHP has. |
| `parts` | package | no | no | no | no | no | no | no | What a page's parts answer a key and a scroll with, many times a second, where the page is. In TypeScript the package is small, and crossing into the module would cost more than the work. No server has a focus. |
| `shortcuts` | package | no | no | no | no | no | no | no | A press of a key is answered where the page is, in the time between it and what it does. In TypeScript the package is small, and crossing into the module at each press would cost more than the work. No server has a keyboard. |
| `hls` | package | no | no | yes | yes | package | package | package | A playlist is read once for each fetch of it and rewritten once for each one served, from a few kilobytes to a few megabytes, which crossing into the module costs more than in TypeScript. Every binding carries it, as it carries every component of the bridge: a language with no reader of its own reads a playlist in the one reading every language shares, as the player of a phone does when it rewrites a playlist to play what is on the device. |
| every other component | no | no | no | no | no | no | no | no | Rust only (ADR-0007). |

A TypeScript package with no module to hand its work to is pure TypeScript,
and answers the same vectors as the crate. A package that signs or checks
with a key reads that key with the `crypto` package, as the crate reads it
with `crypto`, so a key is refused for the same reason in both languages.

The `crypto` package reads keys, names algorithms and makes and checks a
password's hash, and is pure code. Every signature is made and checked in
the `crypto-rustcrypto` package, the one place that asks WebCrypto, which
agrees keys, seals push messages and seals a value at rest too. The sealed
box is Rust's alone (L1 `crypto`).

In PHP the extension carries `crypto` over its crate, so:

- a hash, an HMAC and a digest are computed by the code every other
  language is held to;
- a signature is made and checked, a key drawn, and a value sealed, agreed
  and opened by `crypto-native` and `crypto-rustcrypto`;
- DER, PEM, a JWK, a JWK set, a JWS, a COSE key and an X.509 certificate
  are read and written by the crate's own readers and writers;
- a chain of certificates is checked by its own rules;
- a VAPID token is signed and a password's hash made and checked as the
  crate does both;
- behind `crypto-rustcrypto`, a certificate and its key are written in a
  PKCS#12 bundle, and read from one, as the adapter does both.

Each feature of the module has a size budget, gzipped, and
`bindings/wasm/vectors.sh` fails a build that is over its own.

No engine panics on purpose, and a panic does not cross a binding's
boundary: it is a failure of kind `fault`, the bridge's `Failure::FAULT`,
in every language.

- **C.** The C ABI catches it and answers it as a failure whose message
  quotes nothing the panic said, and its panic hook writes nothing of a
  panic within a call, handing any other to the hook that was there before
  it.
- **The module.** It cannot unwind, so a panic there traps, and a
  TypeScript package throws its `Fault` for the trap.
- **The component.** It traps as the module does, and its host ends the
  instance. Its panic hook writes nothing.
- **The extension.** It throws an `Error` whose message is that one. Each
  handler it writes catches a panic itself, and the `Error` ext-php-rs
  throws for a panic it catches in a handler of its own is said again in
  those words as it is thrown.

The extension's panic hook writes nothing of a panic of its own, where
Rust's own writes the payload to standard error. Any other panic of the
process, on a thread PHP runs no request on or within a function another
extension registered, it hands to the hook that was there before it, so
code beside the extension is told of its panics as it would be without
it.

How each is built, what it holds and what a package over it adds is in
[the bindings](.docs/spec/bindings.md): PHP, C, WIT, Python, Go, Swift, the
JVM, and TypeScript and Workers.

---

### 2.4 Moth, the framework above the kit

Moth is an application framework made of the components: an application
declared once, its routes, jobs, queues, webhooks, commands, ports and
config, runs natively, on Cloudflare Workers, on any host of `wasi:http`
components, on Spin, on Fastly Compute and on AWS Lambda. It is optional,
and written in Rust only.

Its core and its feature crates keep the kit's rules, building for both
wasm32 targets with no runtime; only its host crates, and the crates the
hosts of one runtime share, name one. Its crates
turn the `problem` feature on by default, since an application answers
each error as a problem, and keep it optional (2.1 principle 5).

Each of its crates names in its row of the architecture table the outside crates
it may use, and no crate of the kit, binding, harness or tool names a
crate of Moth, but the fuzz harness, which runs its router (2.2, exception 1).

Its core, its feature crates, the crates its hosts share, its host
crates and its derives are the five `moth` lines of 2.2's diagram, above
the five layers and beside the umbrella. Each names the components and
adapters of the five, a feature crate names `moth` too and a host the
feature crates whose ports it gives, and none names the umbrella, a
binding, a harness or a tool.

A crate the hosts of one runtime share, `moth-wasi-http` for `wasi:http`,
stands below them on a line of its own, so that each host names it and no
host names another. It reaches the runtime's bindings as its hosts do, so
it is a host crate, built for their target, and names no host.

`moth-cli`, a tool that drives an application, stands on the hosts' line
to name the feature crates whose commands it runs, `moth-sql`'s migrations
and `moth-queue`'s letters. It names no runtime and builds for both wasm32 targets as a
core crate does. `moth new`'s project is written through the files port.

Each is published as a component is, as `lunarlight-` and its name:
`lunarlight-moth`, `lunarlight-moth-sql`, `lunarlight-moth-tokio` and so
on, and this specification calls each by its name alone. Its design is in
[.docs/spec/moth.md](.docs/spec/moth.md), and why it is so in
[ADR-0012](.docs/adr/0012-moth-a-framework-above-the-kit.md).

## 3. Repository layout

[.docs/layout.md](.docs/layout.md) maps the repository: where each crate,
binding, package, vector and tool lives.

## 4. Quality bar

- `just ci`: fmt, clippy (pedantic), nextest with the arch tests in it, the
  doctests, line coverage, the suite on the MSRV toolchain, the wasm32 builds
  (each core crate's `js` feature, and the `lunarlight` crate by its layers and
  by default, among them), deny and cargo audit, typos, lychee, markdownlint,
  the line cap, gitleaks, the sign-offs, actionlint + zizmor + shellcheck over
  the workflows and scripts, the scripts' own tests, and vectors in every
  implementation `vectors/run.sh` finds: the crate, the bridge, the C ABI, the
  TS package and the module. CI runs the same, the vectors of the extension, the
  Python packages, the Go module, the Swift package and the JVM packages
  beside what each builds on, the mutants, and each of Moth's hosts built for the target it runs on (2.4), as `just moth-hosts` does.
- `lunarlight-files-std`'s tests and clippy run on Windows too, in `ci`'s
  `windows` job, where a change reaches the crate or one it builds from: its
  walk of a directory off Unix is held there to what Windows itself answers.
  `lunarlight-open`'s, `lunarlight-claim-std`'s and `lunarlight-daemon-std`'s
  run there beside them, and `lunarlight-stop-tokio`'s,
  `lunarlight-mcp-tokio`'s and `lunarlight-prompt`'s.
- The gate is the kit's reusable workflows, which any project calls pinned by
  commit; `kit.yml` holds each to `examples/ci` and to twins that each break one
  tier at the step that checks it. The release train, `kit-train.yml`, is one of
  them, held to the same Rust project in dry runs. The tools' pins, each a
  version and a SHA-256, are in `.github/tools.json`.
- A batch is pushed to `main`, and the gate runs on each push: `ci`,
  `php`, `python`, `security`, and `kit` where the push changes its paths,
  each job held against the last commit of `main` where it passed, so what
  one push leaves red is asked again of the next until a run passes. A
  push that lands the very commit a pull request's run passed on asks again
  only what `main` left red before it (`landed.py`). CodeQL,
  SonarCloud, the Scorecard and the fuzz targets a change reaches run on
  the same pushes, the nightly runs are on `main`, and Dependabot's
  updates are made against it. The `ci-red` issue lists each watched
  workflow whose latest run on `main` is red, until it is green again.
- Line coverage: 100% of the lines the host compiles, over every crate, the
  architecture tooling included. The glue that compiles for wasm32 alone is
  held by its mutants in its own host, and a function of it with no mutant
  is named, with what runs it, in `.cargo/mutants-wasm.toml`.
  `ext-lunarlight`'s own code is held to the same floor in `php.yml`, the
  lines its PHP suite runs through the library `cargo llvm-cov` built
  (`php-ext.sh coverage`); the crates it reaches are measured where they
  are. `lunarlight-native` is held so in `python.yml` (`python.sh
  native-coverage`). The other languages' own code is held to the same
  floor by a tool of each: the PHP package's adapters by PHPUnit
  (`php.yml`, the kit's PHP tiers), the Python packages by coverage.py
  (`python.sh coverage`), the Go module's statements by `go test`
  (`go.sh coverage`, its tests' reader of the vectors aside), and the JVM
  packages by JaCoCo over every project's tests at once (the build's
  `coverage`, an engine's module aside, which is the Rust code compiled).
- Mutation testing: `cargo-mutants` over every crate, the architecture
  tooling included, with no surviving mutant. CI mutates what a pull
  request changed against its base, and the whole workspace, with every
  mutant of the TypeScript packages, over a week of nightly runs. A push's mutants converge: each push takes its own
  change and what earlier pushes left unproven, up to what the shards
  test, and a carried mutant keeps the tier red until a run proves it.
  It is the one gate `just ci` leaves out, because it is too heavy to run
  before every push; `just mutants` runs it. Every skip is in `.cargo/mutants.toml`, with its reason.
  `ext-lunarlight` is mutated the same way in `php.yml`, each mutant the
  library built again and its PHP suite run with it, a push's through the
  ledger `extension-mutants-ledger` and every one over a week of nights;
  its skips are in `bindings/php/.cargo/mutants.toml`.
  `lunarlight-native` is mutated so in `python.yml`, each mutant the
  library built again and every Python package's tests run with it; its
  skips are in `bindings/python/.cargo/mutants.toml`. The other languages
  are mutated by a tool of each, with no surviving mutant: the PHP
  package's adapters by Infection, every one on each run (`php.yml`); the
  Python packages by Cosmic Ray (`python.yml`), with the skips of
  `packages/python/mutants.toml`, the Go module by gremlins
  and the JVM packages by PIT (`mutants.yml`), a change's in shards and
  every one over a week of nights (`whole.yml`).
- Code behind an optional feature is held to every gate: the suite, clippy,
  coverage and the mutants run with all features.
- The arch tests hold every workspace to 2.1, its manifests, the vector
  format and schema, the README's table of each component's kinds of case
  and the schema written from each row, the numbers and names every
  language's reader reads alike, and every version written by hand (in a
  manifest, a `package.json`, a `composer.json` and its requirement of the
  extension) to the root manifest's.
- A vector runner reads its whole directory, files added later included, so no
  vector can be skipped by being left off a list.
- No tracked file is longer than 1000 lines.
- No secret in any commit (gitleaks), no open SonarCloud issue, and an
  OpenSSF Scorecard, as the other public repos have. SonarCloud analyses the
  repository itself, so no coverage is uploaded to it; the floor above is
  what holds coverage.
- Every commit is signed off, and the hand pins of the CI tools are checked
  weekly for a newer release.
- Fuzz targets: [.docs/spec/fuzz.md](.docs/spec/fuzz.md) lists each of
  them and what it holds. The `fuzz` workflow runs each of them every
  night, from the inputs the nights before kept, and an input that takes
  longer than 30 seconds is a finding as a panic is.

## 5. Adoption (outside this repo, after each component's 0.1)

A project takes one component at a time. Each migration is its own PR in that
project's repository, and it lands only when that repository's existing tests
pass unchanged. Where a behaviour differs, the component gains a vector for it,
or the project records why it diverges.

## 6. Decisions taken by default (change them here if wrong)

- Lockstep versions during 0.x.
- `problem` is optional everywhere (a feature), never a hard dependency.
- `jiff` for time, aws-lc + rustls for TLS, `quick-xml` for XML, `aho-corasick` + `regex`
  for redaction, `serde_json` for values.
- No `async-trait` anywhere.
- Statement amounts are `i64` minor units + an ISO 4217 code, never floats.
