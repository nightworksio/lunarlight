# Lunarlight — TODO, P9.64 on: what adoption needs (agent: per item)

Part of [TODO.md](../../TODO.md), beside [P9.1 to P9.63](features.md). The
boxes are found by number, as `grep -rn 'P9.70' TODO.md .docs/todo` finds
them.

What three projects that build on Lunarlight need before each can move onto
it whole: a forge bot, a translation tool, and a media-stack manager with its
plugins; then what an API's clients and a server need. TODO.md's order says
which is taken when; each box earns its place by P8's rule.

- [ ] **P9.64 `forge`: the rest of a forge's REST.** (agent:
      `lunarlight-extractor`, L) Tags, milestones, deployments, packages,
      a workflow's runs started again, merge queues, Actions variables,
      security alerts, an owner's events and the issue events of a
      webhook, for GitHub, GitLab and Forgejo where each has them,
      sans-IO, in the crate and its TS twin, with vectors.
- [ ] **P9.65 `chat`: what a bot does besides posting.** (agent:
      `lunarlight-extractor`, M–L) A post edited, deleted, pinned and
      unpinned; a channel's history read back to find a marker; the
      commands and button presses a chat service sends in, each checked
      as `webhook` checks a delivery; and the Bot Framework's bot, in the
      crate, with vectors.
- [ ] **P9.66 `mail`: Gmail's API.** (agent: `lunarlight-extractor`, S)
      A message sent through Gmail's API beside the other vendors, in
      the crate and its TS twin, with vectors.
- [ ] **P9.67 `llm`: three more vendors.** (agent:
      `lunarlight-extractor`, M) TypeSafe, Workers AI and Spin's model
      calls beside Anthropic, OpenAI, Gemini and Bedrock, with vectors.
- [ ] **P9.68 `schedule`: weekly windows.** (agent:
      `lunarlight-extractor`, M) Quiet hours on chosen weekdays, a whole
      day at a weekend, and windows joined into one, across a change of
      offset, in the crate and its TS twin, with vectors.
- [ ] **P9.69 `oauth`: a device's grant and a token revoked.** (agent:
      `lunarlight-extractor`, S–M) RFC 8628's device authorization and
      RFC 7009's revocation, as requests and answers, in the crate and
      its TS twin, with vectors.
- [ ] **P9.70 `version`: the bump a pattern names.** (agent:
      `lunarlight-extractor`, S) A pattern a configuration writes for a
      bot's title, with `{package}`, `{from}` and `{to}` taken out of it,
      and the size of the bump, in the crate and its TS twin, with
      vectors.
- [ ] **P9.71 `crypto`: codecs, a key set written, and two backends.**
      (agent: `lunarlight-extractor`, M) Standard base64 and hex beside
      base64url; a `JwkSet` written as well as read; and backends on
      ring, on aws-lc-rs and on WebCrypto beside `crypto-rustcrypto`, each
      passing the same suite and vectors.
      Decided (2026-12-15): beside the TypeScript package, a Rust crate
      for wasm32 carries out crypto's ports over the host's WebCrypto
      (`crypto.subtle`) and passes the Rust conformance suite and the
      vectors inside workerd, so a Worker signs and seals through its
      platform's WebCrypto.
      It hands ChaCha20-Poly1305 and ML-DSA, which WebCrypto lacks, to
      the RustCrypto backend it holds, so it meets the whole Sealer
      contract; TypeScript's crypto has `readCoded`, the twin of
      `Coded::read`.
- [ ] **P9.72 `store-spin`: SQL.** (agent: `lunarlight-extractor`, S–M)
      Spin's SQLite reached through the `Sql` port beside its key-value
      store, with the conformance suite.
- [ ] **P9.73 Fastly's HTTP and Lambda's runtime.** (agent:
      `lunarlight-extractor`, M each) An `egress-fastly` adapter over
      dynamic backends, and an adapter that runs a handler under AWS
      Lambda's runtime API over P9.38's payload; each an adapter crate,
      never a dependency of a core crate.
