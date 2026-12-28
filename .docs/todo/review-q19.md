# Lunarlight — TODO, Q19 and after: the reviews from 2026-12-13 (agent: per item)

Part of [TODO.md](../../TODO.md), where the open phases are. Q0 to Q14
are in [quality.md](quality.md), Q11 in [follow-ups.md](follow-ups.md),
Q15 to Q18 in [review.md](review.md).
Each item gives where (`path:line`), what is wrong and why it matters, the
change, the agent that owns it and a size (S, M or L).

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
- [x] **Q21.6 The mail vendors' fuzz target builds.** (S)
      `fuzz/fuzz_targets/mail_vendors.rs` calls `Api::postmark` as if it
      could not fail and `Api::mailgun` without its secret, so it does not
      compile, and nothing in a push's checks builds it. Change:
      it calls them as they are, and a push builds every fuzz target.

## Q22 The review of 2026-12-13, of `81d4e10a..ea46a80e`

- [x] **Q22.1 An upload's location may carry a login.** (S) `oci`'s
      `put_to` checks the origin of the `Location` an upload answers
      with, and the origin leaves a login out, so
      `https://u:p@registry.example/v2/a/blobs/uploads/x` is followed and
      the PUT carries the session's credential beside the login the
      server wrote. A redirect, a realm and `next_page` each refuse a
      login. Change: one public check in `http` for a URL that carries a
      login, which `read.rs`, `session.rs` and `push.rs` call, and a
      `Location` with a login is refused as `Elsewhere`, with a vector.
- [x] **Q22.2 Belgium takes a check of 00.** (S) `ident`'s `belgium`
      tests `mod 97 of the first eight + check ≡ 0`, so where the first
      eight are a multiple of 97 the check `00` passes, and
      `BE0000009700` is taken; the check is 97 there. Change: the check
      is `97 − (first eight mod 97)`, in Rust and TS, with a vector.
- [x] **Q22.3 A Czech birth number's remainder of 10 after 1985.** (S)
      `birth_number` takes a whole that leaves 10 with a last digit of 0
      in every year, and only numbers given out before 1985 may.
      `CZ8501011300` is taken. Change: the exception holds where the
      birth date is before 1985, in Rust and TS, with a vector.
- [x] **Q22.4 A country's letters fold as Unicode in TS.** (S) TS
      `countryOfPrefix` and `countryOfIso` fold with `toUpperCase`, so
      `ıt` is `IT` and `ſe` is `SE`, where Rust's `eq_ignore_ascii_case`
      refuses both. Change: `bytes`' `upper`, and a vector with a
      non-ASCII country.
- [x] **Q22.5 A lenient index passes over an entry whose digest is
      nonsense.** (S) `Descriptor::entry` refuses a missing media type
      or size before it reads the digest, so `Lenient` passes over
      `{"digest":"nonsense"}`, where its doc says a digest that is not
      one is refused all the same. Change: the digest is read first,
      with a vector.
- [x] **Q22.6 A French number whose key is `FR`.** (S) `ident`'s
      `read_in` strips the prefix before it checks, so a number written
      without one whose old key is the letters `FR` loses its key and is
      refused for its length. Change: where the stripped reading fails,
      the whole is read, with a vector.
- [x] **Q22.7 `Polled::items` says what `Every` does not.** (S) Its doc
      says the items are those the poll before had not read, each once;
      forge's `Every` hands back known items and keeps repeats. Change:
      the doc defers to the flow that made it.
- [x] **Q22.8 `every()` in TS shares the poll it came from.** (S) Rust's
      `every(self)` takes the poll over and `step` is private; TS wraps
      the same `Poll`, and `step` is public, marked `@internal`, so a
      caller using both reads a mix of each other's items. Change: the
      TS poll is taken over, and `step` is private to the module.
- [x] **Q22.9 Copies of this batch.** (S each) Gregorian days in a month
      in `redact`'s `alike.rs` and `ident`'s `text.rs` (redact depends on
      ident: one public check there); oci's `named` folds over `led()`'s
      answer only to rename its secret (`led` takes a name).
- [x] **Q22.10 Small things.** (S) TS redact's `elevenTest` decodes the
      whole match before its length check (1 MB to answer no); ident's TS
      runner takes `country`, `plan` and `from` on every kind and its
      `kinded(…, () => 1)` is the default; doc lines left unwrapped in
      `feed/src/lib.rs`, `oci/src/lib.rs`, TS forge's README and
      `index.ts`, with "asked as ever" and "as it was" said as what is;
      `kvk.rs` says what the Chamber's numbers are, in the present.
- [x] **Q22.11 An IPv4-compatible address is refused.** (S) `ip`'s
      `public` judges an address in `::/96` by the IPv4 address it
      carries, so `::8.8.8.8` is public. RFC 4291 deprecates the form and
      no stack routes it. Change (the owner, 2026-12-13): every address
      in `::/96` is refused, in `ip` and `egress`, in every language,
      with vectors.

