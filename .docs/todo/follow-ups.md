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
- [x] **Readers share their error shape.** (agent: `lunarlight-extractor`, M)
      `Refusal` in `lunarlight-lines` is the kind, the byte and the line, and
      `Reason` what a kind says of itself: `crawl`, `feed`, `hls`, `json`,
      `jsonld`, `xml` and `yaml` name it their `Error` (`Stop` in `jsonld`),
      and `markdown`'s holds one beside the parser's rule. In TypeScript it
      is `bytes`' `RefusedOnLine`. The errors of `csv` and `ical` stay their
      own, as they may name no line and say the limit that was passed, and
      `twice.txt` says why those of `config` and `toml` do.
- [x] **Test helpers live in testkit.** (agent: `lunarlight-extractor`, S)
      `sendable`, `conformance::together`, which joins futures, and `a_turn`,
      which gives the others a turn, are testkit's, and the crates' tests
      call them; `port`, which testkit is built on, keeps a `sendable` of
      its own. The withholder's answers are the vectors of
      `vectors/secret/withheld/`, which every language reads.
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
- [x] **cassette writes through `lunarlight-json`.** (agent:
      `lunarlight-extractor`, M) `write.rs` builds the file as json's `New`,
      whose strings are quoted as `JSON.stringify` and serde_json quote
      them. Format v1 is held byte for byte by `vectors/cassette/files/`,
      `escaped-text` with every kind of escape among them.
- [x] **Measure `wasm-opt -Oz`.** (agent: `lunarlight-bindings`, S) On the
      redact, webhook and statement builds. Measured: `-Oz` makes a module
      smaller raw and larger gzipped, so the build runs binaryen 134's
      `-O1` with the passes that fold and drop, and the budgets are
      measured with it.
- [x] **`Clashing` names four places.** (agent: `lunarlight-extractor`, S) Its
      message and `problem`'s to-do list three ways a secret is given; with
      `EnvSecrets::holding` there are four.

- [x] **One reader of `Authorization`, case-insensitive.** (agent:
      `lunarlight-webhook`, M) Webhook rows with a `Bearer` or `Basic`
      scheme (`vendors.rs`) and `openid`'s bearer token are read through
      `lunarlight-http`'s `Authorization`, which matches the scheme word
      without regard to case (RFC 9110). The vectors hold `BASIC` for
      `pipedrive`, and `bearer` for `matrix_appservice`, Pub/Sub and the Bot
      Framework, in every language.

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
- [x] **The ID-token check takes every algorithm crypto names.** (agent:
      `lunarlight-webhook`, M) `openid::ALGORITHMS` holds RS256/384/512,
      PS256/384/512, ES256/384 and EdDSA, and `at_hash`/`c_hash` are checked
      where a token carries them, with vectors in every language and a fuzz
      target `webhook_id_token`. The vectors refuse `none`, HS256 with the
      public key or a shared key of the set, and a key of another algorithm.
- [x] **webhook takes the time through the Clock port.** (agent:
      `lunarlight-webhook`, M) Every check (`verify`, `verify_sent`,
      `openid::verify`, `openid::Rules::check` and `screen`) takes
      `&impl Clock`, and each language's package takes a clock of its own.
      The crate doc says when it is read.
- [x] **More shared helpers.** (agent: `lunarlight-extractor`, S) `http`'s
      `mail_date` is the one lenient RFC 2822 date reader, of `http_date` and
      `feed`; egress `destination.rs` and feed `link.rs` join a URL by
      `lunarlight-url`'s `Url::join`; a credential is stripped from text by
      `secret::withheld`; `vectors/secret/redaction/` pins the `[REDACTED]`
      marker. The tests draw from testkit's `Seeded`, poll once by its
      `answered` and `poll_once`, and read and write hex by its `unhex` and
      `hex`.
- [x] **Credential words may name a secret.** (agent: `lunarlight-architect`,
      S) The arch rule on credential words in names lets a field or variant
      carry one when its type is `Secret` or `SecretText`, or when it holds no
      data; a plain string is still refused.
- [x] **aws runs the whole published suite.** (agent: `lunarlight-extractor`,
      S) All 38 cases are in `vectors/aws/sign/suite/` and
      `vectors/aws/presign/suite/`, the two that sign a session token,
      `get-vanilla-with-session-token` and `post-sts-header-before`, among
      them. gitleaks leaves them out with every vector, as
      `vectors/aws/README.md` says, and the runner counts them.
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
- [x] **Twins for json's canonical form, structured fields and
      signatures.** (agent: `lunarlight-bindings`, L) Structured fields
      have their twins, held by the same vectors. The canonical form and
      signatures are Rust's, as SPEC l1 says, and a twin hands them to
      Rust through the extension or the wasm build.

