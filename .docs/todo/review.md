# Lunarlight — TODO, Q15 to Q18: the reviews of 2026-12-11 and 12 (agent: per item)

Part of [TODO.md](../../TODO.md), where the open phases are. Q0 to Q14
are in [quality.md](quality.md), Q11 in [follow-ups.md](follow-ups.md).
Each item gives where (`path:line`), what is wrong and why it matters, the
change, the agent that owns it and a size (S, M or L).

## Q15 The review of 2026-12-11

A read of the batch `d6ee0244..e0abecfd` (256 commits): four readers, one
for each group of crates and one for the PHP and TypeScript twins. Each
item was read back against its code; what a reader could not back with an
input is left out.

### Q15.A What a hostile input reaches

- [x] **Q15.1 A credential goes where `holds` says it may.** (agent:
      `lunarlight-extractor`, S) `lunarlight-http/src/base.rs`
      `origin_of` reads a URL the RFC 3986 way and the clients that send
      it read it the WHATWG way, where `\` ends an `https:` host:
      `https://evil.example\@hub.docker.com/…` is Docker Hub's to `holds`
      and `evil.example`'s to reqwest, so registry's paging sends its
      bearer token there. Change: `origin_of` answers only where both
      readers agree, with vectors and the TS twin; every caller (oci,
      activitypub, ci, jws, registry) gains it. The owner's choice: the
      pure-PHP `Base` is fixed to the same rule, as a security hole is
      fixed in PHP until P4.0 removes the package.
- [x] **Q15.2 One `RRULE` costs seconds and hundreds of MB.** (agent:
      `lunarlight-extractor`, S) `lunarlight-ical/src/walk.rs:422-436`
      lists every day and time of a period before `BYSETPOS` picks from
      them: `FREQ=YEARLY;BYSETPOS=1;BYHOUR=0,…,23;BYMINUTE=0,…,59;BYSECOND=0,…,60`
      is 257 MB a period over 400 periods. Change: `BYSETPOS` by index
      arithmetic, other rules over a lazy iterator, as the module doc
      (line 17) says.
- [x] **Q15.3 `glob`'s `overlaps` is bounded by memory, not by its
      limit.** (agent: `lunarlight-extractor`, S–M) `glob.rs:612-640`
      keeps a `bool` for every pair of states and a stack that grows ahead
      of them: two 4096-byte globs that never meet take hundreds of MB, and
      `Limits::bytes(usize::MAX)` aborts on the allocation. Change: a sweep
      row by row over a bitset, and a bound past which the answer is the
      cautious one.
- [x] **Q15.4 Escaping `&` is quadratic.** (agent:
      `lunarlight-extractor`, S) `lunarlight-markdown`
      `chat/escape.rs:58-81` and `html/escape.rs:49` look for the next `;`
      to the end of the text for each `&`. Change: look no further than the
      longest reference (32 bytes by name, 8 decimal, 9 hexadecimal), in
      one exact `reference` the three copies share (see Q15.30).
- [x] **Q15.5 A WebAuthn ceremony issued in the future never ends.**
      (agent: `lunarlight-extractor`, S) `ceremony.rs:139-144` refuses only
      `now > issued + lifetime`. Change: an `issued` past `now` and a small
      skew is refused, with a vector.
- [x] **Q15.6 The TS WebAuthn settings fail open.** (agent:
      `lunarlight-bindings`, S) `packages/ts/webauthn/src/settings.ts:136-152`
      and `ceremony.ts:88-91,132-134` take words, numbers and `now`
      unchecked: `userVerification: 'Required'` never asks for it,
      `lifetime: NaN` or `'300'` never expires, an Invalid Date `now` never
      expires; the arrays a party is built from stay the caller's
      (`settings.ts:137-152`, `party.ts:56-63`). Change: each word checked
      against its list, an integer lifetime, a finite `now`, the arrays
      copied and frozen.
- [x] **Q15.7 TS WebAuthn reads `1.0` as a whole number.** (agent:
      `lunarlight-bindings`, M) `isSafeInteger` after `JSON.parse` takes
      `1.0` and `1e3`, which serde refuses (`ceremony.ts:146-147`,
      `record.ts:223-227`, `settings.ts:276,295`); a COSE `alg` past 2^53
      skips its check (`check.ts:188-194`). Change: `bytes.jsonTree` keeps
      a number's source text and the twins read integers from it, with
      vectors; `alg` read as a `bigint`.
- [x] **Q15.8 OCI and OAuth credentials that cannot be carried are
      dropped.** (agent: `lunarlight-extractor`, S) `lunarlight-oci`
      `session.rs:276`, `registry.rs:184`: a login `Credentials::basic()`
      cannot write (a user holding `:`) sends the token request anonymous;
      `lunarlight-oauth/src/client.rs:133` the same for `Proof::Basic`.
      Change: `Credentials::new` refuses such a login, and oauth answers
      `Reason::Setting`.
- [x] **Q15.9 The TLS of a proxy is the host's.** (agent:
      `lunarlight-extractor`, S) `lunarlight-egress-tokio`
      `native.rs:160` → `proxy.rs:146` checks a proxy's certificate against
      the host's pins and shows the policy's client certificate to it.
      Change: a configuration of its own for the proxy (roots, no pins, no
      identity); check `egress-reqwest` for the same. Built for
      `egress-tokio` (0a822803). The owner's choices (2026-12-11): a
      `NO_PROXY` entry `.example.com` covers `example.com` too, as curl
      reads it; a dial that is not HTTP goes through `HTTPS_PROXY` or
      `ALL_PROXY`; and `egress-reqwest`, whose proxy takes the host's TLS,
      gets a connector of its own that gives the proxy TLS of its own, in
      place of refusing an `https` proxy beside pins or an identity.
- [x] **Q15.10 A `ws:` handshake carries a secret where `Egress` is not
      used.** (agent: `lunarlight-extractor`, S) The rule is only in
      `egress/connect.rs:110`; `Native::open` sends `authorization` over
      `ws://`. Change: the rule in `Handshake::unsendable()`, which every
      adapter calls.
- [x] **Q15.11 A WebSocket message is bounded by the caller alone.**
      (agent: `lunarlight-extractor`, S) `connect.rs:105-109` passes
      `Handshake.most` through unclamped. Change: clamp it to the policy's
      reads.
- [x] **Q15.12 A Worker's socket says it is secured before TLS is.**
      (agent: `lunarlight-extractor`, S)
      `egress-workers/src/stream.rs:225-226` sets `secured` before the
      handshake ends, so a failed one lets `Guarded` write a secret, and a
      timed-out socket is never closed. Change: `secured` on success only,
      the socket closed otherwise.
- [x] **Q15.13 AWS secrets leave an unwiped copy.** (agent:
      `lunarlight-extractor`, M) `lunarlight-aws/src/secrets.rs:215-221,279,312`
      promises the body wiped, but `lunarlight-json`'s `Document` keeps a
      decoded copy of each escaped string. Change: a `json` option that
      wipes its string store on drop, used here.
- [x] **Q15.14 `Begun` prints its challenge.** (agent:
      `lunarlight-extractor`, S) `webauthn/src/ceremony.rs:221` derives
      `Debug` over `options`, which hold the challenge and the user's name.
      Change: a `Debug` that shows the ceremony alone.

### Q15.B Answers that differ

- [x] **Q15.15 Chat waits nothing a header gives.** (agent:
      `lunarlight-extractor`, S) `lunarlight-chat/src/answer.rs:364,371`
      returns from `waited` through `?` before `Retry-After` and
      `X-RateLimit-Reset` are read, for Discord and Matrix;
      `vectors/chat/answer/matrix/limit-exceeded-by-its-header.json` holds
      the wrong answer. Change: the fallback, the vector, both twins.
- [x] **Q15.16 One Slack error vocabulary.** (agent:
      `lunarlight-extractor`, S then M) `chat/src/answer.rs:40-51` lacks
      `token_expired`; `gateway/src/slack.rs:90` lacks `access_denied`,
      `ekm_access_denied` and `invalid_token`; both define `MOST_CODE`.
      Change: the codes now, then one list below both crates.