- [x] **Q22.12 A mutant marked as one no test can kill.** (S) TS
      redact's `bsn` checks a run's length before `lossy` decodes it,
      which changes no answer, so the check carries a `Stryker disable`
      line, as `crypto`'s `mldsa.ts` does; the rule allows no skip.
      Change: the 11-test reads the run's bytes as they are, so no
      decoding comes before the length, and both lines go.
- [x] **Q22.13 ident's Rust runner takes stray fields.** (S) It answers
      a vector with a `country`, `plan` or `from` its kind does not read,
      where the TS runner refuses one. Change: each kind takes its own.
- [x] **Q22.14 The Gregorian calendar in TS, five times.** (S) The
      leap-year rule is written in `crypto/src/x509/fields.ts`,
      `http/src/date.ts`, `schedule/src/calendar.ts` and
      `statement/src/own/date.ts` beside `ident`'s `realDate`. Change: one
      check, in `calendar`, the package below them all, which the
      `lunarlight-calendar` crate mirrors, that each calls, and the same in
      Rust where a crate copies it.

## Q23 What the re-plan of 2026-12-13 found

- [x] **Q23.1 A secret in a URL's path.** (S) `redact` and `cassette`
      hide a secret in a URL's query and headers, and not one carried in
      its path, as Slack's and Discord's webhook URLs carry theirs.
      Change: both hide a path's secret segments, with vectors in every
      language.
- [x] **Q23.2 A test's stray request is refused.** (S) testkit's HTTP
      fake answers a request no expectation names. Change: by default it
      refuses one, and a test that wants otherwise says so.
      Decided (the owner, 2026-12-13): an arch rule holds every test
      that makes a `ScriptedHttp` or a `Replay` to end it with
      `finish()`, unless it is built with `.strays_answered()`, which
      says so; testkit's `src` keeps its no-panic rule.
- [x] **Q23.3 No mutant is skipped.** (M) The TS packages hold 69
      `Stryker disable` lines, each calling a mutant one no test can
      kill, and `mutants.test.ts` checks each has a reason. Rust skips
      none. Change (the owner, 2026-12-13): every one goes, each mutant
      killed by a test or the code rewritten so it cannot arise, package
      by package, and `mutants.test.ts` fails on any disable.
- [x] **Q23.4 The rest of what testkit should hold.** (S each) Q13.9's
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
- [x] **Q23.5 Every crate asks `http` whether a URL carries a login.**
      (S) `http`'s `has_login` reads a login as both RFC 3986 and the
      WHATWG reading do, and oci, egress and feed ask it; `activitypub`'s
      `id.rs` and `webfinger.rs`, `gateway`'s `address.rs` and
      `cassette`'s `address` and `is_address` still ask the `url` crate.
      Change: each asks `http`, with vectors; cassette's recorded bytes
      unchanged, its format being frozen.
- [x] **Q23.6 One refusal on a line in TS.** (S) The crates share
      `lines`' `Refusal`; TS's `JsonError` and `YamlError` repeat its
      shape, and `lineOf` is listed twice in
      `packages/ts/tools/twice.txt`. Change: one class in TS `bytes`,
      beside `RefusedAt`, that xml, hls, feed, json and yaml's twins use.
- [x] **Q23.7 TS webhook's README says WebCrypto checks Ed25519.** (S)
      Its line 164 says so; the code checks it with `crypto-rustcrypto`.
      Change: the README says what the code does.
- [x] **Q23.8 PHP's ID-token check takes a clock.** (S) Rust and TS
      webhook take the time through the Clock port; the extension's check
      takes `?DateTimeInterface $now`. Change (the owner, 2026-12-13): it
      takes a PSR-20 `ClockInterface`, as the Composer package requires
      `psr/clock`, with the stubs and tests following.
- [x] **Q23.9 An ID token held to its hashes.** (S) A token without
      `at_hash` or `c_hash` passes where the rules name an access token or
      a code, as OIDC Core allows. Change (the owner, 2026-12-13): a rule,
      `require_hashes`, refuses one that lacks the hash of what the rules
      name, in Rust, the bridge, TS and PHP, with vectors.
- [x] **Q23.10 Every PHP check that reads the time takes a clock.** (S)
      `IdTokenRules` takes an optional PSR-20 `ClockInterface`;
      `Verifier::verify` and `OpenId::verify` take `?DateTimeInterface
      $now` where their Rust twins take a `Clock`. Change: both take
      `?ClockInterface $clock` the same way. `Signer::sign`'s instant and
      `Verified::once`'s and `Seen::insert`'s deadlines stay values, as
      in Rust.
- [x] **Q23.11 A calendar of its own.** (M) The one leap-year rule sits
      in `lunarlight-bytes`' `calendar` and TS bytes' `calendar.ts`, so a
      binary-structure reader holds a calendar too. Change (the owner,
      2026-12-13): a new L0 component, `lunarlight-calendar`, and its twin
      `@nightworksio/lunarlight-calendar`, hold the proleptic Gregorian
      calendar (a date as days from 1970 and back, the days of a month),
      with vectors in `vectors/calendar/`, its layer row, README, size
      budget and SPEC section; ident, ical and the TS packages that ask
      bytes for a date take it from there, and bytes keeps none of it.
