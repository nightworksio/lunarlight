# Lunarlight — TODO, Q11: decided follow-ups (agent: per item)

Part of [TODO.md](../../TODO.md), where the open phases are. Q0 to Q10 are
in [quality.md](quality.md).

- [x] **Egress shares its own checks.** (agent: `lunarlight-extractor`, S) The
      "held to addresses, the host looks names up itself" refusal in
      `lunarlight-egress-fetch` `limits.rs` and `lunarlight-egress-spin`
      `asked.rs` moves into `lunarlight-egress`; `hosts.rs` and `origins.rs`
      read an allow-list entry one way; an origin is written to text in one
      place (it is written in `redirect.rs`, `destination.rs` and
      `origins.rs`); the duration-to-host-unit conversion of fetch and spin is shared.
- [ ] **Readers share their error shape.** (agent: `lunarlight-extractor`, M)
      `json`, `markdown`, `xml` and `yaml` each repeat the `Kind`
      paragraph and the `kind()`/`at()`/`Debug` pattern, and `twice.txt`
      lists the `Debug` and `Error::new` copies of feed, hls, json, xml and
      yaml: one shape in `lunarlight-lines`. Their names and kinds follow
      Q2.1.
- [ ] **Test helpers live in testkit.** (agent: `lunarlight-extractor`, S) The
      test-only `sendable` helper (doctor `check.rs`, `report.rs`; http
      `port/tests.rs`; clock `timer.rs`; store `kv/tests.rs`, `sql/tests.rs`;
      pace `testing.rs`) and pace's `all` join move to testkit. The withholder's
      5,271 answer lines are written once by the TS `expect.ts` and read by
      both the PHP and TS tests.
- [x] **The TS hand-off and the token check are shared.** (agent:
      `lunarlight-bindings`, S) The `useWasm`, matching and error-translation
      code of the redact, webhook and statement packages moves into
      `packages/ts/handoff` (fixing Q7.2's race and silent refusal on the way);
      the token-character check of cassette `read.rs` and http `field.rs`
      lives in http.
- [x] **One wait for retrying.** (agent: `lunarlight-extractor`, S)
      `backoff`, at L0, works out the wait, and `pace`'s `Retrying` and
      `problem`'s `Retry` both take it; `problem` keeps the wording of a
      failure that survived its retries. "Times" means one thing
      everywhere: `pace` counts the tries after the first and `problem`
      every attempt.
- [x] **Rust's answer wins where the wasm path and pure TS differ.** (agent:
      `lunarlight-bindings`, M) A report's rule order, an object reached
      twice, `toJSON` under a key, the kind `known`, `longestLine` in whole
      bytes, and token years outside ±9999 each get a vector; pure TS and PHP
      change to Rust's answer, and Rust changes first only where it is plainly
      wrong.
- [ ] **cassette writes through `lunarlight-json`.** (agent:
      `lunarlight-extractor`, M) json gets an option to quote strings plainly,
      as serde_json writes them; cassette moves onto it with format v1
      unchanged byte for byte.
- [x] **Measure `wasm-opt -Oz`.** (agent: `lunarlight-bindings`, S) On the
      redact, webhook and statement builds. Measured: `-Oz` makes a module
      smaller raw and larger gzipped, so the build runs binaryen 134's
      `-O1` with the passes that fold and drop, and the budgets are
      measured with it.
- [x] **`Clashing` names four places.** (agent: `lunarlight-extractor`, S) Its
      message and `problem`'s to-do list three ways a secret is given; with
      `EnvSecrets::holding` there are four.

- [ ] **One reader of `Authorization`, case-insensitive.** (agent:
      `lunarlight-webhook`, M) Webhook rows with a `Bearer` or `Basic`
      prefix (`vendors.rs`), `openid`'s bearer token and the ID-token
      check read the header through `lunarlight-http`'s `Authorization`,
      which matches the scheme word without regard to case (RFC 9110), and
      the webhook vectors gain a Basic case written `BASIC`, in every
      language. The reader is in http, and a Matrix case written `bearer`
      is a vector.

- [x] **Guard markdown-rs's crash.** (agent: `lunarlight-extractor`, M) First
      in line: `parse("1. ~~~\n-")` ends the process inside markdown-rs 1.0.0
      (an `unreachable!` in `to_mdast.rs`), which a wasm host cannot catch. It
      happens where a list item holds a fenced code block or an HTML block of
      kinds 1 to 5 still open where the item ends, and an item of the other
      list kind at a lower indent ends it. A line scan flags the candidates,
      `markdown::to_html` with the same constructs shows whether the generated
      lists nest, and `parse_as` refuses the rest with a kind of its own, with
      unit tests, vectors and a fuzz seed. The sentence in `parse.rs` that no
      Markdown is refused for its syntax changes with it. A minimal upstream
      issue is drafted for the owner, and posted only on the owner's yes.
- [x] **One crypto stack.** (agent: `lunarlight-extractor`, M) `webhook`
      reads and checks its keys through `lunarlight-crypto` (JWK and RSA in
      `openid.rs`, Ed25519 and HMAC in `check.rs`, `key_bytes` in
      `delivery.rs`). A pure-Rust RustCrypto adapter of the crypto ports
      builds for every wasm target, and `cargo deny` passes with no
      duplicate left unexplained: the right end state for `ring`'s
      getrandom and windows-sys duplicates is decided by the work itself,
      and the owner is asked only if it changes public API. Ed25519 is
      checked strictly (small-order keys and non-canonical points refused)
      in every language, with vectors for the edges.