- [x] **Q15.17 PHP passes over vectors the extension does not answer.**
      (agent: `lunarlight-bindings`, L, with P4.0) The `PASSED_OVER` lists
      of webhook, ci, config, crypto, forge, glob, ip, units and http say the
      extension answers them, but `bindings/php/Cargo.toml:62-65` builds
      locale, messageformat, redact, statement and webhook alone; webhook's
      127 `id-token/` cases are answered by neither. Change: the comments
      say what is true now; P4.0 adds each component to the extension with
      its vectors test.
- [x] **Q15.18 The PHP extension folds webhook's new refusals.** (agent:
      `lunarlight-bindings`, M) `bindings/php/src/webhook/mod.rs:64-75`
      answers `critical` and `unfit_key` as `algorithm` and drops `timing`;
      `id_token.rs:43-50` has no `profile` or `fewest_rsa_bits`. Change:
      both kinds, `timing` and the two rules, with the extension's webhook
      vectors test (P9.41's "until P4.0" ends here).
- [x] **Q15.19 TS webhook reads a refusal's sentence, not its detail.**
      (agent: `lunarlight-bindings`, S) `packages/ts/webhook/src/wasm.ts:381-384`
      and `handoff/src/thrown.ts:15-22` pass `Own` the message only and
      read `timing` and `what` back by `endsWith` and patterns. Change: the
      detail passed through and read.
- [x] **Q15.20 `fewestRsaBits` past 2^32 differs through the module.**
      (agent: `lunarlight-bindings`, S) `bindings/bridge/src/webhook/id_token.rs:50`
      reads a `usize`. Change: `u64`.
- [x] **Q15.21 forge's TS twin answers three inputs differently.**
      (agent: `lunarlight-bindings`, S) `packages/ts/forge/src/app.ts`:
      `"permissions": null` is taken (196, 237), an Invalid Date is signed
      (157-162), and integer-like permission names are reordered (415).
      Change: each as the crate answers, with vectors.
- [x] **Q15.22 TS WebAuthn takes what Rust has no parameter for.**
      (agent: `lunarlight-bindings`, S) `response.ts:72-84` takes
      `transports` and `discoverable` unchecked, and the record it writes
      is one `fromJson` refuses. Change: the parameters go.
- [x] **Q15.23 forge's constants are written by hand in its TS test.**
      (agent: `lunarlight-bindings`, M) There is no
      `crates/lunarlight-forge/tables.json`; `app.test.ts:57` writes
      `[60, 540, 600]`, and `MOST_TOKEN_REPOSITORIES` is never compared
      (AGENTS.md rule 4). Change: the table, read by `tables('forge')`.
- [x] **Q15.24 The keyless ID-token screen never reaches the module.**
      (agent: `lunarlight-bindings`, M) `screenIdToken` is the package's
      own code and the bridge's `screen` is never sent (SPEC §2.3). Change:
      the glue exports it and the package hands it over.
- [x] **Q15.25 The trim in TS `version` is quadratic.** (agent:
      `lunarlight-bindings`, S) `packages/ts/version/src/message.ts:82-84`
      runs an anchored `\s+$` on each line. Change: one trim from the end a
      character at a time in `bytes`, which config and statement take too
      (Q15.33).
- [x] **Q15.26 Smaller differences.** (S each) forge `within`
      (`app.rs:562`) compares repository names case by case, which GitHub
      does not; `glob`'s negated classes and wildcards hold the surrogates
      (`glob.rs:251,649`) and so meet where no path does; `version`'s
      `merged` (`message.rs:213-219`) calls a block with no version
      `Evidence::Both`; egress-tokio writes `CONNECT ::1:443` for an IPv6
      literal through a proxy (`native.rs:145`), matches no IP, CIDR or
      port entry of `NO_PROXY` and ignores `HTTP_PROXY` (`proxy.rs:66,128`);
      its addresses are tried one by one under one connect budget
      (`native.rs:158-161`), so a silent IPv6 one starves IPv4;
      `socket`'s `whole()` (`handshake.rs:171,180`) takes header names that
      are not tokens, which tokio sends and a Worker refuses; registry's
      login check (`api.rs:139`) differs from `basic_header`'s; a
      gateway's `silence(Duration::ZERO)` reconnects without end.

### Q15.C One copy

- [x] **Q15.27 The gateway drivers share their loop.** (M)
      `gateway/src/discord/driven.rs` and `slack/driven.rs`: `next()` is
      the same, `waited`, `heard` and `Debug` nearly.
- [x] **Q15.28 One paged listing in `oci`.** (M) `catalog.rs:95-139`
      and `read.rs:184-221`.
- [x] **Q15.29 One digest by algorithm.** (M) webauthn `tpm.rs:181-227`,
      `signature/src/digest.rs:21-55` and `oci/src/digest.rs:21-50`, into
      `lunarlight-crypto`; the TS `tpm.ts:116` and
      `activitypub/src/digest.ts:27` likewise.
- [x] **Q15.30 One `&` reference rule in `markdown`.** (S)
      `chat/escape.rs:52`, `html/escape.rs:79` and `chat/inert.rs:194`
      (see Q15.4).
- [x] **Q15.31 One JWT claims builder.** (M) forge `app.rs:120-170` and
      oauth `assertion.rs:111-175`, into `crypto::jws`.
- [x] **Q15.32 The native adapters share their build errors and proxy
      reading.** (M) `egress-reqwest` `error.rs` and `http.rs:98-125`,
      `egress-tokio` `error.rs` and `proxy.rs:40-118`, into
      `lunarlight-native` behind `policy` (fixes Q15.26's `NO_PROXY`).
- [x] **Q15.33 Smaller copies.** (S each) In TS, the host's source of
      random bytes in gateway `draw.ts:4-9` and token `token.ts:12-14`,
      beside bytes' `HOST_RANDOM` and `Random`; webhook `clock.ts:8-15`
      beside bytes' `*_TIMESTAMP_MILLIS`, which hold the same instants;
      and `twice.test.ts`'s size floor, which lets these through.

### Q15.D Docs and rules

- [x] **Q15.34 Docs that say otherwise than the code.** (S)
      `egress-tokio/src/lib.rs:32-35` (a too-long message is a close with
      1009, not an error); `SPEC.md:319` and
      `packages/ts/version/src/index.ts:4-5` (version carries `message/`
      too); webauthn `lib.rs:50`, `party.rs:131` and `README.md:52` say
      "no longer issued" (Google does not issue `android-safetynet`);
      `socket/src/guard.rs:33,44` keeps a `secured` no stream reads;
      `crypto/src/x509.rs:118` `Reading` lacks `#[non_exhaustive]`, and
      `pem.rs:163` misses `PGP PRIVATE KEY BLOCK`.
- [x] **Q15.35 One rule for a header value a credential is written into.**
      (agent: `lunarlight-extractor`, M) A Bearer or Postmark token with a
      control character is put into its header as it is, in `mail` and
      elsewhere, and whether it is refused or goes out broken is each
      adapter's own header check. Change: `http` refuses such a header
      value where a request is built, in one place every crate goes
      through, with vectors; the crates that refuse a Basic credential
      when it is given (oci, oauth, mail, registry) keep that.

## Q16 The review of 2026-12-11, second batch

A read of the batch `e0abecfd..66d36e10` (256 commits): four readers, for
credentials, I/O and stores, text and data, and the twins with copies.
Each item was run or read back against its code.

### Q16.A Answers that are wrong

- [x] **Q16.1 `ical` answers a dense rule's late window empty.** (agent:
      `lunarlight-extractor`, M) `walk.rs:331,458,536` and the TS
      `walk.ts` count every time from about three days before the window
      toward `MOST_TIMES`: `FREQ=SECONDLY` from 2026-01-01, asked for
      2026-06-01T00:00:00Z to 00:00:10Z, answers no time, cut short, where
      it is ten. Change: no time before the earliest that can matter is
      kept or counted, and the walk reaches that place by arithmetic.
- [x] **Q16.2 `ical` tries every place before the start.** (S, with
      Q16.1) `walk.rs:480`, `walk.ts:336`: a yearly rule of every second
      with `COUNT=2` from 2026-12-31T23:59:59 tries 31.5M places. Change:
      start at the first place at or after the start.
- [x] **Q16.3 A webhook header is trimmed three ways.** (agent:
      `lunarlight-bindings`, S) Rust `str::trim`
      (`webhook/src/delivery.rs:279,299`, `check.rs:163`), JS `.trim()`
      (`packages/ts/webhook/src/delivery.ts:190`) and PHP `trim()`
      (`Internal/Delivery.php:197`, `Verifier.php:183`) differ on `\f`,
      U+0085, U+FEFF and `\0` beside a valid signature. Change: each twin
      trims as Rust does, through its `bytes` package, with vectors.
- [x] **Q16.4 A Fastly stamp read back may be another writer's.**
      (agent: `lunarlight-extractor`, S) `store-fastly-kv/src/kv.rs:157-169`
      under `Stamps::Generation`: a write between the write and its read
      back hands the caller a stamp for a value it never read. Change:
      the value read back is compared with the one written, and a stamp
      no item holds answered where they differ.
- [x] **Q16.5 A Fastly name does not read back as it is written.** (S)
      `key.rs:34`, `layout.rs:48`: under `Joined`, an item another
      program named `a%20b` lists as `["a b"]`, which `get` answers
      `None`; a hexadecimal digit as the separator hides keys. Change: a
      name is a key only where writing the key gives it back; a
      separator that is a hexadecimal digit is refused.
- [x] **Q16.6 Deno KV takes a stamp written otherwise than it gave.** (S)
      `store-deno-kv/src/binding.rs:79-96` takes `…A0000` for `…a0000`;
      the `Kv` contract compares stamps as text. Change: compared as text.
- [x] **Q16.7 dynamodb's layout option.** (S) Taken out (owner,
      2026-12-11): `laid_out`, `Layout` and `Condition::Counted` were for
      one consumer's tables, which it leaves. The `#placeholders` stay.
      Its two faults go with it: `PutItem` dropping another program's
      attributes, and `e.07` taken for `e.7`.