- [ ] **P9.74 `schema`: JSON Schema.** (agent: `lunarlight-extractor`,
      L–XL) A document checked against a JSON Schema (2020-12), with the
      keyword set it takes stated and the rest refused, and the official
      test suite as vectors. A stated subset (`$ref` relative to its file,
      `oneOf` with `const`, nullable, `additionalProperties`) read into
      one type model: struct, tagged and untagged union, alias, optional,
      map, and a field left out told apart from one that is null. Two
      contracts compared as a value: what was added, removed or changed,
      and whether a change breaks a client. In the crate and its TS twin.
- [ ] **P9.75 `config`: TOML edited in place.** (agent:
      `lunarlight-extractor`, M) A key set, added or removed in a TOML
      file with every other byte kept, as `config` edits .env and INI
      files, in the crate and its TS twin, with vectors.
- [ ] **P9.76 git's config.** (agent: `lunarlight-extractor`, S) git's
      config format read: sections, subsections, includes left to the
      caller, a remote's URL and the user's identity, in a crate or
      `config`'s module, with vectors.
- [ ] **P9.77 `glob`: what each wildcard matched.** (agent:
      `lunarlight-extractor`, S–M) A match hands back what each `*` and
      `**` took, and a pattern can name a segment, such as `{locale}`,
      that a predicate the caller gives must accept, in the crate and its
      TS twin, with vectors.
- [ ] **P9.78 `json`: several edits on one document.** (agent:
      `lunarlight-extractor`, M) An editing session in which each edit
      sees the ones before it: a key set after one just added, a nested
      path made and then filled, with every other byte kept, in the
      crate and its TS twin, with vectors.
- [ ] **P9.79 `locale`: any spelling read.** (agent:
      `lunarlight-extractor`, S) A tag read from whichever spelling it is
      written in (`pt-BR`, `pt_BR`, `pt-rBR`, `b+pt+BR`) in one pass,
      telling which it was, in the crate and its TS twin, with vectors.
- [ ] **P9.80 `config`: a fix with each error.** (agent:
      `lunarlight-extractor`, S) Each of `config`'s TOML errors carries a
      short text that says how to put it right, beside its reason, in the
      crate and its TS twin, with vectors.
- [ ] **P9.81 `pace`: a budget in the caller's units.** (agent:
      `lunarlight-extractor`, S) A `Budget` counts in a unit the caller
      names (tokens, characters, requests, bytes), and a length is
      measured as a limit counts it (bytes, UTF-16 units, code points or
      graphemes), in the crate and its TS twin, with vectors.
- [ ] **P9.82 `crypto`: secrets sealed at rest.** (agent:
      `lunarlight-extractor`, S) ChaCha20-Poly1305 beside AES-GCM, for a
      value kept sealed on disk under a key and its own nonce, in every
      backend, with vectors.
- [ ] **P9.83 `crypto`: password hashes other programs read.** (agent:
      `lunarlight-extractor`, S–M) Argon2id and bcrypt in their PHC and
      modular-crypt strings, and Qt's PBKDF2-SHA512 form, made and
      checked, for a program that writes another program's configuration,
      in the crate and its TS twin, with vectors. A hash is made at no
      less than a floor, OWASP's least (Argon2id of 35,840 KiB times
      passes, bcrypt cost 10, Qt at 10,000 iterations), and below it only
      through `Hashing::below_floor`, for tests and for matching an
      existing system's hashes; reading and checking stay lenient, and a
      refusal is `below_floor`. Decided with the owner on 2026-12-15.
- [ ] **P9.84 `crypto`: certificates made.** (agent:
      `lunarlight-extractor`, M) A self-signed X.509 certificate made for
      names and addresses, and a PKCS#12 bundle of it and its key, beside
      the X.509 `crypto` reads, with vectors. A bundle's keys take at
      least 10,000 iterations, and fewer only through
      `Bundling::below_floor`, refused as `below_floor` otherwise.
      Decided with the owner on 2026-12-15.
- [ ] **P9.85 `webauthn`: App Attest and a revoked Android key.**
      (agent: `lunarlight-extractor`, M) Apple's App Attest attestation
      and assertion, and Android key attestation's revocation status list
      read and applied, beside `android-key`, in the crate and its TS
      twin, with vectors.
