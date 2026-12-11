# Lunarlight — TODO, Q15: the review of 2026-12-11 (agent: per item)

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

- [ ] **Q15.1 A credential goes where `holds` says it may.** (agent:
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
- [ ] **Q15.2 One `RRULE` costs seconds and hundreds of MB.** (agent:
      `lunarlight-extractor`, S) `lunarlight-ical/src/walk.rs:422-436`
      lists every day and time of a period before `BYSETPOS` picks from
      them: `FREQ=YEARLY;BYSETPOS=1;BYHOUR=0,…,23;BYMINUTE=0,…,59;BYSECOND=0,…,60`
      is 257 MB a period over 400 periods. Change: `BYSETPOS` by index
      arithmetic, other rules over a lazy iterator, as the module doc
      (line 17) says.
- [ ] **Q15.3 `glob`'s `overlaps` is bounded by memory, not by its
      limit.** (agent: `lunarlight-extractor`, S–M) `glob.rs:612-640`
      keeps a `bool` for every pair of states and a stack that grows ahead
      of them: two 4096-byte globs that never meet take hundreds of MB, and
      `Limits::bytes(usize::MAX)` aborts on the allocation. Change: a sweep
      row by row over a bitset, and a bound past which the answer is the
      cautious one.
- [ ] **Q15.4 Escaping `&` is quadratic.** (agent:
      `lunarlight-extractor`, S) `lunarlight-markdown`
      `chat/escape.rs:58-81` and `html/escape.rs:49` look for the next `;`
      to the end of the text for each `&`. Change: look no further than the
      longest reference (32 bytes by name, 8 decimal, 9 hexadecimal), in
      one exact `reference` the three copies share (see Q15.30).
- [ ] **Q15.5 A WebAuthn ceremony issued in the future never ends.**
      (agent: `lunarlight-extractor`, S) `ceremony.rs:139-144` refuses only
      `now > issued + lifetime`. Change: an `issued` past `now` and a small
      skew is refused, with a vector.
- [ ] **Q15.6 The TS WebAuthn settings fail open.** (agent:
      `lunarlight-bindings`, S) `packages/ts/webauthn/src/settings.ts:136-152`
      and `ceremony.ts:88-91,132-134` take words, numbers and `now`
      unchecked: `userVerification: 'Required'` never asks for it,
      `lifetime: NaN` or `'300'` never expires, an Invalid Date `now` never
      expires; the arrays a party is built from stay the caller's
      (`settings.ts:137-152`, `party.ts:56-63`). Change: each word checked
      against its list, an integer lifetime, a finite `now`, the arrays
      copied and frozen.
- [ ] **Q15.7 TS WebAuthn reads `1.0` as a whole number.** (agent:
      `lunarlight-bindings`, M) `isSafeInteger` after `JSON.parse` takes
      `1.0` and `1e3`, which serde refuses (`ceremony.ts:146-147`,
      `record.ts:223-227`, `settings.ts:276,295`); a COSE `alg` past 2^53
      skips its check (`check.ts:188-194`). Change: `bytes.jsonTree` keeps
      a number's source text and the twins read integers from it, with
      vectors; `alg` read as a `bigint`.
- [ ] **Q15.8 OCI and OAuth credentials that cannot be carried are
      dropped.** (agent: `lunarlight-extractor`, S) `lunarlight-oci`
      `session.rs:276`, `registry.rs:184`: a login `Credentials::basic()`
      cannot write (a user holding `:`) sends the token request anonymous;
      `lunarlight-oauth/src/client.rs:133` the same for `Proof::Basic`.
      Change: `Credentials::new` refuses such a login, and oauth answers
      `Reason::Setting`.
- [ ] **Q15.9 The TLS of a proxy is the host's.** (agent:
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
- [ ] **Q15.10 A `ws:` handshake carries a secret where `Egress` is not
      used.** (agent: `lunarlight-extractor`, S) The rule is only in
      `egress/connect.rs:110`; `Native::open` sends `authorization` over
      `ws://`. Change: the rule in `Handshake::unsendable()`, which every
      adapter calls.
- [ ] **Q15.11 A WebSocket message is bounded by the caller alone.**
      (agent: `lunarlight-extractor`, S) `connect.rs:105-109` passes
      `Handshake.most` through unclamped. Change: clamp it to the policy's
      reads.
- [ ] **Q15.12 A Worker's socket says it is secured before TLS is.**
      (agent: `lunarlight-extractor`, S)
      `egress-workers/src/stream.rs:225-226` sets `secured` before the
      handshake ends, so a failed one lets `Guarded` write a secret, and a
      timed-out socket is never closed. Change: `secured` on success only,
      the socket closed otherwise.
- [ ] **Q15.13 AWS secrets leave an unwiped copy.** (agent:
      `lunarlight-extractor`, M) `lunarlight-aws/src/secrets.rs:215-221,279,312`
      promises the body wiped, but `lunarlight-json`'s `Document` keeps a
      decoded copy of each escaped string. Change: a `json` option that
      wipes its string store on drop, used here.
- [ ] **Q15.14 `Begun` prints its challenge.** (agent:
      `lunarlight-extractor`, S) `webauthn/src/ceremony.rs:221` derives
      `Debug` over `options`, which hold the challenge and the user's name.
      Change: a `Debug` that shows the ceremony alone.

### Q15.B Answers that differ

- [ ] **Q15.15 Chat waits nothing a header gives.** (agent:
      `lunarlight-extractor`, S) `lunarlight-chat/src/answer.rs:364,371`
      returns from `waited` through `?` before `Retry-After` and
      `X-RateLimit-Reset` are read, for Discord and Matrix;
      `vectors/chat/answer/matrix/limit-exceeded-by-its-header.json` holds
      the wrong answer. Change: the fallback, the vector, both twins.
- [ ] **Q15.16 One Slack error vocabulary.** (agent:
      `lunarlight-extractor`, S then M) `chat/src/answer.rs:40-51` lacks
      `token_expired`; `gateway/src/slack.rs:90` lacks `access_denied`,
      `ekm_access_denied` and `invalid_token`; both define `MOST_CODE`.
      Change: the codes now, then one list below both crates.
- [ ] **Q15.17 PHP passes over vectors the extension does not answer.**
      (agent: `lunarlight-bindings`, L, with P4.0) The `PASSED_OVER` lists
      of webhook, ci, config, crypto, forge, glob, ip, units and http say the
      extension answers them, but `bindings/php/Cargo.toml:62-65` builds
      locale, messageformat, redact, statement and webhook alone; webhook's
      127 `id-token/` cases are answered by neither. Change: the comments
      say what is true now; P4.0 adds each component to the extension with
      its vectors test.
- [ ] **Q15.18 The PHP extension folds webhook's new refusals.** (agent:
      `lunarlight-bindings`, M) `bindings/php/src/webhook/mod.rs:64-75`
      answers `critical` and `unfit_key` as `algorithm` and drops `timing`;
      `id_token.rs:43-50` has no `profile` or `fewest_rsa_bits`. Change:
      both kinds, `timing` and the two rules, with the extension's webhook
      vectors test (P9.41's "until P4.0" ends here).
- [ ] **Q15.19 TS webhook reads a refusal's sentence, not its detail.**
      (agent: `lunarlight-bindings`, S) `packages/ts/webhook/src/wasm.ts:381-384`
      and `handoff/src/thrown.ts:15-22` pass `Own` the message only and
      read `timing` and `what` back by `endsWith` and patterns. Change: the
      detail passed through and read.
- [ ] **Q15.20 `fewestRsaBits` past 2^32 differs through the module.**
      (agent: `lunarlight-bindings`, S) `bindings/bridge/src/webhook/id_token.rs:50`
      reads a `usize`. Change: `u64`.
- [ ] **Q15.21 forge's TS twin answers three inputs differently.**
      (agent: `lunarlight-bindings`, S) `packages/ts/forge/src/app.ts`:
      `"permissions": null` is taken (196, 237), an Invalid Date is signed
      (157-162), and integer-like permission names are reordered (415).
      Change: each as the crate answers, with vectors.
- [ ] **Q15.22 TS WebAuthn takes what Rust has no parameter for.**
      (agent: `lunarlight-bindings`, S) `response.ts:72-84` takes
      `transports` and `discoverable` unchecked, and the record it writes
      is one `fromJson` refuses. Change: the parameters go.
- [ ] **Q15.23 forge's constants are written by hand in its TS test.**
      (agent: `lunarlight-bindings`, M) There is no
      `crates/lunarlight-forge/tables.json`; `app.test.ts:57` writes
      `[60, 540, 600]`, and `MOST_TOKEN_REPOSITORIES` is never compared
      (AGENTS.md rule 4). Change: the table, read by `tables('forge')`.
- [ ] **Q15.24 The keyless ID-token screen never reaches the module.**
      (agent: `lunarlight-bindings`, M) `screenIdToken` is the package's
      own code and the bridge's `screen` is never sent (SPEC §2.3). Change:
      the glue exports it and the package hands it over.
- [ ] **Q15.25 The trim in TS `version` is quadratic.** (agent:
      `lunarlight-bindings`, S) `packages/ts/version/src/message.ts:82-84`
      runs an anchored `\s+$` on each line. Change: one trim from the end a
      character at a time in `bytes`, which config and statement take too
      (Q15.33).
- [ ] **Q15.26 Smaller differences.** (S each) forge `within`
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

- [ ] **Q15.27 The gateway drivers share their loop.** (M)
      `gateway/src/discord/driven.rs` and `slack/driven.rs`: `next()` is
      the same, `waited`, `heard` and `Debug` nearly.
- [ ] **Q15.28 One paged listing in `oci`.** (M) `catalog.rs:95-139`
      and `read.rs:184-221`.
- [ ] **Q15.29 One digest by algorithm.** (M) webauthn `tpm.rs:181-227`,
      `signature/src/digest.rs:21-55` and `oci/src/digest.rs:21-50`, into
      `lunarlight-crypto`; the TS `tpm.ts:116` and
      `activitypub/src/digest.ts:27` likewise.
- [ ] **Q15.30 One `&` reference rule in `markdown`.** (S)
      `chat/escape.rs:52`, `html/escape.rs:79` and `chat/inert.rs:194`
      (see Q15.4).
- [ ] **Q15.31 One JWT claims builder.** (M) forge `app.rs:120-170` and
      oauth `assertion.rs:111-175`, into `crypto::jws`.
- [ ] **Q15.32 The native adapters share their build errors and proxy
      reading.** (M) `egress-reqwest` `error.rs` and `http.rs:98-125`,
      `egress-tokio` `error.rs` and `proxy.rs:40-118`, into
      `lunarlight-native` behind `policy` (fixes Q15.26's `NO_PROXY`).
- [ ] **Q15.33 Smaller copies.** (S each) a WebSocket URL is read three
      times (tokio `socket.rs:73`, workers `rules.rs:42`, egress
      `connect.rs:135`) where a `Handshake::place()` would do;
      `egress/src/hosts.rs:96-102` repeats `Hosts::lists`; webauthn's UUID
      text (`encoding.rs:19-41`) beside `http::idempotency::is_uuid`, and
      its COSE key limits written twice beside crypto's `DEPTH`/`ITEMS`;
      in TS, `HOST_RANDOM`/`Random` in gateway `draw.ts:3-9` and token
      `token.ts:12-14`, webhook `clock.ts:8-15` beside bytes'
      `*_TIMESTAMP_MILLIS`, forge `byBytes` (`app.ts:252-263`, beside
      `compact.ts:51`), the Unicode trim in version, config `lines.ts:56-70`
      and statement `own/text.ts:10-20`, and webauthn's own `bytes`, key
      reading, `joined`, `same`, `object()`, `seconds`; `twice.test.ts`'s
      size floor lets these through.

### Q15.D Docs and rules

- [ ] **Q15.34 Docs that say otherwise than the code.** (S)
      `egress-tokio/src/lib.rs:32-35` (a too-long message is a close with
      1009, not an error); `SPEC.md:319` and
      `packages/ts/version/src/index.ts:4-5` (version carries `message/`
      too); webauthn `lib.rs:50`, `party.rs:131` and `README.md:52` say
      "no longer issued" (Google does not issue `android-safetynet`);
      `socket/src/guard.rs:33,44` keeps a `secured` no stream reads;
      `crypto/src/x509.rs:118` `Reading` lacks `#[non_exhaustive]`, and
      `pem.rs:163` misses `PGP PRIVATE KEY BLOCK`.
- [ ] **Q15.35 One rule for a header value a credential is written into.**
      (agent: `lunarlight-extractor`, M) A Bearer or Postmark token with a
      control character is put into its header as it is, in `mail` and
      elsewhere, and whether it is refused or goes out broken is each
      adapter's own header check. Change: `http` refuses such a header
      value where a request is built, in one place every crate goes
      through, with vectors; the crates that refuse a Basic credential
      when it is given (oci, oauth, mail, registry) keep that.
