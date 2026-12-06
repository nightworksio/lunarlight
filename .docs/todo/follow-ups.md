# Lunarlight — TODO, Q11: decided follow-ups (agent: per item)

Part of [TODO.md](../../TODO.md), where the open phases are. Q0 to Q10 are
in [quality.md](quality.md).

- [ ] **Egress shares its own checks.** (agent: `lunarlight-extractor`, S) The
      "held to addresses, the host looks names up itself" refusal in
      `lunarlight-egress-fetch` `limits.rs` and `lunarlight-egress-spin`
      `asked.rs` moves into `lunarlight-egress`; `hosts.rs` and `origins.rs`
      read an allow-list entry one way; an origin is written to text in one
      place (it is written in `redirect.rs`, `destination.rs` and
      `origins.rs`); the duration-to-host-unit conversion of fetch and spin is shared.
- [ ] **Readers share their error shape.** (agent: `lunarlight-extractor`, M)
      `json`, `markdown` and `xml` word `Exceeded { Bytes, Depth }` alike and
      repeat the `Kind` paragraph and the `kind()`/`at()`/`Debug` pattern: one
      shape in `lunarlight-lines`, done with Q2.1.
- [ ] **Test helpers live in testkit.** (agent: `lunarlight-extractor`, S) The
      test-only `sendable` helper (doctor `check.rs`, `report.rs`; http
      `port/tests.rs`; clock `timer.rs`; store `kv/tests.rs`, `sql/tests.rs`;
      pace `testing.rs`) and pace's `all` join move to testkit. The withholder's
      5,271 answer lines are written once by the TS `expect.ts` and read by
      both the PHP and TS tests.
- [ ] **The TS hand-off and the token check are shared.** (agent:
      `lunarlight-bindings`, S) The `useWasm`, matching and error-translation
      code of the redact, webhook and statement packages moves into
      `packages/ts/handoff` (fixing Q7.2's race and silent refusal on the way);
      the token-character check of cassette `read.rs` and http `field.rs`
      lives in http.
- [ ] **`pace` owns retrying.** (agent: `lunarlight-extractor`, S)
      `lunarlight-problem`'s retry policy goes; `problem` keeps the wording of
      a failure that survived its retries and takes the counts it states as
      plain numbers (problem is L1 and cannot depend on pace). "Times" means
      one thing everywhere.
- [ ] **Rust's answer wins where the wasm path and pure TS differ.** (agent:
      `lunarlight-bindings`, M) A report's rule order, an object reached
      twice, `toJSON` under a key, the kind `known`, `longestLine` in whole
      bytes, and token years outside ±9999 each get a vector; pure TS and PHP
      change to Rust's answer, and Rust changes first only where it is plainly
      wrong.
- [ ] **cassette writes through `lunarlight-json`.** (agent:
      `lunarlight-extractor`, M) json gets an option to quote strings plainly,
      as serde_json writes them; cassette moves onto it with format v1
      unchanged byte for byte.
- [ ] **Measure `wasm-opt -Oz`.** (agent: `lunarlight-bindings`, S) On the
      redact, webhook and statement builds; binaryen joins the build and CI
      only if the saving matters, and the budgets follow.
- [ ] **`Clashing` names four places.** (agent: `lunarlight-extractor`, S) Its
      message and `problem`'s to-do list three ways a secret is given; with
      `EnvSecrets::holding` there are four.

- [ ] **One reader of `Authorization`, case-insensitive.** (agent:
      `lunarlight-webhook`, M) Webhook rows with a `Bearer` or `Basic`
      prefix, `openid`'s bearer token and the ID-token check each read the
      header their own way. One reader of `Authorization` credentials goes
      into `lunarlight-http` beside the challenge parser, the scheme word is
      matched without regard to case (RFC 9110), and the webhook vectors gain
      cases written `bearer` and `BASIC`, in every language.