- [ ] **P9.86 `http`: ranges.** (agent: `lunarlight-extractor`, S)
      `Range` and `Content-Range` read and written, and a 206 answer's
      part of a whole of known length, in the crate and its TS twin, with
      vectors.
- [ ] **P9.87 `http`: forwarded and hop-by-hop headers.** (agent:
      `lunarlight-extractor`, S) `Forwarded` and `X-Forwarded-For` read
      against the proxies a caller trusts, and the hop-by-hop headers a
      proxy drops, `Connection`'s list among them, in the crate and its TS
      twin, with vectors.
- [ ] **P9.88 `egress`: a CONNECT tunnel accepted.** (agent:
      `lunarlight-extractor`, S–M) An HTTP `CONNECT` request read,
      judged by the policy, and answered, sans-IO, with vectors.
- [ ] **P9.89 `http`: a local API's guard.** (agent:
      `lunarlight-extractor`, S) An inbound request's `Host` and `Origin`
      checked against the names a local API answers to, so a page that
      rebinds a name to it is refused, in the crate and its TS twin, with
      vectors.
- [ ] **P9.90 `http`: a session signed in again.** (agent:
      `lunarlight-extractor`, S–M) A flow that signs in, keeps the
      session's cookie or token, and signs in once more when a request is
      refused for it (a 401, or a 409 that hands a new session id), sans-IO
      over the cookie jar, in the crate and its TS twin, with vectors.
- [ ] **P9.91 JSON-RPC.** (agent: `lunarlight-extractor`, S) JSON-RPC
      2.0 and 1.0 requests, answers and errors, in a module of `json` or
      `http`, in the crate and its TS twin, with vectors.
- [ ] **P9.92 `chat`: ntfy and Gotify.** (agent: `lunarlight-extractor`,
      S) Their messages beside the other services', in the crate, with
      vectors.
- [ ] **P9.93 `codegen`: an API's clients written.** (agent:
      `lunarlight-extractor`, L) From P9.74's type model, the types of a
      client in Rust (serde), TypeScript, PHP (classes with phpstan types)
      and Python (dataclasses), by one generator, with a guard on a name
      that clashes with one the generator uses, a file written for each
      type, and every file it writes parsed back by the language's own
      grammar before it is kept.
- [ ] **P9.94 `http`: the `http` crate's types.** (agent:
      `lunarlight-extractor`, S) Behind a feature, a `Request` and a
      `Response` converted to and from the `http` crate's, so a server
      built on it hands them through, with no runtime.
- [ ] **P9.95 `mail`: vendors in turn.** (agent: `lunarlight-extractor`,
      S–M) A message sent through a list of vendors, the next tried when
      one refuses for a reason another may not, sans-IO, in the crate and
      its TS twin, with vectors.
- [ ] **P9.96 An inbound rate limit.** (agent: `lunarlight-extractor`, M)
      Token buckets, and limits chained, for requests coming in, kept
      through the `store` port beside `pace`'s outbound `Rate`, with a
      conformance suite and vectors.
- [ ] **P9.97 `store`: a lease for durable work.** (agent:
      `lunarlight-extractor`, M–L) A port for work that outlives a
      process: an atomic lease, its renewal and expiry, and the rules for
      taking up work whose lease ran out, with a conformance suite every
      backend that offers it passes; no engine.
- [ ] **P9.98 `store-spin`: Postgres.** (agent: `lunarlight-extractor`,
      M) Postgres reached through Spin's `spin:postgres` behind the same
      `Sql` port as P9.72's SQLite, a failure told by its SQLSTATE, with
      the conformance suite run inside Spin in CI.
- [ ] **P9.99 `glob`: a path written back.** (agent:
      `lunarlight-extractor`, S) A path written from what a glob
      captured with some of its slots given new values, as
      `docs/{locale}/**` takes `docs/en/a.md` to `docs/nl/a.md`,
      refusing what cannot be written back, in the crate and its TS
      twin, with vectors.
- [ ] **P9.100 `store`: a key-value store over SQL.** (agent:
      `lunarlight-extractor`, M) `Kv` over the `Sql` port, one table of
      key, value and version, passing `kv_conformance()` on SQLite,
      Postgres, D1, Durable Objects and Spin, so every backend holds a
      lease and an inbound limit.