- [x] **Q16.8 TS `JwtClaims` is built around its checks.** (agent:
      `lunarlight-bindings`, S) `packages/ts/crypto/src/jwt.ts:27`: the
      public constructor takes claims unchecked, so
      `[['sub','a'],['sub','b']]` and `NaN` are written into signed bytes.
      Change: claims come in through `text` and `number` alone, each
      checked at run time.
- [x] **Q16.9 TS oauth forgets a refusal a later call replaces.** (S)
      `packages/ts/oauth/src/grant.ts:248,278`: `.order([dup]).order(ok)`
      and `.identified(bad).identified(ok)` send where Rust
      (`grant.rs:258,637`) refuses. Change: one rule in both, with a
      chained vector.
- [x] **Q16.10 TS oauth's `within` takes `NaN` and negatives.** (S)
      `grant.ts:268`. Change: a safe integer of 0 or more alone.
- [x] **Q16.11 The lenient `Link` reader drops good links.** (agent:
      `lunarlight-extractor`, S) `http/src/link.rs:159` and its TS twin
      read any `<` as a target and any `"` as a quote, so
      `</a>; rel=<x, </b>; rel=next` answers none. Change: `<` opens a
      target only where a link starts, `"` a quote only after `=`; the
      four inputs of the review as vectors.

### Q16.B Builds, docs and claims

- [x] **Q16.12 markdown's tests need `parse`.** (S) `src/html/tests.rs`
      and `src/error/tests.rs` fail to build with
      `--no-default-features --features html --all-targets`, which CI's
      `alone.sh` never builds. Change: those tests behind `parse`, and
      the HTML-alone build with its tests in CI.
- [x] **Q16.13 pace's deadline bounds the waits, not the run.** (S)
      `pace/src/retrying.rs:26-32` says a run ends by its deadline; a
      request sent after the last wait may finish past it. Change: the
      doc says what is bounded, or the last request is held to it.
- [x] **Q16.14 The PHP package's `IdTokenRules` reaches no new rule.**
      (P4.0) The package hands the extension nothing: its `IdTokenRules`
      checks leeway, age and lifetime with its own code, and passes over
      `id-token/`, a missing rule and no hole. The extension's own
      `IdTokenRules` has profile, the RSA floor and `screen()` too, and
      its runner answers every `id-token/` case. Left: the native class
      becomes `Lunarlight\Webhook\IdTokenRules` in G1 #18, and B3
      deletes the package.
- [x] **Q16.15 http's PHP runner says the extension answers
      `link/lenient/`.** (S) `packages/php/http/tests/VectorsTest.php`:
      no PHP engine carries `http`. Change: the comment says so.

### Q16.C One copy

- [x] **Q16.16 A URL's host and port are read three ways.** (M)
      `http::base::host_and_port` (crate-private), `socket::Place::read`
      and `native::proxy::ported` read `a:b:80` three ways. Change: http's
      public, the others call it.
- [x] **Q16.17 A `Link: rel=next` page is followed twice.** (M)
      `forge/src/list.rs:158` and `oci/src/listing.rs:147` join with
      `url::Url::join`, beside `http::reference::resolve`, and differ on
      `%2e%2e`. Change: one helper in `http`.
- [x] **Q16.18 A wait a JSON body names is read twice.** (M)
      `chat/src/answer.rs:333` and `pace::Hint::read` differ on
      `{"retry_after_ms": 2500.5}`. Change: the reading in
      `lunarlight-json`, below both.
- [x] **Q16.19 Unicode's white space is listed again.** (S) TS cassette,
      csv, secret, messageformat and http/retry, PHP cassette, config and
      http copy `bytes`' list, which the twice lists cannot see. Change:
      each takes `bytes`'.
- [x] **Q16.20 Copies already known.** (S each) oauth's `is_code`
      (`answer.rs:67`) beside `slack::is_code`; `crypto::vapid` writing a
      JWT's claims by hand (`vapid.rs:362`) beside `jws::Claims`, which
      writes them in the order given (its order is RFC 8292's).
- [x] **Q16.21 PHP runners hand a header's NUL over as its stand-in.**
      (agent: `lunarlight-bindings`, S) `Input::list()` passes lists over
      raw, so a NUL in a vector's `headers` reaches activitypub, forge,
      oauth, http, cassette and others as U+10FFFD; webhook's two
      runners turn it back (91a51536). Change: `Input` turns it back
      for every runner, in one place.
- [x] **Q16.22 A token reaches a header only through `Credential`.**
      (agent: `lunarlight-architect`, S) Q15.35 made `http::Credential`
      the one way a token or key is written into a header; nothing holds
      a crate to it. Change: an arch rule that refuses an `Authorization`
      or token header written from a raw secret outside `Credential`.
- [x] **Q16.23 Eight crates word a refused token alike.** (S) chat, ci,
      forge, gateway, llm, mail, registry and aws each map
      `CredentialError` to a kind of their own and write its sentence.
      Change: `http` gives the sentence (and its `problem` text) once.
- [x] **Q16.24 A big-endian reader that refuses at its end.** (S)
      `packages/ts/webauthn/src/reader.ts` beside the crate's TPM reader
      and its `split_at_checked` reading of authenticator data. Change:
      one reader in `bytes` (TS) and the crate's own, shared where the
      layers let it.
- [x] **Q16.25 A header no language's `Request` should take.** (agent:
      `lunarlight-extractor`, S; first, it is a hole) Rust's and TS's
      `Request::header` take a name or a value with CR, LF or NUL, which
      writes a second header or a second request on any adapter that
      does not refuse it itself; PHP's `Request` refuses CR and LF.
      Change: every language refuses CR, LF and NUL in a header's name
      or value when it is given, with `call/request/` vectors.