- [x] **egress `Origins` are held to `HostName`.** (agent:
      `lunarlight-extractor`, S) `origins.rs` reads an origin's host as a
      URL parser does, so it takes Unicode, `_` and empty labels where
      `hosts.rs` refuses them. Its names are held to `http`'s `HostName`
      as the hosts list's are, so the two read an entry one way.
- [x] **egress `NotAHost` carries the host name's fault.** (agent:
      `lunarlight-extractor`, S) Where a list entry is refused as a name,
      `NotAHost` carries the `HostNameError`'s kind and byte, so a caller
      can say which character of which entry is wrong.
- [x] **Strict address entries in egress lists.** (agent:
      `lunarlight-extractor`, S) An address on a list is written as an
      address is, dotted decimal or bracketed IPv6. The spellings a URL
      parser also reads as one (`127.1`, `0x7f000001`, fullwidth digits)
      are refused in a list, as a name a URL parser alone takes is. In the
      tree, with IPv6 text as RFC 4291 writes it, bracketed or not.
- [x] **`FakeFiles` in testkit.** (agent: `lunarlight-extractor`, S) An
      in-memory `Files` that keeps `files`' promises, so a caller tests
      what it writes without a disk.
- [x] **`http` sends `HEAD` and resolves references.** (agent:
      `lunarlight-extractor`, M) `Method::Head`, whose answer has no body;
      `resolve`, RFC 3986 §5.2, goes from `hls` into `http`, for every
      crate that resolves an address against another. Then `oci` asks
      whether a blob exists, mounts a blob from another repository, and
      keeps a token until shortly before its `expires_in`, read through
      `Clock`, asking again only after that or on a 401. In the tree.
- [x] **oauth: a vendors module.** (agent: `lunarlight-extractor`, S) A
      module beside the engine with Microsoft's and Google's token and
      discovery addresses, so a caller need not copy them; the engine
      itself names none.
- [x] **oauth: PHP and TS twins.** (agent: `lunarlight-bindings`, M) They
      write the same requests and read the same answers, held by
      `vectors/oauth/`.
- [x] **redact: PHP and TS twins of the leak gate.** (agent:
      `lunarlight-bindings`, L) `Gate` with `Checked` and `Leak`,
      `spellings` and `spellings_in_either_case`, `Learned` and `Alike`, in
      both languages, handing off to Rust where it loads, until the 76
      vectors under `vectors/redact/{gate,spelling,learned,alike}/` pass
      in every implementation. With it, the PHP `Refused` of `problem`
      gains `reason()`. In the tree.
- [x] **PHP edge cases become vectors.** (agent: `lunarlight-bindings`,
      M) What the PHP `messageformat` and `statement` packages test on
      their own, where PHP and Rust already agree, moves into
      `vectors/messageformat/` and `vectors/statement/`, so every twin is
      held to it: `{$n :number}` of `-0.0`; the check verdicts `unchecked`
      for currencies and for an amount out of range; XML character
      references of every width, line ends in attributes, text and CDATA,
      and each malformed form (bad references, `]]>`, tags, attributes,
      text before the root, a second root) and a document of no format;
      MT940 `:61:` lines short of a part, past 34 characters or with a bad
      date, bad opening balances, `?2` subfields and a purpose of keywords
      alone; CODA blank lines, an empty file, structure `2`, repeated
      headers and balances, articles 24, 32, 33 and 34, a trailer count
      with letters, a balance with no account, a non-ASCII amount and a
      total of the wrong kind; CSV bad amounts and dates, rounding past
      the largest amount, 17 digits, three- and four-decimal currencies,
      too many lines and a field too long; PayPal blank events, ISO and
      short dates, net minus gross past the largest amount, and a wallet
      currency only another payment shows.