- [ ] **P9.101 `egress`: the host's own addresses refused.** (agent:
      `lunarlight-extractor`, S) The policy takes the host's own
      addresses, handed in by the caller, and refuses every request,
      redirect, WebSocket, dial and tunnel that leads to one of them as
      `own`, never naming the address, with vectors.
- [ ] **P9.102 `webauthn`: Android's key attestation alone.** (agent:
      `lunarlight-extractor`, M) An app's key in an Android phone's
      keystore checked without a passkey, App Attest's counterpart: the
      chain to Google's roots or the caller's, the key's description read
      as `android-key` reads it, the app's package and signing
      certificates matched to the apps taken, the security level and the
      challenge checked, and the status list applied to every
      certificate; one `x5c` reader for every statement, in the crate and
      its TS twin, with vectors, Google's sample chains among them, and
      fuzz.
- [ ] **P9.103 `store`: one scanner of SQL text.** (agent:
      `lunarlight-extractor`, M) One public reading of a text of SQL per
      `Dialect`: statements split, a trigger's and a `BEGIN ATOMIC` body
      held whole, each `$n` and `?n` found, and strings, `E'…'` strings,
      quoted names, nested comments and dollar quotes skipped; the SQLite
      check of one statement, the Postgres count of parameters and
      `moth-sql`'s own copy read through it, with the cases all three
      had. `Answer::first` read by every caller of one statement. In
      `moth-sql`, a migration's checksum the SHA-256 of its text through
      `crypto`, and one below the last that ran run where its runner is
      told.
- [ ] **P9.104 `store`: `scan` held to SQLite's own reading.** (agent:
      `lunarlight-extractor`, S) A test in `store-sqlite`'s suite that
      hands each SQLite case of `scan` to SQLite's own parser, which
      prepares the text statement by statement from where each before
      it ended, and compares each statement it prepares, and each text
      it refuses, with what `scan::statements` cuts there; the cases a
      JSON file both suites read.
- [ ] **P9.105 `crypto-rustcrypto`: a key drawn.** (agent:
      `lunarlight-extractor`, M) A private key made from the `rand`
      port's bytes, so a certificate made (P9.84) needs no key from
      outside: Ed25519 from 32 bytes, and P-256 and P-384 scalars drawn
      again until one is in range, each written as PKCS#8 and held in a
      `Secret`; vectors from fixed bytes, and the TypeScript twin.
      Decided with the owner on 2026-12-14.
- [ ] **P9.106 `ci`: a step's inputs and a job read as a given CI.**
      (agent: `lunarlight-extractor`, M) A workflow step's `with`, its
      `env` (and the job's and workflow's), and `run`'s lines with its
      `shell` and `working-directory`, each scalar written as text as
      GitHub's runner writes it (a boolean `true`/`false`, a number in
      .NET's `G15`, a null `""`), and a whole `${{ }}` in place of `env`
      or `with`; a `uses:` naming an action by its whole URL, as Forgejo
      reads one (built: 0443f9c7c, fe066bcf7). `Job::of(Ci, &Variables)`
      read without detecting, with the API URL, the workflow ref parsed,
      the run id and attempt, the event name and the event file's path;
      `Variables::required` whose error names the unset variable.
      Decided with the owner on 2026-12-15: on GitLab and Buildkite, which
      count retries from 0, the attempt is that count plus 1, so it means
      the same on every CI.
- [ ] **P9.107 `doctor`: a report's own extension.** (agent:
      `lunarlight-extractor`, S) A `Report` carries an application's own
      object beside its checks, written by every renderer that writes
      JSON, so an application keeps a section of its own (a federation's
      state, say) in the one report. Decided with the owner on
      2026-12-15.
- [ ] **P9.108 `arch`: each crate's reach on its own.** (agent:
      `lunarlight-architect`, S) An opt-in that checks what each crate
      reaches when built alone, not only the workspace's union, so an
      application can drop its own architecture crate. Decided with the
      owner on 2026-12-15.