- [x] **Q16.26 A wait is one type in TS.** (S) TS waits are a `number`
      of seconds, so one past 2⁵³ ms is not held to the millisecond, and
      a vector was taken out for it. Change: `bigint` nanoseconds across
      every caller, as `readDecimalDuration` answers, before 0.1.0.
- [x] **Q16.27 json names a unit of time as units does.** (S) json's
      `TimeUnit` (seconds, milliseconds) is a subset of units' `Unit`,
      which `Node::duration` reads through. Change: `Node::duration`
      takes `Unit`; json's vectors and twin follow.
- [x] **Q16.28 Every store names the column it would not read.** (S)
      sqlite fills `Said::column`; postgres (a column of another type),
      store-js, d1 and durable-object (a fraction) refuse columns too
      and fill none. Change: they fill it, with `Unreadable::Type` for a
      type the store names.
- [x] **Q16.29 A loop test a mutant hangs is bounded.** (agent:
      `lunarlight-architect`, S) gateway's discord loop tests hang under
      the mutants of `driven.rs:291:9` and `295:46`, fill every nextest
      slot, and the mutants are counted as timed out, not caught; which
      depends on the runner's slots. Change: the driver's own tests, which
      ask one wait at a time and fail at once, run first under the
      mutants profile, and the run ends at their failure.
- [x] **Q16.30 workerd's TLS fails at the first read.** (S) workerd
      answers a TLS that fails to begin at the first read or write, not
      at the connect; the workers example excuses the testkit case.
      Change: the testkit suite takes a late failure as what an adapter
      may answer, and the example excuses nothing.
- [x] **Q16.31 The test doubles refuse what the adapters refuse.** (S)
      `testkit::ScriptedHttp` and `cassette::Replay` answer a request
      with a header that cannot be written (Q16.25), which every
      adapter refuses, so a consumer's test passes where production
      fails. Change: both ask `Headers::unsendable` first and refuse as
      the adapters do.
- [x] **Q16.32 One reader of a `Content-Length`.** (S) oci's `read.rs`
      reads a blob's `Content-Length` with digits of its own, beside
      http's reader that `Response::announced_length` uses. Change: oci
      reads it through http's digits.

## Q17 The review of 2026-12-12, of `66d36e10..2ce4436a`

Notes with the inputs are in the reviewers' write-ups; each item below
holds what a fixer needs.

- [x] **Q17.1 TS writes a caller's agent into a header unchecked.**
      (agent: `lunarlight-bindings`, S; first, it is a hole) activitypub's
      `fetch`, `outbox`, `webfinger` and `nodeinfo` and mail's
      `identified` put the agent into a `User-Agent` literal, past
      `withHeader` and `run`. `"app/1.0\r\nX-Admin: 1"` is a second
      header in TS; Rust holds the request unsendable and PHP throws
      `HeaderError(value, 7)`. Change: every TS header goes through
      `withHeader`; vectors for it in activitypub and mail.
- [x] **Q17.2 A next page with a login in it is followed.** (S)
      `Response::next_page` and `Base::holds` compare origins with the
      login dropped, so `<https://x:y@api.github.com/…?page=2>` is
      followed, and reqwest adds `Authorization: Basic` beside the
      bearer, which fetch refuses. Change: a resolved URL with `@` in its
      authority is refused; `next/` vector.
- [x] **Q17.3 A header's value is held to RFC 9110.** (S) The rule
      refuses only CR, LF and NUL; hyper refuses other control bytes and
      fetch trims spaces at the ends, so the clients send different
      bytes. Change: a value is a field-value (no control byte but a tab
      inside, no white space at either end) in every language; the
      `call/request/` vectors follow.
- [x] **Q17.4 One refusal of an unsendable request.** (S, with Q16.31)
      Each adapter refuses one its own way, cassette copies the header
      rule in three languages, and the doubles answer it. Change:
      `Request::unsendable() -> Option<HttpError>` in http, which every
      adapter, testkit and cassette's replay ask; http's rule public.
- [x] **Q17.5 A header replaced keeps the refusal of the one before.**
      (S) `.identified("bot\n").replacing("User-Agent", "bot")` is
      refused, naming the header given first, in every language: the
      twins throw when a header is given, so the first refusal stays
      (rule 4, Q18.1).
- [x] **Q17.6 Lambda's cookies vanish on a NUL.** (S) `aws/src/lambda.rs`
      builds the Cookie with `Headers::add`, so `session=a\u0000b` is
      dropped and the request marked unsendable. Change: received
      headers are built with `Headers::received`.
- [x] **Q17.7 forge holds a next page and an issued token as given.** (S)
      `list.rs` exposes the next URL and sends it as plain text, so a
      signed query shows in `Debug`; `app.rs` takes an installation
      token GitHub answers without `Credential`, blamed later on the
      caller as `BadToken`. Change: the URL stays a `SecretText`; an
      answered token that fails is `no_token`.
- [x] **Q17.8 TS waits come out a millisecond short.** (S; Q16.26 done
      now) `secondsOf` goes through a double: `Retry-After: 8389202.894`,
      `RateLimit-Reset: 999999999.005` and gateway's `1.005` each answer
      one millisecond less than Rust. Change: Q16.26, with these three as
      vectors.
- [x] **Q17.9 ical TS reads a zone at three instants.** (S) `zone.ts`
      `Database.offsets` samples three, where Rust reads every change in
      the six days; two changes in the span make TS drop or cut an
      occurrence. Also `text.ts:34`: `"a\r\u0000\nb"` escapes to
      `a\n\nb` in Rust and `a\nb` in TS. Change: every offset in the
      span; line breaks joined before control characters are taken out;
      vectors for both.
- [x] **Q17.10 Small twin gaps.** (S) ical TS bounds its window to the
      millisecond; TS `digestBy` takes any case where `Hash::named` takes
      the exact name; `readDecimalDuration` builds the whole number
      before it bounds it (a 4 MB number takes 5 s). Change: as Rust
      does in each; the digit bound first.
- [x] **Q17.11 One reading of a host's brackets and port.** (S) Brackets
      are stripped seven times, and oci reads a registry's port with its
      own parser: `registry.example:000443` is refused by oci and read as
      443 by http. Change: every one through `http::base::host_and_port`.
- [x] **Q17.12 One rule for a user agent.** (S) oauth refuses a tab in
      a `User-Agent`, the other crates send one, and oauth checks a
      token with a stricter rule of its own than `Credential`. Change:
      both through http's rules (Q17.3, `Credential`).
- [x] **Q17.13 The PHP http runner says what it passes over.** (S) It
      answers neither `credential/` nor `next/` and its doc comment does
      not say so. Change: name them in `PASSED_OVER` with why.
- [x] **Q17.14 webhook writes a delivery id into a header unchecked.**
      (agent: `lunarlight-webhook`, S; first, it is a hole) `sign`
      checks a caller's delivery id only for empty and `.`, so a CR or
      LF in it writes a second header, in Rust and TS. Change: the id is
      held to http's header rule (`Headers::unwritable`, Q17.3) when it
      is given, with vectors in every language.
- [x] **Q17.15 One instant to the nanosecond in TS.** (S) http's
      `Timestamp` is a `[seconds, nanos]` pair and ical's instants are a
      `bigint` of nanoseconds since 1970. Change: one `bigint` form in
      `bytes`, as `Temporal.Instant` holds it, with http's moved onto it.
- [x] **Q17.16 Copies the Q17 work left.** (S)
      `Credential::new(..).is_ok()` used as a yes or no in oauth
      (`token.rs:180`), where TS asks `refusal()`: `Credential::holds`.
      The same `enum Refused { Crate, Header }` in three Rust vector
      runners (activitypub, forge, mail).
- [x] **Q17.17 A Twilio key id that makes its header two readings.**
      (agent: `lunarlight-webhook`, S) A key id holding `,` or `=` is
      written into Twilio's settings header as given, so the header
      reads as other settings. Change: such an id is refused as
      `unwritable` in every language, with vectors.
- [x] **Q17.18 Postgres says the database closed a connection it did
      not.** (S) When the server answers the connection check with an
      error that leaves the connection open, the store gives it up and
      says "the database closed it". Change: the check's own error is
      the reason given.