- [ ] **Guard markdown-rs's crash.** (agent: `lunarlight-extractor`, M) First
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
- [ ] **One crypto stack.** (agent: `lunarlight-extractor`, M) `webhook`
      reads and checks its keys through `lunarlight-crypto` (JWK and RSA in
      `openid.rs`, Ed25519 and HMAC in `check.rs`, `key_bytes` in
      `delivery.rs`). A pure-Rust RustCrypto adapter of the crypto ports
      builds for every wasm target, and `cargo deny` passes with no
      duplicate left unexplained: the right end state for `ring`'s
      getrandom and windows-sys duplicates is decided by the work itself,
      and the owner is asked only if it changes public API. Ed25519 is
      checked strictly (small-order keys and non-canonical points refused)
      in every language, with vectors for the edges.
- [ ] **crypto gains its vectors, its twins and two readers.** (agent:
      `lunarlight-bindings` for the twins, `lunarlight-extractor` for Rust, M)
      `vectors/crypto/` holds key round trips, signing and verifying, and the
      sealed form; PHP (sodium, openssl) and TS (Web Crypto) read keys and
      seal and open the same way, handing off to Rust where it loads. Rust
      gains SEC1 `EC PRIVATE KEY` PEM and ECDSA signatures converted between
      DER and fixed length.
- [ ] **The ID-token check takes every algorithm crypto names.** (agent:
      `lunarlight-webhook`, M) RS256/384/512, PS256/384/512, ES256/384 and
      EdDSA, and `at_hash`/`c_hash` checked where a token carries them, with
      vectors in every language and a fuzz target `webhook_id_token`.
- [ ] **webhook takes the time through the Clock port.** (agent:
      `lunarlight-webhook`, M) Every check that takes `now: Timestamp` takes
      `&impl Clock`, as `openid::Rules::check` does; the twins and the wasm
      glue follow, and the crate doc says who reads the clock.
- [ ] **More shared helpers.** (agent: `lunarlight-extractor`, S) One lenient
      RFC 2822 date reader in http for `http::date` and `feed`; one URL helper
      in http for joining against a base and stripping credentials (egress
      `destination.rs`, feed `link.rs`), with `secret`'s string forms on top;
      one percent-encoder (aws `canonical.rs`, cassette `leak.rs`, markdown
      `chat/escape.rs`); one glob matcher for webhook's claim patterns and the
      others; the `[REDACTED]` marker pinned by `vectors/secret/`; the
      xorshift `Draw`, the poll-once `ready` and the hex helpers of the tests
      in testkit.
- [ ] **Credential words may name a secret.** (agent: `lunarlight-architect`,
      S) The arch rule on credential words in names lets a field or variant
      carry one when its type is `Secret` or `SecretText`, or when it holds no
      data; a plain string is still refused.
- [ ] **aws runs the whole published suite.** (agent: `lunarlight-extractor`,
      S) A `.gitleaks.toml` allowlist for `vectors/aws/sign/suite/` alone, with
      its reason, and the two session-token cases join the vectors.
- [ ] **aws presigns.** (agent: `lunarlight-extractor`, M) Query-string
      signing with an expiry, held by AWS's published presign cases.
- [ ] **redact's patterns mean one thing everywhere.** (agent:
      `lunarlight-extractor`, M) Rust refuses exactly the syntax the pure PHP
      and TS refuse (the list in `packages/ts/redact/README.md`), with vectors.
- [ ] **locale refuses text that is not UTF-8.** (agent:
      `lunarlight-extractor`, S) In every language and on every path, with a
      kind of its own and vectors.
- [ ] **`Languages::shortened` in Rust.** (agent: `lunarlight-extractor`, S)
      lunarlight-locale gains the public function, with vectors, and PHP and
      TS hand it off.
- [ ] **A contract for messageformat's functions.** (agent:
      `lunarlight-bindings`, M) **(owner)** The PHP extension's callback shape
      (null, an error name, or `{value, options, text | text_error, chooses,
      direction, errors}`) is not taken as it is: a cleaner contract is
      proposed to the owner, and every binding follows the one chosen.
- [ ] **Twins for json's canonical form, structured fields and
      signatures.** (agent: `lunarlight-bindings`, L) PHP and TS read and
      write them as Rust does, held by the same vectors, handing off to Rust
      where it loads; after crypto's twins.