- [ ] **P9.109 `chat`: a Gateway's interaction proved by its dispatch.**
      (agent: `lunarlight-extractor`, S) `Inbox::read_dispatch` takes
      `lunarlight-gateway`'s own Discord `Dispatch` rather than a name and
      data, so only what a Gateway session read can be passed; checked
      against SPEC §2.2's layers first (if chat may not depend on
      gateway, gateway hands chat a value chat defines). Decided with the
      owner on 2026-12-15.
- [ ] **P9.110 `schema`: `format` asserted where a caller opts in.**
      (agent: `lunarlight-extractor`, M) Built: `Schema::asserting_formats`
      over 19 formats and TS `./formats`, IDNA's tables at one Unicode
      throughout, and JSON-Schema-Test-Suite's format-assertion cases run
      in Rust and TS. Decided with the owner on 2026-12-15: `idn-hostname`
      and `idn-email` check a name as written (RFC 5890/5891), with no
      UTS 46 mapping, and `uri-template` refuses an apostrophe in a
      literal as RFC 6570 §2.1 does; those seven suite cases stay skipped
      with their reasons in `convert.py`. Left: the checks listed in
      `.planning/internal/handoff/agent-schema-suite.md`; ticked once CI
      passes.
- [ ] **P9.111 `xml`: text escaped as element text needs.** (agent:
      `lunarlight-extractor`, S) An escape for element text that writes
      only `&` and `<`, leaving quotes and `>` as they are, beside the
      escape that writes all five, in the crate, with vectors; `xml` is
      Rust's alone (SPEC 2.3). Decided with the owner on 2026-12-15.
- [ ] **P9.112 `crypto`: an RSA key drawn.** (agent:
      `lunarlight-extractor`, M) `drawn_rsa(bits)` in
      `crypto-native`, with the platform, and in `RustCrypto`, so wasm
      targets draw one too; RustCrypto's doc says its RSA signing carries
      the Marvin timing advisory (RUSTSEC-2023-0071), so a caller signs
      with the native backend where it can. Written as PKCS#8 and held in
      a `Secret`, with vectors that check a drawn key's shape, not its
      bytes. Decided with the owner on 2026-12-15: both backends, native
      first.
- [ ] **P9.113 `crypto`: HMAC computed in place.** (agent:
      `lunarlight-extractor`, S) A public synchronous
      `hmac(&SharedKey, Hash, &[u8])` that builds for every target,
      beside the async `Signer` port, for a caller that seals a record
      where no runtime runs; vectors from RFC 4231.
- [ ] **P9.114 `url`: a URL read as WHATWG reads one.** (agent:
      `lunarlight-extractor`, L) A layer-1 crate `lunarlight-url`: the
      WHATWG URL parser, a host as a name, IPv4 or IPv6, userinfo held
      redacted, each part sliced by position, joined against a base;
      the web-platform-tests URL cases as vectors, and the TS twin over
      the platform's `URL`. The crates that read URLs on their own take
      it where they read one the WHATWG way. Decided with the owner on
      2026-12-15: a crate of its own.
- [ ] **P9.115 `markdown`: a document written as HTML.** (agent:
      `lunarlight-extractor`, M) `html::render(markdown, Options)` writing
      CommonMark (and the GFM extensions the crate reads) as HTML, text
      escaped through `xml`, checked against the CommonMark spec's cases
      as vectors.
- [ ] **P9.116 `store`: a fixed window's limit.** (agent:
      `lunarlight-extractor`, S) A fixed-window mode of `Limiter` beside
      the token bucket, whose `Verdict` says when a refusal is the first
      in its window, so a caller logs once a window.
- [ ] **P9.117 `trace`: traces, metrics and logs as OpenTelemetry
      carries them.** (agent: `lunarlight-extractor`, XL) A layer-1 crate
      `lunarlight-trace`, with no runtime: W3C Trace Context (`traceparent`,
      `tracestate`) read and written, the span model, counters and
      histograms, and log records that carry their trace and span ids;
      every attribute through `redact`. Each is written as OTLP/HTTP in
      JSON and in binary protobuf (an encoder of its own, no codegen
      runtime), and metrics also as Prometheus text for a native process
      that is scraped. OTLP/gRPC is sent by a native crate of its own
      over HTTP/2, so the core crate stays runtime-free. `moth-otel` is
      built on it, `http`'s and `egress`'s clients carry a trace on to the
      requests they send, and P10.23's metrics are its metrics (Analytics
      Engine on Workers stays Moth's). Twins in TypeScript, the PHP
      extension, Python and Go, with vectors (OTLP JSON and protobuf bytes,
      Trace Context headers, Prometheus text). Decided with the owner on
      2026-12-15: traces, metrics and logs; OTLP and Prometheus; JSON,
      protobuf and gRPC; all four twins.