Q17.3's stricter reading of a cassette's header values stays in format
v1: no recorder writes such a value and no client could send one, and
the recorder trims a received value to one (Q18.3). The owner was asked
twice on 2026-12-12 and has not answered; the recommended answer is
taken until they do.

## Q18 The review of 2026-12-12, of `2ce4436a..c2969210`

- [x] **Q18.1 A header refused is refused alike in every language.**
      (agent: `lunarlight-extractor`, S; first) Rust's `Headers::set`
      clears the refusal of the name it sets (Q17.5), where TS and PHP
      throw when the header is given: a request given `Accept:
      "text/html\r\nX-Admin: 1"` and then `json` is `ok` in Rust and
      `{error: value, at: 9}` in the twins. The vector that asked it was
      taken out. Change: the first refusal stays (rule 4), the vector
      comes back, and the head of the Rust runner says the rule as it is.
- [x] **Q18.2 A header value is ASCII.** (S) `Headers::unwritable` keeps
      bytes from 0x80, which reqwest sends as UTF-8 and fetch sends as
      one byte or refuses; the doubles answer both. Change: a value past
      ASCII is refused in every language, as `Credential` refuses it
      (taken as recommended; the owner was asked on 2026-12-12 and has
      not answered); `call/request/` vectors and l1 follow.
- [x] **Q18.3 The recorder writes what it can read back.** (S) It writes
      a received header as it arrived and reads its own output with the
      stricter reader, so a value with a space at its end fails a recording. Change: a
      received value is written trimmed to a field-value; test.
- [x] **Q18.4 sse's event id is held to http's rule.** (S; a server can
      stop a client reconnecting) `reconnect` refuses only CR, LF and
      NUL, so an id of `7` with a space after it is taken by sse and refused by http, in every
      language. Change: the id is held to `Headers::unwritable` (or a
      rule below both); vectors.
- [x] **Q18.5 Two stores counting from one nonce meet.** (S) Two
      `DynamoDb::with_nonce` stores given the same nonce both count from
      0, so one's conditional write can land over the other's. Change:
      one counter per nonce in the process; the doc says a nonce per
      store or process.
- [x] **Q18.6 A named AWS signature and a cassette's match.** (S) Every
      AWS `Authorization` now holds a named secret, so a test matching on
      it against a recording made with named credentials no longer
      matches. Change: cassette matches a named secret it does not hold
      by name alone, or the doc says how a test matches AWS.
- [x] **Q18.7 What the Q17 work left untested.** (S) activitypub's padded
      Host test lost its padding (`inbox.rs:203`'s trim is unasked: build
      it with `Headers::received`); `fuzz_targets/forge_read.rs` and
      `llm_read.rs` build response headers with `Headers::add`, which
      drops inputs (use `received`); TS ical samples a zone every 6 hours
      with nothing checking that no zone changes twice in that time (a
      test over tzdata); no forge vector asks a next page with a login
      (`pages/link-with-a-login`).
- [x] **Q18.8 Small answers that differ.** (S) TS mail writes a wait of
      `0.0000001` s as `1e-7 s`; PHP ical passes over two escape vectors
      it answers wrongly and should name them as such.
- [x] **Q18.10 Two pure-PHP commits that are not security fixes.**
      8fbb0e27 (activitypub's account port) and c4d586ec (cassette) keep
      the PHP twins agreeing but are not holes, which P4.0 forbids. The
      owner counts agreement as a fix, so both stand.
- [x] **Q18.11 A test that needs `Temporal` runs somewhere.** (agent:
      `lunarlight-architect`, S) ical's test that no zone changes twice
      within its 6-hour step walks the changes with `Temporal`, which
      Node 24 lacks, so CI skips it. The packages promise Node 24, which
      CI tests. Change: the pnpm action takes a Node version, and one TS
      job on Node 26 (LTS) runs the tests that need it, failing where
      one skips.
- [x] **Q18.12 A shard compiles only the names it tests.** (agent:
      `lunarlight-architect`, S) Every mutants shard is handed the `--re`
      patterns of all a push takes and deals them round-robin, and
      cargo-mutants compiles them as one: at 960 names they compile, and
      at 2400 (150 a shard) "Failed to compile examine_re regex" stopped
      every shard. Change: the bases job deals the names and each shard
      is given its own, so a shard can test more than 60; then a shard
      takes more, as its time allows.
- [x] **Q18.13 No test names its scratch by a process's id.** (S) CI keeps
      the target between runs and a fresh runner gives the same ids, so a
      test's directory named by one may hold what an earlier run wrote:
      testkit's golden refresh test failed so (4b5b7ddb and e91ce80e draw
      the name instead). store-sqlite's `databases/sqlite.rs`,
      files-std's `conformance.rs` and egress-workers' `workerd.rs` name
      theirs the same way. Change: each draws its name, or starts from a
      directory it made empty; an arch rule refuses `process::id` in a
      test's path.
- [x] **Q18.14 A mutant that eats the runner fails alone.** (agent:
      `lunarlight-architect`, S) Five shards of run 48934962066 lost their
      runner to a mutant that grows without end (one `arch` scanner loop
      pushing a string a turn, since rewritten; likely ical expansions),
      and a dead runner uploads nothing, so all 150 of its names went
      unreported. Change: each mutant's test runs under a memory bound
      (`systemd-run --scope -p MemoryMax=` or `ulimit -v`), so it fails
      as missed or timed out and the shard goes on.
- [x] **Q18.15 Every language's copy check holds one floor.** (agent:
      `lunarlight-architect`, S) TS `twice` compares a top-level
      function under `src/` from 8 tokens and a file-level constant by its
      value; Rust and PHP compare every function from 20 and every
      constant by its tokens, while `arch/src/twice.rs` says the three hold
      the same floor. Change: Rust and PHP take the same helper floor and
      constant rule, and the copies that surface are made one.
- [x] **Q18.16 Copies the Q16.24 and Q17.15 work saw.** (S) The second a
      `Date` is in (`Math.floor(date.getTime() / 1000)`) is written in TS
      vapid, oauth `assertion`, token `format`, schedule `zone` and as
      webhook's `secondsOf`, which rounds down where bytes' `secondsOf`
      cuts toward 1970 under the same name; crypto-rustcrypto's
      `push.ts` and `push.rs` read their header big-endian by hand.
      Change: bytes' `secondIn` everywhere, webhook's helper renamed or
      gone, and both push readers on the crate's and bytes' readers.
- [x] **Q18.17 Two choices taken by default, open to the owner.** (S) Asked
      2026-12-12 with no answer, so the recommended one stands until
      changed, and the owner let them stand:
      - oauth keeps its own check of a refusal code's shape and no
        dependency on slack, since OAuth's registry and Slack's API are
        two vocabularies; the other ways were one L0 home for the check,
        or oauth calling slack's.
      - The pure-PHP webhook `Signer` refuses a key id holding `,` or `=`
        (Q17.17) as a security fix, since such an id adds a parameter to
        the signature header; the other way was to revert it and let the
        package's runner pass over those two vectors.
- [x] **Q18.18 One way to write a secret with each secret replaced.** (S)
      `http::error::shown`, `cassette::marker::marked` and aws
      `preview::emptied` each write a `SecretText` with every secret in it
      swapped for a stand-in. Change: one `SecretText` method that takes
      what to write for each secret, and the three call it.
- [x] **Q18.19 One big-endian reader, in a crate of its own.** (S, owner)
      webauthn's `reader.rs` and crypto-rustcrypto's crate-private
      `reader.rs` each read bytes big-endian, and socket's `frame.rs`
      reads its close code so by hand. No L0 crate fits a reader (`cbor`
      reads CBOR with errors of its own), so the proposal is a new L0
      `lunarlight-bytes` with no dependencies and one `Reader` (`take`,
      `array`, `byte`, `u16`, `u32`, a field counted by one or two bytes,
      `left`, `end`), the twin of TS bytes' `ByteReader`. Asked 2026-12-12
      with no answer; until then each crate keeps its own. Beside it,
      crypto's `jws`, `vapid`, `agreement` and `public` and webauthn's
      `origin` encode base64url inline with the engine.