- [x] **The PHP binding keeps a model's order and Rust's quoting.**
      (agent: `lunarlight-bindings`, S) `json::php` keeps keys in the order
      they were inserted (serde_json's `preserve_order`), so a native
      `toArray` is in model order and a `"0"` key can be read; Rust's
      `{:?}` quoting is one helper in `lunarlight-bytes`, which
      messageformat's refused count uses, with a vector of a control
      character in it. In the tree.
- [x] **`Shown` is a crate of its own.** (agent: `lunarlight-extractor`,
      S) `Shown` and `ShownLines` move from `ci` into an L0 crate, which
      `ci` and `doctor` use; and doctor's GitHub annotations drop control
      characters as `ci`'s `Annotation` does, in a commit of its own,
      because it changes doctor's output. In the tree, with one list of the
      characters that show as nothing, and PHP and TS packages.
- [x] **Five behaviours the owner changed.** (agent:
      `lunarlight-extractor`, S) Each with its vectors, in the tree:
      - `oauth`: plain `http` to a host that is not this machine only by
        an opt-in, such as `allowing_http`, for discovery metadata and
        for the endpoints a caller names alike;
      - `pace`: an answer whose body says it refused for the rate limit,
        such as GitHub's GraphQL answer of 200 with errors, is read as one
        through a `Hint::rate_limited` the caller names;
      - `files-std`: a file with more than one name is refused by
        default;
      - `codeowners`: a `problem` feature, off by default;
      - `webhook`: a stamped scheme's label (`v1=`) is a parameter of the
        scheme, so a sender that names its signatures by their hash
        (`sha256=`) is signed and verified too.
- [x] **What fuzzing found, as the owner decided.** (agent:
      `lunarlight-extractor`, M) The nightly fuzz run's first findings:
      - `redact`: a private key whose body is found only on a later
        reading, as after a known value glued to it is taken out, is
        redacted on into the lines after it, by the stream as by the
        one-shot redactor. The stream holds back what may still be such
        a body until it knows, within its limits, so the two agree by
        both redacting more, wherever the input is cut. In Rust, PHP and
        TS, with vectors.
      - `markdown`: preformatted HTML whose fenced block would not read
        back is written as a code span per line, ended by hard breaks;
        the loose-underline guard stays as it is.
- [x] **`redact` reads a PEM key's headers.** (agent:
      `lunarlight-extractor`, S) The private-key pattern's branch for
      `Proc-Type`, `DEK-Info`, `Version` and `Comment` came after the
      body's, which took the header's name first, so an encrypted key
      written on one line was redacted only up to `Proc`. The header
      branch comes first and a key stops before the next key's dashes, in
      Rust, PHP and TS, with vectors; taken as the owner chose for the
      stream, to redact more and never less, and put to the owner.
- [x] **Random bytes and a withheld key are written once in PHP and TS.**
      (agent: `lunarlight-bindings`, S) The TS callback that draws random
      bytes is written in `gateway`, `oauth` and `crypto-rustcrypto`, and
      PHP has no source of them to share: a `rand` twin, or a type in
      `-bytes`, holds it. The redaction of a key that holds a secret
      (`__debugInfo`, the refusals to serialise, the TS inspector hook)
      is repeated on `SharedKey`, `PrivateKey`, `AgreementPrivateKey` and
      `AuthSecret` in both languages, and is written once beside `Secret`.
- [x] **The json twins keep what they read behind methods.** (agent:
      `lunarlight-bindings`, M) PHP json's public readonly properties
      (`Node::$said`, `Key::$name`, `JsonNumber::$written`,
      `Document::$values`) show values to `var_export`, `(array)` and
      `json_encode`, and TS `inspect` with `customInspect: false` shows the
      fields. The owner's choice: as yaml's twins do, values in private
      fields behind methods, and activitypub, forge, gateway and oauth
      follow. PHP mail's `Message` and `Written` are held the same way:
      `var_export` and `(array)` show the private subject and body, and
      `json_encode` writes `Written::$text` whole, where TS writes
      `{bytes, envelope}`. The inspector hook that shows a value as its `toJSON`
      (cassette's `inspectedAs`, oauth's `shownAsJson`, json's `shown.ts`,
      and copies in forge, mail and gateway) is written once, beside
      `Secret`. Published content (forge's bodies, ActivityPub objects,
      markdown documents) prints, and what routinely carries a credential
      does not, as the owner chose.
- [x] **A future is polled once in one place.** (agent:
      `lunarlight-extractor`, S) `port::poll_once` is that place, and
      `bindings/bridge` polls by it in `failure.rs` and in
      `task/suspended.rs`, with no waker of its own.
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
      `lunarlight-bindings`, S) TS webhook's SHA-256 in `signature.ts` and
      the key identifier of crypto's `SelfSigned` are `bytes`' SHA-256.
      `digestBy`, which takes the hash by its name, keeps WebCrypto for
      SHA-384 and SHA-512, and activitypub's `Digest` and the hashes of an
      ID token go through it. In the tree.