- [ ] **P9.118 `ci`: inert JSON within a caller's limits.** (agent:
      `lunarlight-extractor`, S) `inert_json` beside a form that takes
      `lunarlight_json`'s `Options`, so a caller whose JSON is larger than
      the default 1 MiB writes it on one line too, in the crate and its
      TypeScript twin, with vectors. A `#` in a string stays written as
      `\u0023`: it is what keeps a runner from reading `##vso[...]` and
      the like as a command, and whatever reads the line as JSON reads
      `#` back.
- [ ] **P9.119 `redact`: what a learner holds, read back.** (agent:
      `lunarlight-extractor`, S) `Learned` says the most values it learns
      (its `many`), so a caller can warn once it is full, in the crate and
      every twin that carries `Learned`.
- [ ] **P9.120 `store`: Postgres's longest timeout as a signed duration.**
      (agent: `lunarlight-extractor`, S) `postgres::MOST_TIMEOUT` is
      written as a `const jiff::SignedDuration` beside the
      `std::time::Duration`, or in its place if every caller takes jiff's,
      as the kit writes a span of time elsewhere.
- [ ] **P9.121 `ci`: a job's variables lent, and GitLab's job named by
      its id.** (agent: `lunarlight-extractor`, S) `Variables<'a>` is
      collected from owned or borrowed pairs, so a caller that holds its
      environment as a map lends its text and none is copied; and
      `Job::job_id` is GitLab's `CI_JOB_ID`, the one id that tells a job's
      attempt from every other's, beside `run_attempt`, which counts
      retries from `CI_JOB_RETRY_COUNT` on GitLab 19.3 and later alone.
      Rust alone, as `Job` is, with vectors.
- [ ] **P9.122 `config`: a TOML table written in braces.** (agent:
      `lunarlight-extractor`, S) `toml::Value::Inline` is a table written
      `{ key = value }` wherever it is set, `token = { secret = "NAME" }`
      on its key's line within a section, and a list of them an array,
      never an array of tables; it says what a `Table` of the same keys
      says, so one set over such a table leaves it as written. In the
      crate and its TypeScript twin, `TomlValue.inline`, with vectors.
- [ ] **P9.123 `config`: a comment above a TOML setting.** (agent:
      `lunarlight-extractor`, S) `Toml::comment(path, text)` writes `#`
      lines straight above the line that first names a key, a table or an
      item of an array of tables, with its indentation, so that what
      `put` and `push` add is commented by naming it next; within an array
      or an inline table it is `mismatch`. In the crate and its
      TypeScript twin, with vectors.
- [ ] **P9.124 `config`: an array of tables told from an array in
      brackets, and a splice that keeps the value it would drop.** (agent:
      `lunarlight-extractor`, S) `Toml::sectioned(path)` says whether the
      file writes a table or an array of tables under headers, which `get`
      reads alike; and `splice` over a value that is neither a table a
      header opens nor an array of tables, `routes = [{ … }]` among them,
      is `mismatch` and the value stays. In the crate and its TypeScript
      twin, with vectors.
- [ ] **P9.125 `redact`: a secret's name, and a value shown on purpose,
      left.** (agent: `lunarlight-extractor`, S) `Builder::references`
      leaves a name under the caller's keys (`secret = "NAME"`) and a
      marker `[REDACTED:NAME]` standing alone, a name being words of
      capitals and digits joined by `_`; `Redactor::handing` leaves exact
      values the caller shows a person where each stands alone. A known
      value is never left by a reference, and what reaches past a value
      handed goes. In the crate, the TypeScript package and module, the
      extension, the C ABI, Python and Go, with vectors that dress a
      secret as a name.