- [x] **Q23.12 A refusal on a line is counted alike.** (S) Rust's `lines`
      counts a refusal's line only in the start of the bytes that is text;
      TS's `RefusedOnLine` counts over all the bytes. Change: one way, held
      by a vector each reader's twins run.
- [x] **Q23.13 The rest of TS's case folding.** (S) A protocol's ASCII
      text is folded with bytes' `lower` and `upper`, as Rust folds it,
      and a fold of a language's text says why it is Unicode's. An
      expression with `/iu` names no `s` and no `k`, as it takes `ſ` for
      the one and the Kelvin sign for the other. In the tree.
- [x] **Q23.14 A secret found in a URL is known for the recording.** (M)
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
- [x] **Q23.15 A statement's count has one home.** (S) "A statement's
      count is its own only where `total_changes()` moved" is written in
      store-d1's batch, store-durable-object's transaction and
      store-spin's SQL. Change (the owner, 2026-12-14):
      `lunarlight_store::sqlite::changed`, and every caller takes it.
- [x] **Q23.16 A fraction is refused in one place.** (S) The refusal of
      a fraction where an integer was asked (its words, `Column` and
      `Said`) is written in store-sqlite, store-js's `integer()` and
      store-spin's `rows()`. Change (the owner, 2026-12-14): one
      constructor in `lunarlight_store::sqlite`, and every caller takes it.
- [x] **Q23.17 TS http tells a path segment's value.** (S) TS mail's
      Graph and Gmail check a user's path segment against `''`, `'.'`
      and `'..'` by hand; Rust takes http's `is_segment_value`. Change
      (the owner, 2026-12-14): `isSegmentValue` in TS http, held to
      Rust's by a vector, and both callers take it.
- [x] **Q23.18 ci reads a remote by gitconfig.** (S) `gitconfig`'s
      `Remote::read` and ci each read where a remote's URL points: ci
      reads Jenkins' `GIT_URL` into the job's repository. forge reads
      no remote, so the box is ci's. Change (the owner, 2026-12-14): ci
      takes gitconfig's and keeps none of its own; a GitLab project in a
      subgroup is its whole path, and a URL that names no repository on
      a forge gives none, so a token in it never reaches the job.
- [x] **Q23.19 An error and its line, in testkit.** (S) The vector
      runners of line readers (ical, gitconfig, csv and others) each
      write "an error's kind, and its line where it has one". Change (the
      owner, 2026-12-14): one helper in testkit, every runner takes it.
- [x] **Q23.20 ical takes its weekday from calendar.** (S) ical's
      `days.rs` counts weekdays with its own Monday-based arithmetic;
      schedule takes them from jiff in Rust and from calendar in TS.
      Change (the owner, 2026-12-14): one weekday rule in `calendar`,
      held by its vectors, and ical takes it in Rust and TS.
- [x] **Q23.21 Suites run together, in testkit.** (S) The Deno KV, D1
      and Durable Objects examples each run several conformance suites
      and answer "it conforms" or the failures, written three times.
      Change (the owner, 2026-12-14): one helper in testkit, and every
      example and host test takes it.
- [x] **Q23.22 One home for the byte codecs.** (M) `lunarlight-encoding`,
      in the base layer, holds each spelling of base64, hexadecimal and
      percent-encoding as a function of its own name; `crypto` and `http`
      export from it, and every other caller takes it, bcrypt's own
      alphabet and the tests' base64 among it. In the tree.
- [x] **Q23.23 What a header and a path still show, or hide.** (M) What
      the last review of `secret::withheld` and `http::withheld` left, in
      this order, each with a vector and in every language:
  - [x] Header names whose credential is shown: `X-OTPCode` and
        `X-JWTAssertion`, since a name is not cut between a run of capitals
        and a word; `X-Session1`; `X-PHPSESSID`, `X-Sid`, `X-MFA`, `X-TOTP`
        and `Cookie2`; `X-Token-Reset-Code` and `X-RateLimit-Access-Tokens`;
        and `X-Republic-Key`, since `OPEN_KEYS` is taken out of a name by its
        letters and not by its words.
  - [x] A credential in front of a name in a sub-protocol is shown:
        `hunter2-token`, `given:token`.
  - [x] Names a log is read for are withheld: `X-Input-Tokens`,
        `X-Max-Tokens`, `X-Key-Id`, `X-Token-Type`, `X-Sort-Key`,
        `X-Auth-Status`. A session's id stays withheld.
  - [x] A login or a query is shown in a value that is not a URL whole:
        `Forwarded`, `Report-To` and `Content-Security-Policy`.
  - [x] `X-CSRF` and `X-Signature` are shown.
  - [x] A commit's hash is withheld after `/check-runs/`, and after an `@`
        as in `/actions/checkout@<hash>`.