- [x] **Q18.20 Copies the Q18.15 work saw.** (S) crypto's `agreement`,
      `jwk`, `jws`, `push` and `vapid` decode base64url inline beside
      `decode_base64url`; token and webauthn each keep an `encoded`
      wrapper below the helper floor; forge `repository.rs` has the doc
      comment of `segment` above `numbered`. Change: crypto calls its own
      decoder, the two wrappers go, and each comment sits on its item.
- [x] **Q18.21 What the P9.50 work left.** (S) Six crates ask whether a
      request was refused before it left as
      `matches!(kind, Refused | Unsendable)`: one `UnansweredKind` method,
      with its twins and the shape of the `unanswered/kind` vectors.
      Taken by default, open to the owner: a socket `Handshake`'s
      unsendable header stays `Refused` beside its policy refusal until a
      caller asks to tell them apart; an adapter's own refusals (fetch's
      GET with a body, spin's URL) and dynamodb's unreadable endpoint stay
      `Refused`; the gateway says `Unreachable` for an unsendable request;
      TS `run` still throws a `HeaderError` for a header it cannot write.
- [x] **Q18.22 What the per-crate builds and the twice rule let by.** (S)
      `alone.sh` passes a crate whose features alone warn, so six warnings
      of crypto-rustcrypto went unseen; the twice rule takes a typed
      closure parameter (`|name: T|`, and any after the first comma) as
      unbound, so a function of that name is not hidden by it; clippy's
      pedantic lints warn on `verifying.rs`'s `made` with one family of
      crypto-rustcrypto alone, and no job runs clippy per feature.
      Change: `alone.sh` builds with `-D warnings`, the rule binds every
      closure parameter, and the per-feature build runs clippy.
- [x] **Q18.23 One mutants action for both workspaces.** (S) The
      `extension-whole` job in `whole.yml` repeats the steps of
      `.github/actions/mutants`, which runs the root workspace's
      `mutants.sh` alone. Change: the action takes a working directory
      and a command, and both whole-run jobs call it.
- [x] **Q18.24 One way to read a refusal from the bridge.** (S, with
      P4.0) `words()`, which asks the bridge for a refusal's message, is
      written in the extension's webhook, locale and redact modules alike;
      `locale::refusal`, `webhook::refusal` and `webhook::sign::unsigned`
      each map a kind to an enum case or to an `Error` naming the failure;
      statement's `Unreadable` and gettext's `Unevaluable` each build their
      kind with `ZendStr::new`. Change: one helper for each in
      `failure.rs`, generic over the bridge component, that each calls.
- [x] **Q18.25 The readmes rule reads no PHP packages.** (S) `lunarlight-arch`'s
      `readmes.rs` (lines 9 and 259) and its tests still look under
      `packages/php`, which holds only the stubs package. Change: the rule
      reads the crates and the TypeScript packages, and the stubs package
      if it has a README to hold.
- [x] **Q18.26 Redact's patterns say why they are PCRE-safe.** (S) The
      shapes' patterns in `shape.rs`, `shape/syntax.rs` and `block.rs` are
      written so Rust, PCRE and JavaScript read them alike, and the reason
      given was the PHP twins. They are published in `tables.json` as data
      any language reads, so they stay PCRE-safe. Change: `shape.rs` says
      that is the reason.

## Q19 The review of 2026-12-13, of `f4afc97e..5a56fba7`

- [x] **Q19.1 A poll that fails on a later page skips what it held.** (S)
      `poll.rs` and its TypeScript twin: a later page that is no success
      leaves the read uncut, and the cursor takes the first page's
      validators and newest time, so the items of the failed page are
      never read. Change: such a read is cut, and its cursor skips nothing
      unread; the two vectors that pinned the old answer say so.
- [x] **Q19.2 An item at the mark's time is asked of the seen ids.** (S)
      `Cursor::knows` takes an item whose time equals the mark as read
      without asking `seen`, so with whole-second times an item made in
      the same second as the last one read is dropped. Change: an item at
      the mark is known only if its id was seen, with a vector of a new
      item at the mark.
- [x] **Q19.3 The TypeScript twins refuse what Rust's types cannot hold.**
      (S) `ByteReader.take(-1)`, `ReadBack.cursor(-1)` and
      `cursor(NaN)`, and `new ReadBack(c, NaN)` answer where Rust cannot
      be asked. Change: a length or count that is no non-negative integer
      is refused.
- [x] **Q19.4 Base64url and byte structures through their components.**
      (S) token (`format.rs`, `token.rs`, `mint.rs`) and oauth (`pkce.rs`)
      encode base64url by hand beside crypto's `encode_base64url`;
      store's `Pieced` head and testkit's aes128gcm header are read by
      hand beside bytes' `Reader`. Change: each calls the component.
- [x] **Q19.5 What the review asked of store and the extension.** (S)
      `with_closed` is named `with_closing`, as `closing()` reads it;
      store-postgres refuses an answer bound of zero; the extension's
      `registered`, which turns any pointer into a reference, is an
      `unsafe fn` whose callers each say why their pointer is sound.
- [x] **Q19.6 A zero statement timeout is no timeout.** (S)
      store-postgres sends `Options::statement` as the server's
      `statement_timeout`, and Postgres reads zero as none, so
      `statement: Duration::ZERO` lets a statement run without end; a zero
      connect timeout asks the same question. Change: each is held as the
      answer bound is, by a type that refuses zero when it is made.

Not taken: `Columns::IntegersAndText` checking a statement's columns
before it runs. It refuses a column as a row brings it, as the consumer's
reader it matches does (P9.52).

## Q20 The review of 2026-12-13, of `5a56fba7..2febce01`

- [x] **Q20.1 A poll's cursor prints a private feed's links.** (S)
      `lunarlight_http::Cursor` and `ReadBack` derive `Debug`, and a feed
      poll keeps an entry's link as its id where it has none, so
      `format!("{:?}", polled.cursor())` prints `?token=…` that feed's own
      `Polled` and `Entry` hide. Change: both write their `Debug` by hand,
      with the count of ids in place of the ids, in Rust and TS alike.
- [x] **Q20.2 Forgejo's issues are read back by the time they were
      made.** (S) The Forgejo listing asks for no order and lists the
      newest made first, while the poll weighs an issue by when it last
      changed, so an old issue changed on a later page is never found and
      the read is not cut. Change: the listing a poll reads asks with
      `since` at the cursor's mark, which `Issues::since` already writes,
      wherever the forge cannot sort by the last change.
- [x] **Q20.3 A feed that answers no entries forgets what it had seen.**
      (S) Feed's poll remembers twice the entries listed, so a feed that
      answers none once keeps no id, and an entry without a time comes
      back at the next poll. Change: it never remembers fewer than the
      cursor before, within `Options::entries`.
- [x] **Q20.4 Commits and releases listed out of their order.** (S) A
      merge of commits dated before the known head, or a release
      published long after it was made, can sit past the first page,
      which the read stops at. Change: the doc of each says the read
      finds what the forge lists ahead of what was read, or the read is
      cut where nothing proves it reached the mark.
- [x] **Q20.5 One shape of a poll's answer.** (M) forge's and feed's
      `Polled`, its `done`, and the loop that keeps an item the poll
      before did not know, once each, are written twice. Change: http
      holds a generic `Polled<T>` and the check of an item fresh to this
      poll, in Rust and TS, and forge and feed call them.
- [x] **Q20.6 One check of a count in TypeScript.** (S) http's `counted`
      and gateway's Slack and Discord checks repeat bytes' `counts`.
      Change: bytes exports the one check, with the caller's words, and
      each calls it.
- [x] **Q20.7 A timeout Postgres cannot hold.** (S) Postgres refuses a
      `statement_timeout` past `INT_MAX` milliseconds, about 24.8 days,
      so `Timeout::new(Duration::MAX)` as `statement` is taken and then
      fails at login. Change: the bound a `Timeout` can hold is refused
      when it is made, or each field says what it does with one past it.