- [x] **crypto gains its vectors, its twins and two readers.** (agent:
      `lunarlight-bindings` for the twins, `lunarlight-extractor` for Rust, M)
      `vectors/crypto/` holds key round trips, signing and verifying, and the
      sealed form. The PHP and TS packages are pure: they read keys, name
      the algorithms by Rust's names and say whether a key is taken
      (`takes`), and Ed25519 is in a `crypto-rustcrypto` package of each
      language; RSA, ECDSA and HMAC sign with the platform, and sealing is
      Rust's. Rust gains SEC1 `EC PRIVATE KEY` PEM and ECDSA signatures
      converted between DER and fixed length. In the tree.
- [ ] **The ID-token check takes every algorithm crypto names.** (agent:
      `lunarlight-webhook`, M) RS384/512, PS256/384/512 and ES256/384
      beside the RS256 and EdDSA of `openid::ALGORITHMS`, and
      `at_hash`/`c_hash` checked where a token carries them, with vectors
      in every language and a fuzz target `webhook_id_token`.
- [ ] **webhook takes the time through the Clock port.** (agent:
      `lunarlight-webhook`, M) Every check that takes `now: Timestamp`
      (`verify` and `verify_sent` in `check.rs`, `openid::verify`) takes
      `&impl Clock`, as `openid::Rules::check` does; the twins and the wasm
      glue follow, and the crate doc says who reads the clock.
- [ ] **More shared helpers.** (agent: `lunarlight-extractor`, S) One lenient
      RFC 2822 date reader in http for `http::date` and `feed`; one URL helper
      in http for joining against a base and stripping credentials (egress
      `destination.rs`, feed `link.rs`), with `secret`'s string forms on top;
      the `[REDACTED]` marker pinned by `vectors/secret/`; the
      xorshift `Draw`, the poll-once `ready` and the hex helpers of the tests
      in testkit.
- [x] **Credential words may name a secret.** (agent: `lunarlight-architect`,
      S) The arch rule on credential words in names lets a field or variant
      carry one when its type is `Secret` or `SecretText`, or when it holds no
      data; a plain string is still refused.
- [ ] **aws runs the whole published suite.** (agent: `lunarlight-extractor`,
      S) The suite's two cases that sign a session token,
      `get-vanilla-with-session-token` and `post-sts-header-before`, join
      `vectors/aws/sign/suite/`, which gitleaks leaves out with every
      vector, and `vectors/aws/README.md` says so.
- [x] **aws presigns.** (agent: `lunarlight-extractor`, M) Query-string
      signing with an expiry, held by AWS's published presign cases.
- [x] **redact's patterns mean one thing everywhere.** (agent:
      `lunarlight-extractor`, M) Rust refuses exactly the syntax the pure PHP
      and TS refuse (the list in `packages/ts/redact/README.md`), with vectors.
- [x] **locale refuses text that is not UTF-8.** (agent:
      `lunarlight-extractor`, S) In every language and on every path, with a
      kind of its own and vectors.
- [x] **`Languages::shortened` in Rust.** (agent: `lunarlight-extractor`, S)
      lunarlight-locale gains the public function, with vectors, and PHP and
      TS hand it off.
- [ ] **A contract for messageformat's functions.** (agent:
      `lunarlight-bindings`, M) The owner chose (2026-12-13): functions
      are a map from name to function, and the host lists their names.
      A function resolves a value: its value, its options, its text or
      the error that stops it, its direction where it knows one, whether
      it selects, and the errors it recovers from; it answers with a
      bare string for a text that does not select. A selector is asked
      `select(value, keys)` and answers the keys it matches, best first,
      and those it finds bad, so it matches by its own rule and raises
      `bad_variant_key`. A function fails by one of five kinds:
      `bad_operand`, `bad_option`, `bad_selector`, `bad_variant_key`,
      `unsupported_operation`; `text_error` and the reader's kinds go. An
      operand is the value and options alone, and an option's value is a
      resolved value as an operand is, not only text. Every binding
      follows: the crate's trait, the bridge's two questions (`format`,
      `select`, both under `MOST_CALLS`), TS, and the PHP extension's
      `FunctionError` and `MessageFunction`, with the vectors' runners,
      the README's `:test:` functions as selection, and new cases.
- [ ] **A future is polled once in one place.** (agent:
      `lunarlight-extractor`, S) `bindings/bridge` polls a future once with
      a waker of its own in `webhook.rs` (`at_once`) and in
      `task/suspended.rs`, beside `port::poll_once`, which it may name.
- [x] **The last quotes and decoders written apart.** (agent:
      `lunarlight-bindings`, S) PHP problem's `Unexplained.php` quotes by
      `json_encode` and writes `explains nothing:` where Rust's
      `index/refused.rs` writes `{code:?} explains nothing;`; TS gateway's
      `address.ts:18` and the Debug-style strings of `discord.ts` and
      `slack.ts` quote by `JSON.stringify` where PHP's use `debugQuoted`.
      Each takes `bytes`' `debugQuoted`, with a test of its whole message.
      And the test helpers `packages/ts/redact/test/rust/inputs.ts:281` and
      `packages/ts/tools/engines.ts:139` decode without `ignoreBOM`, which
      can hide a byte order mark a twin drops: they read through `lossy`,
      and the ESLint rule that keeps `TextDecoder` in `bytes` reaches the
      tests and tools too.
- [ ] **Digests leave WebCrypto where `bytes` has them.** (agent:
      `lunarlight-bindings`, S) TS webhook's SHA-256 in `signature.ts` is
      `bytes`' SHA-256; activitypub's `Digest` keeps WebCrypto, which it
      needs for SHA-512. PHP's signing in one package retires with the PHP
      packages (P4.0).