- [ ] **P9.126 `doctor`: a finding said in one sentence.** (agent:
      `lunarlight-extractor`, S) `Finding::said(status, sentence)`, a
      finding of any status whose one sentence says the fact, what it
      means and what to do, with `means` and `todo` null, for a doctor
      whose checks were written as sentences and moves onto the shared
      report with its own fields under `extension`. In the crate, the
      bridge and the C ABI, which take such a finding, the TypeScript
      twin (`Finding.said`) and Go's docs, with a vector of such findings
      beside an application's object. Decided with the owner on
      2026-12-16.
- [ ] **P9.127 `arch`: a crate built alone read through its
      build-dependencies.** (agent: `lunarlight-architect`, S)
      `Workspace::alone_through(Edges::NormalAndBuild)` reads what each
      crate reaches as `cargo tree --edges normal,build` resolves it, so a
      workspace that holds its build scripts to its lists drops an
      architecture crate of its own; `alone()` reads normal edges.
- [ ] **P9.128 `markdown`: a link's target passed through the caller's
      function.** (agent: `lunarlight-extractor`, S)
      `html::Options::links(fn(&str) -> Cow<str>)`, which a site of
      documents writes `guide.md` as `guide.html` with; what it gives back
      is percent-encoded and held to the schemes. A plain `fn` keeps
      `Options` `Copy` and `Debug`; it has no equality. Rust only, as the
      crate is, with vectors that name the function by a word.
- [ ] **P9.188 `markdown`: the links of a document.** (agent:
      `lunarlight-extractor`, M) `links(text, &Options)` lists each link
      and image with its kind, destination, title, label and the bytes of
      all of it and of its text, and each link reference definition, read
      from the parser's tree by the reader the JSX guard finds brackets
      with. Rust only, as the crate is, with vectors under `links/` and
      the properties in the `markdown_parse` fuzz target.
- [ ] **P9.129 `store`: a fixed window stepped over a caller's tally.**
      (agent: `lunarlight-extractor`, S) `Tally` public and
      `Tally::take(window, now, cost)` the limiter's pure step, which
      counts what goes, marks a window's first refusal and otherwise
      leaves the tally, for a caller that keeps its window in a record of
      its own with compare-and-set; and `Window::starting(Starts::AtFirst)`
      for windows that start at a subject's first request. Rust only.
- [ ] **P9.157 `files`: a file made only where nothing stands, a move,
      a directory made, the looks and a listing.** (agent:
      `lunarlight-extractor`, M) Six calls on the `Files` port: `create`,
      `rename`, `exists`, `make_directory`, `list` and `modified`, in
      `files-std`, `ObjectFiles`, `files-s3`, `files-r2`, `moth-tokio`
      and testkit's fakes and suite. The owner's choices: the six are on
      the port and the open file of a name made new is `files-std`'s
      alone (`Directory::create_open`); a bucket refuses what it has no
      one step for as `FilesErrorKind::Unsupported`, a move and a listing
      among it, and never does it in several. Rust only, as the crate is.
- [ ] **P9.158 `tar`: an archive read from bytes, within limits.**
      (agent: `lunarlight-extractor`, M) `lunarlight-tar`, in the values
      layer: `read` reads ustar, GNU and the first tar's archives, with
      pax paths and sizes and GNU long names, into entries of a path, a
      kind, a mode and bytes. Paths are held below their directory, links
      are told and never followed, checksums are held, and `Limits` bound
      entries, sizes, a path's length and its depth. The owner's choice: a
      reader of our own, with no I/O. `write` writes entries as the
      archive `read` reads as them. Vectors under `vectors/tar/`, fuzz
      target `tar_read`. Rust only: no caller outside Rust asks for it.
- [ ] **P9.159 `gzip`: gzip read from bytes to bytes, within limits.**
      (agent: `lunarlight-extractor`, M) `lunarlight-gzip`, in the values
      layer: `read` reads the members of RFC 1952 over an inflate of its
      own, with bounds on the bytes read out, on their ratio to the
      input, on the members, on the blocks that hold nothing and on a
      header's fields. Every checksum is
      held, and a refusal says its place. The owner's choice: a bounded
      reader with no writer and no outside crate. Vectors under
      `vectors/gzip/`, fuzz target `gzip_read`. Rust only.