- [x] **Q20.8 What a zero egress timeout means.** (S)
      `lunarlight-egress`'s `Policy.connect` and `Policy.total` are plain
      `Duration`s. Change: find what zero does there, and hold each as
      store-postgres's `Timeout` is where zero is no bound.
- [x] **Q20.9 testkit's tests build with its features alone.** (S)
      testkit's integration tests and `conformance/tests.rs` name what
      only its default features bring, so a test build with fewer fails.
      Change: each is gated on the features it needs, and the feature
      check builds them.
- [x] **Q20.10 A Forgejo issue poll trusts a first page that did not
      change.** (S) forge asks a poll of issues with the cursor's
      validators on every forge, and a 304 ends the read. Forgejo lists
      issues by when each was made, so where more than a page changed at
      or after the mark, an issue changed since can sit past a first page
      that answers nothing changed. Change: a Forgejo issue poll asks with
      no validators, as `ReadBack::whole` does, in Rust and TS.

## Q21 The review of 2026-12-13, of `2febce01..30f6de70`

- [x] **Q21.1 A Forgejo issue poll's first read sets the wrong mark.**
      (S) A poll with no mark reads its first page alone, and Forgejo
      lists issues by when each was made, so the mark is the newest
      change on that page and not in the repository. The next poll asks
      since it and finds as fresh an older issue changed before the first
      poll. Change: a first Forgejo issue poll is read whole, in Rust and
      TS, with a vector.
- [x] **Q21.2 A stamped item prints its id.** (S) `Stamped` derives
      `Debug`, and a feed poll stamps an entry by its link where it has
      no id, so a private feed's credential prints, as `Cursor` hid it.
      Change: `Stamped` writes its `Debug` and Node's inspector by hand,
      with its time and no id.
- [x] **Q21.3 An egress timeout under a millisecond is none.** (S) The
      fetch and Workers adapters write a timeout in whole milliseconds by
      truncating, so 500µs is a timer of 0 that fails every request.
      Change: each rounds up, as store-postgres does.
- [x] **Q21.4 One timeout type.** (S) egress's and store-postgres's
      `Timeout` and `NoTimeout` are the same type twice. Change: one
      `Timeout`, refusing zero and written in milliseconds rounded up,
      held in `lunarlight-clock`, below both; store-postgres holds its
      ceiling over it.
- [x] **Q21.5 The answer bound is held to the same ceiling.** (S)
      store-postgres's crate doc says the answer bound is as long as the
      caller likes, but it is a `Timeout`, held to 2³¹−1 milliseconds.
      Change: the doc says so.
- [ ] **Q21.6 The mail vendors' fuzz target builds.** (S)
      `fuzz/fuzz_targets/mail_vendors.rs` calls `Api::postmark` as if it
      could not fail and `Api::mailgun` without its secret, so it does not
      compile, and nothing in a push's checks builds it. Change:
      it calls them as they are, and a push builds every fuzz target.

## Q22 The review of 2026-12-13, of `81d4e10a..ea46a80e`

- [ ] **Q22.1 An upload's location may carry a login.** (S) `oci`'s
      `put_to` checks the origin of the `Location` an upload answers
      with, and the origin leaves a login out, so
      `https://u:p@registry.example/v2/a/blobs/uploads/x` is followed and
      the PUT carries the session's credential beside the login the
      server wrote. A redirect, a realm and `next_page` each refuse a
      login. Change: one public check in `http` for a URL that carries a
      login, which `read.rs`, `session.rs` and `push.rs` call, and a
      `Location` with a login is refused as `Elsewhere`, with a vector.
- [ ] **Q22.2 Belgium takes a check of 00.** (S) `ident`'s `belgium`
      tests `mod 97 of the first eight + check ≡ 0`, so where the first
      eight are a multiple of 97 the check `00` passes, and
      `BE0000009700` is taken; the check is 97 there. Change: the check
      is `97 − (first eight mod 97)`, in Rust and TS, with a vector.
- [ ] **Q22.3 A Czech birth number's remainder of 10 after 1985.** (S)
      `birth_number` takes a whole that leaves 10 with a last digit of 0
      in every year, and only numbers given out before 1985 may.
      `CZ8501011300` is taken. Change: the exception holds where the
      birth date is before 1985, in Rust and TS, with a vector.
- [ ] **Q22.4 A country's letters fold as Unicode in TS.** (S) TS
      `countryOfPrefix` and `countryOfIso` fold with `toUpperCase`, so
      `ıt` is `IT` and `ſe` is `SE`, where Rust's `eq_ignore_ascii_case`
      refuses both. Change: `bytes`' `upper`, and a vector with a
      non-ASCII country.
- [ ] **Q22.5 A lenient index passes over an entry whose digest is
      nonsense.** (S) `Descriptor::entry` refuses a missing media type
      or size before it reads the digest, so `Lenient` passes over
      `{"digest":"nonsense"}`, where its doc says a digest that is not
      one is refused all the same. Change: the digest is read first,
      with a vector.
- [ ] **Q22.6 A French number whose key is `FR`.** (S) `ident`'s
      `read_in` strips the prefix before it checks, so a number written
      without one whose old key is the letters `FR` loses its key and is
      refused for its length. Change: where the stripped reading fails,
      the whole is read, with a vector.
- [ ] **Q22.7 `Polled::items` says what `Every` does not.** (S) Its doc
      says the items are those the poll before had not read, each once;
      forge's `Every` hands back known items and keeps repeats. Change:
      the doc defers to the flow that made it.
- [ ] **Q22.8 `every()` in TS shares the poll it came from.** (S) Rust's
      `every(self)` takes the poll over and `step` is private; TS wraps
      the same `Poll`, and `step` is public, marked `@internal`, so a
      caller using both reads a mix of each other's items. Change: the
      TS poll is taken over, and `step` is private to the module.
- [ ] **Q22.9 Copies of this batch.** (S each) Gregorian days in a month
      in `redact`'s `alike.rs` and `ident`'s `text.rs` (redact depends on
      ident: one public check there); oci's `named` folds over `led()`'s
      answer only to rename its secret (`led` takes a name).
- [ ] **Q22.10 Small things.** (S) TS redact's `elevenTest` decodes the
      whole match before its length check (1 MB to answer no); ident's TS
      runner takes `country`, `plan` and `from` on every kind and its
      `kinded(…, () => 1)` is the default; doc lines left unwrapped in
      `feed/src/lib.rs`, `oci/src/lib.rs`, TS forge's README and
      `index.ts`, with "asked as ever" and "as it was" said as what is;
      `kvk.rs` says what the Chamber's numbers are, in the present.
- [ ] **Q22.11 An IPv4-compatible address is refused.** (S) `ip`'s
      `public` judges an address in `::/96` by the IPv4 address it
      carries, so `::8.8.8.8` is public. RFC 4291 deprecates the form and
      no stack routes it. Change (the owner, 2026-12-13): every address
      in `::/96` is refused, in `ip` and `egress`, in every language,
      with vectors.

- [ ] **Q22.12 A mutant marked as one no test can kill.** (S) TS
      redact's `bsn` checks a run's length before `lossy` decodes it,
      which changes no answer, so the check carries a `Stryker disable`
      line, as `crypto`'s `mldsa.ts` does; the rule allows no skip.
      Change: the 11-test reads the run's bytes as they are, so no
      decoding comes before the length, and both lines go.
- [ ] **Q22.13 ident's Rust runner takes stray fields.** (S) It answers
      a vector with a `country`, `plan` or `from` its kind does not read,
      where the TS runner refuses one. Change: each kind takes its own.
- [ ] **Q22.14 The Gregorian calendar in TS, five times.** (S) The
      leap-year rule is written in `crypto/src/x509/fields.ts`,
      `http/src/date.ts`, `schedule/src/calendar.ts` and
      `statement/src/own/date.ts` beside `ident`'s `realDate`, and `bytes`
      has a `calendar.ts` no Rust crate mirrors. Change: one check, in
      the package below them all, that each calls, and the same in Rust
      where a crate copies it.

## Q23 What the re-plan of 2026-12-13 found

- [ ] **Q23.1 A secret in a URL's path.** (S) `redact` and `cassette`
      hide a secret in a URL's query and headers, and not one carried in
      its path, as Slack's and Discord's webhook URLs carry theirs.
      Change: both hide a path's secret segments, with vectors in every
      language.
- [ ] **Q23.2 A test's stray request is refused.** (S) testkit's HTTP
      fake answers a request no expectation names. Change: by default it
      refuses one, and a test that wants otherwise says so.
      Decided (the owner, 2026-12-13): an arch rule holds every test
      that makes a `ScriptedHttp` or a `Replay` to end it with
      `finish()`, unless it is built with `.strays_answered()`, which
      says so; testkit's `src` keeps its no-panic rule.
- [ ] **Q23.3 No mutant is skipped.** (M) The TS packages hold 69
      `Stryker disable` lines, each calling a mutant one no test can
      kill, and `mutants.test.ts` checks each has a reason. Rust skips
      none. Change (the owner, 2026-12-13): every one goes, each mutant
      killed by a test or the code rewritten so it cannot arise, package
      by package, and `mutants.test.ts` fails on any disable.
- [ ] **Q23.4 The rest of what testkit should hold.** (S each) Q13.9's
      named copies are gone; `twice.txt` still lists more under it: the
      cassette and redact gate, `Room`, crypto's `base64`, doctor's and
      shown's `held` and quote, workerd's start, egress's `answering` and
      `moved`, feed's `shown`, files' `Memory`, forge's and oci's
      `finish`, http's `parameter`, redact's `texts`, the stores' `key`s
      and glob's `reference`; the hex helpers of webhook's and http's
      vector runners; a future polled once with a waker of its own in the
      Spin examples, fastly-kv's `race` example and the hidden lines of
      pace's, token's and testkit's doc tests. Change: each goes, or its
      group's reason in `twice.txt` says why it stays.
- [ ] **Q23.5 Every crate asks `http` whether a URL carries a login.**
      (S) `http`'s `has_login` reads a login as both RFC 3986 and the
      WHATWG reading do, and oci, egress and feed ask it; `activitypub`'s
      `id.rs` and `webfinger.rs`, `gateway`'s `address.rs` and
      `cassette`'s `address` and `is_address` still ask the `url` crate.
      Change: each asks `http`, with vectors; cassette's recorded bytes
      unchanged, its format being frozen.
- [ ] **Q23.6 One refusal on a line in TS.** (S) The crates share
      `lines`' `Refusal`; TS's `JsonError` and `YamlError` repeat its
      shape, and `lineOf` is listed twice in
      `packages/ts/tools/twice.txt`. Change: one class in TS `bytes`,
      beside `RefusedAt`, that xml, hls, feed, json and yaml's twins use.
- [ ] **Q23.7 TS webhook's README says WebCrypto checks Ed25519.** (S)
      Its line 164 says so; the code checks it with `crypto-rustcrypto`.
      Change: the README says what the code does.
- [ ] **Q23.8 PHP's ID-token check takes a clock.** (S) Rust and TS
      webhook take the time through the Clock port; the extension's check
      takes `?DateTimeInterface $now`. Change (the owner, 2026-12-13): it
      takes a PSR-20 `ClockInterface`, as the Composer package requires
      `psr/clock`, with the stubs and tests following.
- [ ] **Q23.9 An ID token held to its hashes.** (S) A token without
      `at_hash` or `c_hash` passes where the rules name an access token or
      a code, as OIDC Core allows. Change (the owner, 2026-12-13): a rule,
      `require_hashes`, refuses one that lacks the hash of what the rules
      name, in Rust, the bridge, TS and PHP, with vectors.
- [ ] **Q23.10 Every PHP check that reads the time takes a clock.** (S)
      `IdTokenRules` takes an optional PSR-20 `ClockInterface`;
      `Verifier::verify` and `OpenId::verify` take `?DateTimeInterface
      $now` where their Rust twins take a `Clock`. Change: both take
      `?ClockInterface $clock` the same way. `Signer::sign`'s instant and
      `Verified::once`'s and `Seen::insert`'s deadlines stay values, as
      in Rust.
- [ ] **Q23.11 A calendar of its own.** (M) The one leap-year rule sits
      in `lunarlight-bytes`' `calendar` and TS bytes' `calendar.ts`, so a
      binary-structure reader holds a calendar too. Change (the owner,
      2026-12-13): a new L0 component, `lunarlight-calendar`, and its twin
      `@nightworksio/lunarlight-calendar`, hold the proleptic Gregorian
      calendar (a date as days from 1970 and back, the days of a month),
      with vectors in `vectors/calendar/`, its layer row, README, size
      budget and SPEC section; ident, ical and the TS packages that ask
      bytes for a date take it from there, and bytes keeps none of it.
- [ ] **Q23.12 A refusal on a line is counted alike.** (S) Rust's `lines`
      counts a refusal's line only in the start of the bytes that is text;
      TS's `RefusedOnLine` counts over all the bytes. Change: one way, held
      by a vector each reader's twins run.
- [ ] **Q23.13 The rest of TS's case folding.** (S) About 40
      `toLowerCase`/`toUpperCase` calls remain in TS sources beside bytes'
      `lower` and `upper`. Change: each that folds a protocol's ASCII
      text folds it with bytes', as Rust does; each that folds a
      language's text says why it is Unicode's.
- [ ] **Q23.14 A secret found in a URL is known for the recording.** (M)
      A cassette takes a secret out of a request's URL, path or query,
      and records it again where the answer echoes it, as a reset token
      in a hidden field, or where an earlier answer handed the URL out,
      as a mail API's answer holds the reset link. Change (the owner,
      2026-12-14): redact says what it took out (`Redactor::taken`), in
      Rust, the bridge, the module, TS and the extension, and a cassette
      holds each value it took from a request's URL, of
      `SHORTEST_FROM_URL` (8) characters or more, as a known secret of
      the whole recording: taken out of every exchange's headers and
      bodies, and refused by the leak gate; the format unchanged.
- [ ] **Q23.15 A statement's count has one home.** (S) "A statement's
      count is its own only where `total_changes()` moved" is written in
      store-d1's batch, store-durable-object's transaction and
      store-spin's SQL. Change (the owner, 2026-12-14):
      `lunarlight_store::sqlite::changed`, and every caller takes it.
- [ ] **Q23.16 A fraction is refused in one place.** (S) The refusal of
      a fraction where an integer was asked (its words, `Column` and
      `Said`) is written in store-sqlite, store-js's `integer()` and
      store-spin's `rows()`. Change (the owner, 2026-12-14): one
      constructor in `lunarlight_store::sqlite`, and every caller takes it.
- [ ] **Q23.17 TS http tells a path segment's value.** (S) TS mail's
      Graph and Gmail check a user's path segment against `''`, `'.'`
      and `'..'` by hand; Rust takes http's `is_segment_value`. Change
      (the owner, 2026-12-14): `isSegmentValue` in TS http, held to
      Rust's by a vector, and both callers take it.
- [ ] **Q23.18 ci reads a remote by gitconfig.** (S) `gitconfig`'s
      `Remote::read` and ci each read where a remote's URL points: ci
      reads Jenkins' `GIT_URL` into the job's repository. forge reads
      no remote, so the box is ci's. Change (the owner, 2026-12-14): ci
      takes gitconfig's and keeps none of its own; a GitLab project in a
      subgroup is its whole path, and a URL that names no repository on
      a forge gives none, so a token in it never reaches the job.
- [ ] **Q23.19 An error and its line, in testkit.** (S) The vector
      runners of line readers (ical, gitconfig, csv and others) each
      write "an error's kind, and its line where it has one". Change (the
      owner, 2026-12-14): one helper in testkit, every runner takes it.