- [ ] **P9.160 `files-std`: a tar archive unpacked below a directory.**
      (agent: `lunarlight-extractor`, S) `Directory::unpack` reads an
      archive whole with `tar`, a gzipped one through `gzip` first, then
      makes each file and directory through the confined calls, a file
      only where nothing stands unless the caller replaces. A link, a
      device and a pipe are never made: refused, or passed over and
      told. Names are ones every platform takes, in any script, unless
      the caller asks for ASCII or takes any.
      `Unpack` names the limits, what is kept, the segments left out and
      the names taken. A failed unpack leaves what it made.
- [ ] **P9.161 a lock held across processes.** (open, unbuilt) A file
      made only where nothing stands decides which caller wins, and that
      is all it gives. A lock still lacks:
      - a home: which component and layer own it;
      - waiting and expiry, which need the clock port;
      - a way to tell a holder that died from one that lives: a port
        that asks, or a lease with a time;
      - a release only the holder can do.
- [ ] **P9.162 `translate`: requests to machine translation services.**
      (agent: `lunarlight-extractor`, M) A new L2 component, Rust only
      and sans-IO, for a translation tool: the request each service takes
      as a value over `http`, its key a `Secret`, for DeepL (`v2`'s
      translate and `v3`'s glossaries), Google's Cloud Translation (`v3`
      with a token, `v2` with a key), Azure's Translator and a
      LibreTranslate server; and each answer read within limits as a
      translation of each text or a refusal of a known kind, with the
      wait the service asked for. A text's parts to keep, such as a
      placeholder, are sent as markup the service does not translate and
      read back as the caller wrote them, a translation that lost one
      named alone. Texts are split into batches by each service's bounds.
      Which service to ask, retries, caching and which parts to keep stay
      with the caller. The owner's choices: a bare `pt` is Brazil's
      Portuguese, as CLDR reads it, and a kept part's tag is read within
      a fixed bound.
- [ ] **P9.171 `merge`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) A new L1 component with PHP and TS twins,
      in L1 so that it cuts a text into lines through `lines`: two maps
      merged by their keys over the map both started from, as a `Judge`
      tells a change, so that the base may hold a digest of each value,
      with a conflict of its kind for each key the sides disagree on; and
      two texts merged by their lines, by Myers' shortest difference of
      each side from the base, written with `git`'s markers. The owner's
      choices: a conflicting key is left out of the merged map; the same
      change on both sides is no conflict; line ends are kept as written;
      and texts past a bound on their lines or on a side's difference are
      refused with a typed error, never merged more coarsely. The hard
      part: the same hunks in every language, which the same choice
      between two shortest differences gives.
- [ ] **P9.172 `directive`: a tool's directives in comments.** (agent:
      `lunarlight-extractor`, S) A new L1 component, Rust only, with no
      dependency and no parser: `read` reads `<tool>-ignore`,
      `-ignore-next-line`, `-ignore-file`, `-disable` and `-enable` from
      a comment's text, with the rules each names and its reason, and
      `resolve` says what each covers, in lines, of a file whose comments
      are handed over in their order. What covers nothing is answered as
      such and never dropped. `facts` hands over the comments of the
      languages it reads and puts each directive on the facts it covers.
      Vectors under `vectors/directive/`, fuzz target `directive_read`.
- [ ] **P9.187 `prose`: whether a text is prose or a token.** (agent:
      `lunarlight-extractor`, M) A new L2 crate, `lunarlight-prose`:
      `kind(text, &Thresholds)` answers `Prose`, `Url`, `Email`, `Path`,
      `Identifier` with its style, `CssClasses`, `Number`, `Pattern` (a
      date or printf), `Mime`, `Regex`, `Symbol`, `Blank` or `Other`, the
      first that fits in one order. The owner's choices: its name; Rust,
      TypeScript and PHP; a separate `Other` for a text that fits no kind
      and is too short to call prose; and one capitalised word, `Save`,
      is prose. Only the first 16 KiB are read. A pure TypeScript
      package and the extension's `Lunarlight\Prose\Prose`, with vectors
      under `vectors/prose/`.
