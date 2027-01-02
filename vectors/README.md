# Vectors

A vector is one input and the answer every implementation must give for it.
The Rust crate, the bridge and the C ABI over it, the PHP extension, the
Python packages, the Go module, the Swift package, the TypeScript package
and the wasm build each read the same files for the components they carry.

So "the same input gives the same answer in every language" is a test that
runs, not a promise (SPEC 2.1, principle 7;
[ADR-0003](../.docs/adr/0003-one-answer-in-three-languages.md)).

An implementation outside this repository can be held to the same answers:
a project's own code in Rust, PHP, Python, TypeScript or any other language
reads these files and needs no Lunarlight package to do it. This page is the
whole contract for that: the format of a file, what each component's cases
ask, when an answer passes, and [what a runner does](#a-runner) and reports.

- [`schemas/vector.schema.json`](../schemas/vector.schema.json) is the part
  of the format a validator can check.
- `schemas/vectors/<component>.schema.json` adds each component's kinds of
  case to it.
- [`schemas/vector-result.schema.json`](../schemas/vector-result.schema.json)
  is a runner's report.
- [`vector_runner.py`](../.github/scripts/vector_runner.py) is a runner
  written from this page alone, in Python's standard library, for
  `backoff`.

## Where a vector lives

```text
vectors/<component>/<case>.json
```

`<component>` is the crate's name without `lunarlight-`: `redact`, `webhook`,
`statement`. `<case>` may have directories in it, such as
`vectors/webhook/stripe/tolerance-exceeded.json`. A case is named once, by
where it is: its path below the component's directory, with `/` between the
parts and without `.json`.

Every `.json` file below a component's directory is a vector, at any depth,
except one whose name, or the name of a directory it is in, begins with
`.`, which no vector's does. A file directly in `vectors/`, such as this
one, is not. A file below a
component's directory that is not `.json` is one of five things:

- input a vector names by its path, such as a bank's export beside the
  vector that expects its statement;
- the component's `README.md`, which says what its `input` and `expect`
  hold;
- the licence of data taken from elsewhere, such as `LICENSE.txt` beside
  the suite AWS publishes, or the script that wrote a published suite into
  vectors (`messageformat/conformance/convert.py`). A directory with a
  licence of its own is under that licence; every other file here is under
  the repository's own, [MIT](../LICENSE-MIT) or
  [Apache-2.0](../LICENSE-APACHE);
- a `CRATE-ONLY.md`, which says why the vectors below its directory are
  the crate's alone, as `messageformat/placeholder/` is: what no binding or
  twin carries. Every binding and twin passes over them through the reader
  its language's tools share (`lunarlight_testkit::vectors::shared`,
  `Vector::paths`, `vectorsOf`), so none lists them again, and the crate's
  runner answers them with the rest. Only a directory `lunarlight-arch`'s
  table names in its `crate_only` may hold one, so a twin cannot hide the
  vectors it fails;
- a `PASSED-OVER-BY-<carrier>.md`, which says why one carrier carries no
  form of what the vectors below its directory ask, as
  `egress/proxy/PASSED-OVER-BY-BRIDGE.md` does. The carrier is `BRIDGE`
  (its own runner, and the C ABI, Python, Go, Swift, the JVM and WIT over
  it), `PHP` (the extension) or `TS` (the TypeScript packages and the wasm
  module under them). That carrier's reader passes over them, and every
  other one answers them. Only a directory the table names in its
  `passed_over`, beside that carrier, may hold one.

No runner keeps a list of its own of what it passes over, by directory,
by case or by what an input asks: a marker is the one way, so what each
language leaves out is read in `vectors/` and held by the table.
[`vector_lists.py`](../.github/scripts/vector_lists.py) fails on a list
in a runner, and on a language SPEC 2.3 says carries a component with no
runner of its vectors.

## The format

One file holds one case: a JSON object with exactly these four keys, all
required.

```json
{
  "component": "webhook",
  "case": "stripe/tolerance-exceeded",
  "input": { "vendor": "stripe", "headers": [], "body": "", "now": "2026-01-01T00:00:00Z" },
  "expect": { "error": "outside_tolerance" }
}
```

| Key | What it holds |
|-----|---------------|
| `component` | The name of the directory under `vectors/` the file is in. |
| `case` | The file's path below that directory, without `.json`. |
| `input` | What the component is handed. Its shape belongs to the component (see [the components](#the-components)). |
| `expect` | Either `{ "ok": <answer> }` or `{ "error": "<kind>" }`, with the places a refusal names beside its kind, and never both. |

No other key is read, so a key that is misspelled is refused rather than
ignored. A key inside `input` or `ok` that its component's shape leaves
out may be left out, and is then its default; which keys those are is the
component's to say.

### The text of a file

- A vector is UTF-8, with no byte order mark. It is JSON as RFC 8259 reads
  it, and every string in it is Unicode text: no escape writes a lone
  surrogate, so every language's JSON reader takes it.
- A text that may hold a credential's shape has a seam in it, `<>`, where a
  secret scanner would otherwise match it, in the components whose own
  README says so (`redact`, `webhook`, `oauth` and `forge`). An
  implementation removes every `<>` from every string of `input` and
  `expect`, keys included, before it uses them.

### Bytes and text that is not UTF-8

A JSON string holds text. Bytes that are not text, or text in another
encoding, are written in one of these forms, and the component's shape
names which a key takes:

- a file beside the vector, named by its path relative to the vector's own
  directory, which an implementation reads as bytes, line ends, byte order
  mark and encoding included (`statement`'s `file`, `cassette`'s `file`);
- base64 in a string, with padding, under a key that says so, such as
  `webhook`'s `body_base64` or a cassette body's `base64`;
- base64 for every string of a case, where the input is not text as a
  whole: `"base64": true` beside the case's input says that each string
  of the input, and each key of the answer that repeats one, is base64
  (`locale`'s `accept/bytes`);
- hex in a string, in lower case, under a key that says so, such as
  `signature`'s `hex`;
- a list of byte values, from 0 to 255, where an answer holds a few bytes
  among text (`facts`' pieces of a string).

### Numbers, times, places

- An integer in an input is one a double holds exactly, and one in an
  answer is within ±(2⁵³ − 1), so a reader that holds every number as a
  double holds each as it is written. An input holds an integer past
  ±2⁵³, such as 2⁵³ or 2⁶³ themselves, only to ask that a number past what
  a component takes is refused, or, in a vector the crate alone answers,
  where a crate meets the bounds of its own integers, as `calendar`'s
  `days/past-a-double/saturating` does. A number with a fraction or an
  exponent is the double its JSON text reads as, in an answer where a
  component's shape names one (`activitypub`'s `retry_after`, in seconds) or
  where an input's number is handed back as it was given (`redact`'s
  `value` cases). Where an answer holds an integer beyond that bound or a
  float whose text matters, its component writes it as a tagged string, as
  `yaml` writes `{ "$integer": "<decimal>" }` and `{ "$float": "<text>" }`
  (and `calendar` a count past 2⁵³ as the first), and an input that hands
  a component such a number to work with writes it as a string.
- `-0.0` in an input is negative zero, and a reader keeps its sign, as the
  JSON readers of Rust, PHP, JavaScript and Python do. No answer holds
  `-0`: a component whose answer tells it apart from `0` writes it as text,
  as `messageformat` formats it as `"-0"`.
- A number whose spelling matters is a string that keeps it, as `json`
  writes a number as it is written. An amount of money is an integer of
  minor units beside its currency, never a fraction.
- A time is RFC 3339 in UTC with `Z`, with as many digits of a second as it
  has, such as `2026-01-01T00:00:00Z`. `signature`'s cases write a time as
  whole seconds since the Unix epoch, as the headers it reads do.
- An offset or a range is in bytes of UTF-8 from 0, a range as
  `[start, end]`, which holds `start` and not `end`. A line and a column count from 1.
  Where a component counts a column in characters or UTF-16 code units, its
  shape says so.

### What a runtime answers by

A twin answers by the crate's tables wherever a table is cheap: a
character's class, its grapheme clusters and columns, and what `{:?}`
escapes are `crates/lunarlight-unicode/data/`'s, at its one version.
Normalisation, case mapping and the rules of a time zone are the
runtime's own, which tables of their own would make large.

So a runtime whose Unicode is older than that crate's, or whose time zone
database is older than the release the vectors were written from
([`schedule/README.md`](schedule/README.md)), can answer otherwise of what
changed since. `packages/ts/tools/runtime.test.ts` fails on an older
Unicode, and on older time zones where a vector names a zone whose rules
changed since.

### An error

An error is expected by its **kind**: a `snake_case` name, of
lower-case ASCII letters, digits and `_`, that is the same in every
language, such as `wrong_signature` or `unbalanced`. A vector never expects
a message, because the wording of a message is each language's own and may
improve without changing the answer. Each component's README or runner
lists its kinds.

Where every implementation's refusal names what it is about, the vector
expects that too, beside the kind: each place under a `snake_case` key the
component's shape names, as a word or a whole number, never a part of the
input.

A whole number is written without a fraction or an exponent, `3`
and never `3.0`, which PHP and Rust read as a float that is not equal to
`3`; `lunarlight-arch` refuses the second, and the schema, to which the
two are one number, cannot. `schedule` names the field of an expression,
`{ "error": "out_of_bounds", "field": "hour" }`, where its error is about
one, and its README or runner says which kinds are.

## The components

What `input` and `expect.ok` hold is written once per component, in one of
two places, for every implementation that reads them. A case's kind says
what is asked, and the third column tells it in one of four forms:

- **the directories: `a/`, `b/c/` …** — the case's path begins with
  exactly one of them;
- **the key of `input`: `a`, `b` …** — the input is an object that holds
  exactly one of these keys (`redact` names it the key beside `rules`);
- **`input.<key>`: `a`, `b` …** — the input holds `<key>`, as one of these
  texts;
- **one kind** — the component is asked one thing.

Each list is whole: every case is of one kind it names, and every kind it
names has a case. A runner names every kind it answers and refuses the
rest, so this table is the list of kinds it needs. `schemas/vectors/<component>.schema.json` says the same for a
validator, and is written from the row.

| Component | Its shapes are written in | A case's kind is told by |
|-----------|---------------------------|--------------------------|
| `activitypub` | the head of `crates/lunarlight-activitypub/tests/vectors.rs` | the directories: `id/`, `media/`, `actor/`, `key/`, `activity/`, `inbox/`, `webfinger/request/`, `webfinger/asked/`, `webfinger/read/`, `webfinger/written/`, `nodeinfo/links/`, `nodeinfo/located/`, `nodeinfo/read/`, `nodeinfo/written/`, `nodeinfo/ordered/`, `outbox/deliver/`, `outbox/fetch/`, `outbox/sign/` or `outbox/outcome/` |
| `audit` | the head of `crates/lunarlight-audit/tests/vectors.rs` | the directory: `record/` |
| `aws` | [`aws/README.md`](aws/README.md) | the key of `input`: `sign`, `presign`, `preview`, `endpoint`, `configured`, `secret_request`, `secret_answer`, `secret_values`, `lambda_request`, `lambda_response`, `s3_request`, `s3_answer`, `policy`, `s3_form`, `region`, `container_endpoint`, `container_request`, `container_answer`, `web_identity_request`, `web_identity_answer` or `error_name` |
| `aws-lambda` | the head of `crates/lunarlight-aws-lambda/tests/vectors.rs` | the directory: `address/`, `invoked/`, `answer/`, `failure/`, `given/` or `served/` |
| `backoff` | the head of `crates/lunarlight-backoff/tests/vectors.rs` | the directory: `wait/`, `jitter/`, `share/`, `breaker/`, `kept/`, `target/`, `bucket/` or `kept-bucket/` |
| `browser` | the head of `crates/lunarlight-browser/tests/vectors.rs` | the directories: `cdp/command/`, `cdp/message/`, `cdp/press/`, `cdp/compose/`, `cdp/tree/`, `bidi/command/`, `bidi/message/`, `shots/cdp/` or `shots/bidi/` |
| `bytes` | the head of `crates/lunarlight-bytes/tests/vectors.rs` | the key of `input`: `reads`, `lower_hex` or `decimal` |
| `calendar` | the head of `crates/lunarlight-calendar/tests/vectors.rs` | the directory: `days/`, `civil/`, `days_in/`, `leap/` or `weekday/` |
| `cassette` | [`cassette/README.md`](cassette/README.md) | the directory: `read/`, `replay/` or `scrub/` |
| `catalog` | [`catalog/README.md`](catalog/README.md) | the directory: `check/`, `dropped/`, `render/`, `lasting/`, `agreed/`, `translation/` or `source/` |
| `cbor` | the head of `crates/lunarlight-cbor/tests/vectors.rs` | the directory: `read/` or `prefix/` |
| `chat` | the head of `crates/lunarlight-chat/tests/vectors.rs` | the directories: `post/`, `answer/`, `act/`, `done/`, `pins/`, `whoami/`, `history/`, `interaction/`, `reply/` or `call/` |
| `ci` | the head of `crates/lunarlight-ci/tests/vectors.rs` | the directories: `job/`, `annotation/`, `mask/`, `output/`, `inert/`, `continuing/`, `json/`, `log/`, `inline/`, `summary/`, `id-token/`, `uses/`, `workflow/`, `action/`, `results/request/` or `results/answer/` |
| `claim` | the head of `crates/lunarlight-claim/tests/vectors.rs` | the directory: `read/` or `silence/` |
| `client` | the head of `crates/lunarlight-client/tests/vectors.rs` | the directory: `answer/` |
| `cloudevents` | the head of `crates/lunarlight-cloudevents/tests/vectors.rs` | the directories: `json/read/`, `json/batch/`, `json/each/`, `json/write/`, `http/read/` or `http/write/` |
| `codegen` | the head of `crates/lunarlight-codegen/tests/vectors.rs` | the directory: `reserved/`, `unreserved/`, `identifier/`, `literal/`, `property/`, `doc/`, `scope/`, `writer/`, `generate/`, `objects/`, `names/` or `opened/` |
| `codeowners` | [`codeowners/README.md`](codeowners/README.md) | the directory: `read/`, `compiled/`, `owners/` or `write/` |
| `config` | the head of `crates/lunarlight-config/tests/vectors.rs` | the directories: `dotenv/read/`, `dotenv/set/`, `dotenv/put/`, `dotenv/insert/`, `dotenv/remove/`, `dotenv/remove_last/`, `dotenv/rename/`, `ini/read/`, `ini/set/`, `ini/put/`, `ini/insert/`, `ini/remove/`, `ini/rename/`, `path/dotted/`, `path/get/`, `path/set/`, `region/put/`, `region/within/`, `region/without/`, `region/carried/`, `region/owners/`, `ours/mark/`, `ours/check/`, `php/get/`, `php/set/`, `php/put/`, `php/insert/`, `php/insert_at/`, `php/remove/` or `php/rename/`, or any of them below `where/`, which asks for the refusal in full |
| `contract` | the head of `crates/lunarlight-contract/tests/vectors.rs` | the directory: `read/` |
| `crawl` | the head of `crates/lunarlight-crawl/tests/vectors.rs` | the directories: `robots/`, `sitemap/read/` or `sitemap/write/` |
| `crypto` | the head of `crates/lunarlight-crypto/tests/vectors.rs` | the directories: `key/public/`, `key/private/`, `key/raw/`, `key/read/`, `key/takes/`, `algorithm/jws/`, `algorithm/http/`, `algorithm/cose/`, `der/`, `der-write/`, `der-tag/`, `pem/armour/`, `pem/unarmour/`, `pem/private/`, `cose-key/`, `ecdsa/from-der/`, `ecdsa/to-der/`, `sign/`, `verify/`, `seal/`, `open/`, `open-earlier/`, `seal-under/`, `open-under/`, `box-seal/`, `box-open/`, `box-public/`, `agree/`, `agreement-public/`, `push-seal/`, `push-open/`, `coded-seal/`, `coded-open/`, `coded-read/`, `jwk-set/`, `jws/`, `claims/`, `jwt/`, `x509/read/`, `x509/chain/`, `x509/list/`, `x509/points/`, `x509/names/`, `x509/make/`, `x509/issue/`, `x509/authority/`, `pkcs12/`, `pkcs12-read/`, `drawn/`, `x5c/`, `vapid/key/`, `vapid/subject/`, `vapid/token/`, `parts/`, `digest/`, `hash/`, `hmac/`, `hmac-holds/`, `bucket/`, `rollout/`, `jwk-write/`, `password/make/` or `password/check/` |
| `csv` | the head of `crates/lunarlight-csv/tests/vectors.rs` | the directory: `read/`, `write/` or `guard/` |
| `daemon` | the head of `crates/lunarlight-daemon/tests/vectors.rs` | the directory: `systemd/`, `timer/`, `launchd/`, `task/`, `shown/`, `printed/`, `queried/` or `owned/` |
| `directive` | the head of `crates/lunarlight-directive/tests/vectors.rs` | the directory: `read/` or `resolve/` |
| `doctor` | the head of `crates/lunarlight-doctor/tests/vectors.rs` | one kind: a report written seven ways |
| `egress` | the head of `crates/lunarlight-egress/tests/vectors.rs` | the directory: `dial/`, `handshake/`, `tunnel/`, `request/`, `deadline/`, `cookies/`, `bound/`, `proxy/`, `pins/` or `ranges/` |
| `encoding` | the head of `crates/lunarlight-encoding/tests/vectors.rs` | the directories: `base64/encode/`, `base64/decode/`, `base64/decode-into/`, `base64/lenient/`, `hex/encode/`, `hex/decode/`, `percent/encode/`, `percent/form/` or `percent/decode/` |
| `exposition` | the head of `crates/lunarlight-exposition/tests/vectors.rs` | the directory: `format/`, `read/` or `write/` |
| `facts` | the head of `crates/lunarlight-facts/tests/vectors.rs` | `input.language`: `blade`, `javascript`, `php`, `rust`, `tsx`, `typescript` or `vue` |
| `feed` | the head of `crates/lunarlight-feed/tests/vectors.rs` | the key of `input`: `text`, `text_base64` or `answers` |
| `files` | the head of `crates/lunarlight-files/tests/vectors.rs` | the directories: `below/`, `walk/`, `grant/make/`, `grant/check/` or `grant/takes/` |
| `forge` | the head of `crates/lunarlight-forge/tests/vectors.rs` | the directory: `repository/`, `request/`, `answer/`, `pages/`, `poll/`, `until/`, `flow/`, `event/` or `host/`, or a GitHub App's `app/jwt/`, `app/request/`, `app/flow/` or `app/minted/` |
| `gateway` | the head of `crates/lunarlight-gateway/tests/vectors.rs` | the directories: `discord/`, `slack/`, `driven/discord/` or `driven/slack/` |
| `gitconfig` | the head of `crates/lunarlight-gitconfig/tests/vectors.rs` | the directory: `read/`, `get/`, `subsections/`, `include/`, `remote/`, `url/`, `identity/` or `git-dir/` |
| `glob` | the head of `crates/lunarlight-glob/tests/vectors.rs` | the directory: `match/`, `characters/`, `overlap/`, `begins/`, `below/`, `kept/`, `captures/`, `fill/` or `word/` |
| `gzip` | the head of `crates/lunarlight-gzip/tests/vectors.rs` | the directory: `read/`, `hostile/`, `limits/` or `write/` |
| `hls` | the head of `crates/lunarlight-hls/tests/vectors.rs` | the directory: `read/`, `rewrite/`, `every/` or `value/` |
| `http` | the head of `crates/lunarlight-http/tests/vectors.rs` | the directories: `template/check/`, `template/match/`, `template/fill/`, `host/read/`, `host/refused/`, `host/same/`, `host/special/`, `resolve/`, `date/`, `date-write/`, `mail-date/`, `retry-after/`, `structured/dictionary/`, `next/`, `base/read/`, `base/below/`, `base/origin/`, `base/authority/`, `base/login/`, `base/graphql/`, `rate-limit/`, `refusal/`, `announced/`, `link/`, `local/admits/`, `local/host/`, `local/origin/`, `local/url/`, `cookie/set/`, `cookie/header/`, `cookie/write/`, `cookie/pairs/`, `cookie/jar/`, `coding/choose/`, `coding/vary/`, `coding/weakened/`, `idempotency/new/`, `idempotency/random/`, `idempotency/read/`, `unanswered/kind/`, `unanswered/error/`, `call/answer/`, `call/request/`, `call/unsendable/`, `authorization/read/`, `authorization/write/`, `credential/`, `target/read/`, `media/read/`, `percent/text/`, `form/read/`, `form/get/`, `multipart/read/`, `multipart/get/`, `multipart/boundary/`, `multipart/name/`, `poll/read/`, `proxy/client/`, `proxy/end-to-end/`, `range/read/`, `range/content/`, `range/answer/`, `range/received/`, `received/shown/`, `session/signed/`, `security/write/`, `quota/policy/`, `quota/standing/`, `retirement/write/`, `cache-control/write/`, `cache-control/read/`, `cache-control/unshared/`, `entity-tag/read/`, `entity-tag/sha256/`, `conditions/weigh/`, `conditions/part/`, `conditions/written/`, `conditions/kept/`, `token/check/`, `segment/check/`, `bound/request/` or `bound/redirect/` |
| `ical` | the head of `crates/lunarlight-ical/tests/vectors.rs` | the directory: `fold/`, `escape/`, `unescape/`, `read/`, `events/`, `write/`, `rule/`, `expand/`, `vtimezone/`, `freebusy/`, `alarm/` or `busy/` |
| `ident` | the head of `crates/lunarlight-ident/tests/vectors.rs`, and where each case's number comes from in [`ident/README.md`](ident/README.md) | the directory: `gtin/`, `iban/`, `vat/`, `kvk/`, `postcode/`, `phone/`, `dialling/`, `eleven/`, `mod97/` or `date/` |
| `idna` | the head of `crates/lunarlight-idna/tests/vectors.rs` | the directories: `host/`, `label/`, `a-label/`, `bidi/`, `punycode/encode/`, `punycode/decode/`, `to-ascii/`, `to-unicode/`, `unicode/read/` or `unicode/normalized/` |
| `ip` | the head of `crates/lunarlight-ip/tests/vectors.rs` | the directories: `address/`, `carried/`, `range/read/`, `range/around/`, `range/contains/`, `key/`, `special/`, `public/` or `not-public/` |
| `json` | the head of `crates/lunarlight-json/tests/vectors.rs` | the directory: `parse/`, `edit/`, `session/`, `canonical/`, `number/`, `quoted/`, `compact/`, `indented/`, `pointer/read/`, `pointer/resolve/`, `where/`, `itemised/`, `duration/`, `rpc/call/`, `rpc/reply/`, `rpc/requests/` or `rpc/answers/` |
| `jsonld` | the head of `crates/lunarlight-jsonld/tests/vectors.rs` | the directories: `read/`, `is/`, `duration/read/`, `duration/write/` or `script/` |
| `ledger` | the head of `crates/lunarlight-ledger/tests/vectors.rs` | the directories: `due/`, `moments/`, `takes/` or `wakes/` |
| `lines` | the head of `crates/lunarlight-lines/tests/vectors.rs` | the directory: `map/`, `position/`, `offset/`, `line/`, `end/`, `measure/`, `shorten/`, `decode/`, `refusal/` or `without/` |
| `llm` | [`llm/README.md`](llm/README.md) | the directory: `request/`, `answer/`, `schema/` or `check/` |
| `locale` | [`locale/README.md`](locale/README.md) | the key of `input`: `parse`, `canonical`, `validate`, `spelling`, `spelled`, `likely`, `shortened`, `fallbacks`, `accept`, `filter`, `lookup`, `names`, `named`, `direction`, `iso_639_1`, `address_words` or `address_marks` |
| `mail` | the head of `crates/lunarlight-mail/tests/vectors.rs` | the directories: `address/`, `host/`, `mailbox/`, `message-id/`, `header/`, `body/`, `date/`, `message/`, `attachment/`, `stuffing/`, `reply/`, `dialogue/`, `conversation/`, `vendors/request/`, `vendors/answer/`, `vendors/message-id/request/`, `vendors/message-id/answer/` or `vendors/turn/` |
| `markdown` | the head of `crates/lunarlight-markdown/tests/vectors.rs` | the directories: `parse/`, `front/read/`, `front/write/`, `chat/convert/`, `chat/literal/`, `chat/chunk/`, `chat/lenient/convert/`, `chat/lenient/chunk/`, `chat/held/`, `escape/`, `unescape/`, `html/markdown/`, `html/text/`, `html/flattened/`, `html/line/`, `html/render/` or `links/` |
| `mcp` | the head of `crates/lunarlight-mcp/tests/vectors.rs`, and where each case of `2026-07-28` comes from in [`mcp/README.md`](mcp/README.md) | the directories: `negotiate/`, `session/`, `exchange/`, `refused/`, `stdio/read/`, `stdio/write/`, `http/judge/`, `http/begins/`, `http/exchange/`, `http/session-id/` or `http/stream/` |
| `merge` | the head of `crates/lunarlight-merge/tests/vectors.rs` | the directory: `keyed/` or `text/` |
| `messageformat` | [`messageformat/README.md`](messageformat/README.md) | the key of `input`: `format`, `parse`, `check`, `compare`, `arguments`, `cardinal`, `ordinal`, `plural_samples`, `plural_categories`, `plural_evaluate`, `plural_header`, `plural_forms`, `placeholders`, `placeholder_compare`, `placeholder_lenient`, `laravel_forms`, `laravel_index`, `laravel_read`, `laravel_segment`, `laravel_coverage`, `pseudo`, `pseudo_laravel`, `pseudo_keeping`, `pseudo_write_keeping` or `pseudo_laravel_keeping` |
| `moth` | the head of `crates/lunarlight-moth/tests/vectors.rs` | the directory: `cors/`, `hosts/` or `upgrade/` |
| `moth-workers` | the head of `crates/lunarlight-moth-workers/tests/vectors.rs` | the directory: `analytics/` |
| `named` | the head of `crates/lunarlight-named/tests/vectors.rs` | the directory: `edits/`, `within/`, `budget/`, `nearest/`, `words/` or `casing/` |
| `oauth` | the head of `crates/lunarlight-oauth/tests/vectors.rs` | the directories: `request/`, `preview/`, `token/`, `refusal/`, `held/`, `keys/`, `assertion/`, `pkce/`, `authorization/`, `callback/`, `device/request/`, `device/preview/`, `device/read/`, `device/poll/`, `revocation/request/`, `revocation/preview/`, `revocation/read/`, `discovery/url/`, `discovery/read/`, `discovery/kept/`, `access/`, `introspection/request/`, `introspection/check/`, `resource/write/`, `resource/read/`, `challenge/`, or `vendors/microsoft/endpoints/`, `vendors/microsoft/tenant/`, `vendors/microsoft/scope/`, `vendors/google/table/`, `vendors/google/audience/`, `vendors/forge/endpoints/`, `vendors/forge/info/request/`, `vendors/forge/info/read/` or `vendors/access/`, which [`oauth/vendors/README.md`](oauth/vendors/README.md) cites the vendors' pages for |
| `oci` | the head of `crates/lunarlight-oci/tests/vectors.rs` | the directory: `reference/`, `digest/`, `platform/`, `manifest/`, `challenge/`, `credentials/`, `tags/`, `catalog/`, `referrers/`, `signatures/`, `exists/`, `blob/`, `mount/` or `renewal/` |
| `openid` | [`openid/README.md`](openid/README.md) | the directory: `check/` |
| `pace` | the head of `crates/lunarlight-pace/tests/vectors.rs` | the directory: `again/`, `send/`, `outcome/`, `failure/`, `allowance/` or `paced/` |
| `parts` | the head of `crates/lunarlight-parts/tests/vectors.rs` | the directory: `id/`, `writing/`, `list/`, `focus/`, `dialog/`, `tabs/`, `notice/`, `field/`, `asking/`, `leaving/`, `copying/`, `by-hand/`, `shelf/` or `thrown/` |
| `problem` | the head of `crates/lunarlight-problem/tests/vectors.rs` | the directory: `document/`, `told/`, `folded/`, `declared/` or `retry/` |
| `promql` | the head of `crates/lunarlight-promql/tests/vectors.rs` | the directory: `api/`, `evaluate/`, `parse/` or `suite/` |
| `prose` | the head of `crates/lunarlight-prose/tests/vectors.rs` | the key of `input`: `texts` or `built` |
| `queue` | the head of `crates/lunarlight-queue/tests/vectors.rs` | the directories: `envelope/sent/`, `envelope/read/` or `envelope/letter/` |
| `re2` | the head of `crates/lunarlight-re2/tests/vectors.rs` | the directory: `find/`, `groups/` or `read/` |
| `redact` | [`redact/README.md`](redact/README.md) | the key beside `rules`: `text`, `taken`, `scan`, `value`, `nested`, `repeated`, `pieces`, `lines`, `spell`, `reference`, `holds`, `gate`, `alike`, `learned` or `left_out` |
| `registry` | the head of `crates/lunarlight-registry/tests/vectors.rs` | the directory: `normalized/`, `package/`, `request/`, `versions/` or `namespace/` |
| `said` | the head of `crates/lunarlight-said/tests/vectors.rs` | the directory: `json/`, `english/`, `open/` or `fields/` |
| `schedule` | the head of `crates/lunarlight-schedule/tests/vectors.rs` | the directory: `cron/`, `fires/`, `interval/`, `quiet/`, `weekly/` or `instant/` |
| `schema` | the head of `crates/lunarlight-schema/tests/vectors.rs` | the directory: `suite/`, `read/`, `check/`, `every/`, `format/`, `model/` or `compare/` |
| `secret` | the head of `crates/lunarlight-secret/tests/vectors.rs` | the directories: `setting/`, `withheld/`, `excerpt/`, `without-secrets/`, `whole/`, `address/`, `path/`, `drawn/`, `repeated/`, `redaction/`, `expired/`, `strict/`, `same/`, `bound/read/` or `bound/sent/` |
| `session` | [`session/README.md`](session/README.md) | the directories: `id/`, `key/`, `standing/` or `site/` |
| `settings` | the head of `crates/lunarlight-settings/tests/vectors.rs` | one kind: an application's settings asked for in order |
| `shortcuts` | the head of `crates/lunarlight-shortcuts/tests/vectors.rs` | the directory: `read/`, `keeper/`, `list/`, `press/`, `help/`, `field/` or `platform/` |
| `shown` | the head of `crates/lunarlight-shown/tests/vectors.rs` | the directory: `value/`, `lines/`, `bytes/`, `columns/`, `within/`, `wrapped/` or `ignorable/` |
| `signature` | the head of `crates/lunarlight-signature/tests/vectors.rs` | the directories: `message/base/`, `message/presented/`, `message/sign/`, `message/verify/`, `cavage/header/`, `cavage/presented/`, `cavage/sign/`, `cavage/verify/`, `cavage/digest/`, `digest/check/`, `digest/write/`, `multibase/decode/`, `multibase/encode/`, `proof/shown/`, `proof/unproved/`, `proof/sign/` or `proof/verify/` |
| `sigstore` | the head of `crates/lunarlight-sigstore/tests/vectors.rs` | the directory: `message/`, `statement/`, `image/` or `attestation/` |
| `slack` | the head of `crates/lunarlight-slack/tests/vectors.rs` | the directory: `refusal/` or `code/` |
| `socket` | the head of `crates/lunarlight-socket/tests/vectors.rs` | the directory: `frames/`, `write/`, `close/`, `place/`, `at-web/`, `dial/`, `handshake/`, `unchosen/` or `session/` |
| `spa` | the head of `crates/lunarlight-spa/tests/vectors.rs` | the directory: `serve/` or `list/` |
| `sql` | the head of `crates/lunarlight-sql/tests/vectors.rs` | the directories: `cursor/made/`, `cursor/read/`, `checksum/`, `file/`, `statement/` or `plan/` |
| `sse` | the head of `crates/lunarlight-sse/tests/vectors.rs` | the directory: `parse/` or `write/` |
| `statement` | [`statement/README.md`](statement/README.md) | `input.op`: `detect`, `read`, `check` or `options` |
| `store` | the head of `crates/lunarlight-store/tests/vectors.rs` | the directories: `limit/take/`, `limit/kept/`, `page/cursor/`, `page/cut/`, `together/`, `records/`, `remote/request/`, `remote/read/`, `remote/answers/`, `remote/answered/`, `remote/error/` or `remote/failed/` |
| `tar` | the head of `crates/lunarlight-tar/tests/vectors.rs` | the directory: `read/`, `hostile/`, `limits/` or `write/` |
| `textmark` | the head of `crates/lunarlight-textmark/tests/vectors.rs` | the directory: `mark/` or `read/` |
| `token` | [`token/README.md`](token/README.md) | the directories: `mint/`, `read/`, `once/`, `hash/of/`, `hash/read/`, `hash/hex/`, `random/`, `code/mint/`, `code/holds/`, `totp/code/`, `totp/check/`, `totp/base32/` or `totp/uri/` |
| `toml` | the head of `crates/lunarlight-toml/tests/vectors.rs` | the directory: `read/`, `get/`, `keys/`, `len/`, `span/`, `set/`, `put/`, `insert/`, `insert_at/`, `remove/`, `rename/`, `push/`, `clear/`, `splice/`, `comment/`, `sectioned/`, `quoted/`, `bare/`, `spelt/`, `spelling/`, `refused/` or `setting/`, or any of them below `where/`, which asks for the refusal in full |
| `trace` | the head of `crates/lunarlight-trace/tests/vectors.rs` | the directories: `traceparent/`, `tracestate/`, `context/`, `traces/json/`, `traces/protobuf/`, `metrics/json/`, `metrics/protobuf/`, `metrics/prometheus/`, `logs/json/`, `logs/protobuf/`, `answers/json/` or `endpoint/` |
| `translate` | the head of `crates/lunarlight-translate/tests/vectors.rs` | the directory: `request/`, `answer/`, `batches/`, `language/` or `glossary/` |
| `tuf` | the head of `crates/lunarlight-tuf/tests/vectors.rs` | one kind: a client's renewals, one after the other |
| `unicode` | the head of `crates/lunarlight-unicode/tests/vectors.rs` | the directory: `graphemes/` or `columns/` |
| `units` | the head of `crates/lunarlight-units/tests/vectors.rs` | the directories: `write/`, `read/`, `duration/read/`, `duration/write/`, `duration/decimal/`, `rate/read/` or `rate/exceeds/` |
| `url` | the head of `crates/lunarlight-url/tests/vectors.rs` | the directories: `wpt/parse/`, `wpt/host/`, `parse/`, `shown/`, `long/`, `slice/` or `origin/` |
| `version` | the head of `crates/lunarlight-version/tests/vectors.rs` | the directory: `read/`, `compare/`, `form/`, `mixed/`, `bump/`, `message/` or `pattern/` |
| `webauthn` | the head of `crates/lunarlight-webauthn/tests/vectors.rs` | the directories: `configuration/`, `registration-options/`, `authentication-options/`, `registration/`, `authentication/`, `record/`, `ceremony/`, `models/`, `metadata/`, `app-attest/configuration/`, `app-attest/attestation/`, `app-attest/assertion/`, `app-attest/key/`, `android-attest/configuration/`, `android-attest/attestation/` or `android-attest/description/` |
| `webhook` | [`webhook/README.md`](webhook/README.md) | the key of `input`: `vendor`, `scheme`, `openid`, `id_token`, `bot_framework`, `endorsement` or `sign` |
| `webpush` | the head of `crates/lunarlight-webpush/tests/vectors.rs` | the directory: `endpoint/`, `topic/`, `subscription/`, `request/` or `answer/` |
| `xml` | the head of `crates/lunarlight-xml/tests/vectors.rs` | the directories: `html/escape/`, `html/text/` or `html/tree/` |
| `yaml` | [`yaml/README.md`](yaml/README.md) | the directories: `read/`, `stream/`, `suite/`, `where/`, `node/`, `edit/set/`, `edit/put/`, `edit/put_at/`, `edit/push/`, `edit/insert_at/` or `edit/remove_at/` |

The examples of the CommonMark spec in `markdown/html/render/spec/` and of
the GFM spec in `markdown/html/render/gfm-spec/` are under CC-BY-SA 4.0, as
the `LICENSE.txt` beside each says, unlike the rest of `markdown/`: a copy
of them, changed or not, stays under that licence.

A component that needs data of its own to answer, such as the IANA registry
for `locale` or CLDR's plural rules for `messageformat`, reads it from the
crate's `data/` directory, and its README says so.

## Passing

An implementation runs a case by handing `input` to its own code and
comparing what comes back with `expect`:

- `{ "ok": <answer> }` is met when the code answers, and its answer, written
  in the component's shape, is equal to `<answer>` as JSON values are: an
  object has the same keys with equal values, in any order; a list has
  equal items in the same order; a string has the same code points; a
  number has the same value as a double, so `1` and `1.0` are one number;
  `null`, `true` and `false` are themselves, and none of them is equal to
  `0`, `""` or a number. Where a component holds a whole rendering as one
  string, such as `doctor`'s JSON, the string is compared, and so are its
  bytes. Where a component's README says how a part of its answer compares,
  such as `yaml`'s floats as the doubles they are, that holds for that part.
- `{ "error": "<kind>" }` is met when the code refuses the input, and the
  kind of its refusal is `<kind>`. Its message is not compared. Each place
  beside the kind is met when the refusal names that place, and a refusal
  that names a place the vector leaves out does not meet it.

Nothing else meets an `expect`: an answer where an error is expected, a
refusal of another kind, or a refusal or crash that has no kind at all.

An implementation passes a component when it meets the `expect` of every
case below the component's directory, or below each directory of it the
implementation says it covers, such as one vendor of `webhook`.

Passing a part is passing that part: a case below a covered directory that the
implementation cannot run, because it does not know the kind or a key, is a
failure and not a skip. Nothing in a case's name or order matters to the
answer, so cases may be run in any order and side by side.

## A runner

A runner is the program that holds one implementation to one component's
vectors. Lunarlight's own are its `tests/vectors.rs`, the extension's
`*VectorsTest.php` and its `vectors.test.ts`; a project that holds its own code to the vectors
writes one in its own language, and `lunarlight-check` and CI read what it
reports. A runner conforms when it does each of these.

1. **It reads the directory when it runs.** It takes every file below
   `vectors/<component>/`, at any depth, from the directory as it is, and
   never from a list of files, so a case that is added is run without
   being named anywhere. Each `.json` file is a case; a file or directory
   whose name begins with `.` is passed over. Asked for parts of a
   component, it reads every file below each part's directory instead.
2. **It holds each file to the format.** A file that is not JSON, that has
   a key the format does not define or lacks one, or whose `component` or
   `case` is not its directory or path, is a failed case, under the case
   its path gives.
3. **It removes the seams** of the components that have them, before it
   reads the input or the answer.
4. **It knows every kind it answers, and refuses the rest.** It tells a
   case's kind as [the table](#the-components) says, and a case of a kind
   it does not name is a failed case, never a skipped one and never
   answered as another kind. So is a case whose input holds a key it does
   not read.
5. **It answers each case alone** and compares as [Passing](#passing)
   says. A case that crashes the code is a failed case, and the run goes on
   to the next.
6. **It reports every case it was given once**, as a line of JSON on its
   standard output, valid against
   [`schemas/vector-result.schema.json`](../schemas/vector-result.schema.json),
   in any order:

   ```json
   {"component": "backoff", "case": "wait/doubles", "outcome": "pass"}
   {"component": "backoff", "case": "jitter/past-100", "outcome": "fail", "detail": "expected {\"error\": \"out_of_range\"}, answered {\"ok\": {\"wait_ms\": 0}}"}
   ```

   `outcome` is `pass` or `fail`. `detail` says why a case failed, for a
   person; it is never compared. Nothing else is written to standard
   output; standard error is free.
7. **Its exit status is the run's.** `0` when it ran at least one case and
   every case passed, `1` when a case failed or there was no case to run,
   and `2` when it could not run at all, such as a directory it cannot
   read.

A runner that `lunarlight-check` starts is handed the directory that holds
the components, then the component, then any parts, each a directory below
the component's:

```sh
<runner> <vectors directory> <component> [<part>...]
```

What reads a runner's report holds it to the files as well as to its exit
status: the run passes when every line is valid against the schema, the
cases it names are exactly the `.json` files below the directories it was
handed, each named once, there is at least one, and every outcome is
`pass`. A runner that stops early, or passes over a file, fails there even
where it exits with `0`.

## Pinning the vectors

Every crate and package of Lunarlight is at one version (SPEC 1.5), and a
release is tagged `v<version>`. The vectors at that tag are the answers of
every implementation at that version.

An implementation outside this repository pins them by the tag: it records
the release it was last held to, and takes `vectors/` and `schemas/` from
that tag, by a sparse checkout or an archive of the two directories. Until
the first release is tagged, a commit's hash is the pin, the same way.

The answers at one pin are
consistent with each other and with the code at that pin; a change to an
answer is in the commit that changed the code, and
`git log <pin>.. -- vectors/<component>` lists those since a pin.

The format and the runner's contract on this page change only with
`crates/lunarlight-arch/src/vectors.rs`, `readers.rs` and `kinds.rs` beside
it, the schemas and [`vector_runner.py`](../.github/scripts/vector_runner.py),
in the same commit, so the page at a pin is the contract
for the vectors at that pin.

## Checking the format

`lunarlight-arch` holds every file to this format in its tests, before any
implementation reads one:

- `every_vector_is_in_the_format` holds every file to this format.
- `every_vector_is_valid_against_the_published_schema` holds them to the
  schema an outside implementation is handed. A second test there refuses
  with the schema every file the rule refuses, so the two cannot drift
  apart.
- `every_vector_is_read_alike_in_every_language` holds the numbers and
  names above: an integer a double does not hold, an answer of `-0`, and a
  name that begins with `.` all fail it.
- `the_table_of_components_names_every_component_and_kind` holds
  [the table](#the-components) to the directories of `vectors/`, each
  row's kinds to its component's cases and to the code of its Rust runner,
  and each `schemas/vectors/<component>.schema.json` to what
  `cargo run -p lunarlight-arch -- vector-schema <component>` writes from
  the row.
- `every_vector_is_valid_against_its_component_s_schema` holds every
  vector to that schema.

The scripts' tests run [`vector_runner.py`](../.github/scripts/vector_runner.py)
over `vectors/backoff/` and over broken copies of it, so the contract above
is enough to write a runner from.

## Running them

```sh
just vectors
```

runs [`run.sh`](run.sh), which finds every implementation that exists and
runs the vectors through it. It finds them by where they are:

| Implementation | It exists when | It is run with |
|----------------|----------------|----------------|
| Rust | `crates/lunarlight-<component>/tests/vectors.rs` exists | `cargo nextest run -p lunarlight-<component> --test vectors` |
| Rust adapter of a port | `crates/lunarlight-<component>-<adapter>/tests/vectors.rs` exists, and `vectors/<component>-<adapter>/` holds no vector | `cargo nextest run -p lunarlight-<component>-<adapter> --test vectors`, where `<component>` or the adapter is reached |
| bridge | `bindings/bridge/` is in the workspace | `cargo nextest run -p lunarlight-bridge --all-features --test vectors` |
| C ABI | `bindings/c/` is in the workspace | `cargo nextest run -p lunarlight-c --all-features --test vectors` |
| WIT component | `bindings/wit/` is in the workspace | `just wit vectors`, under wasmtime, in a CI job of its own |
| TypeScript package | `packages/ts/<component>/package.json` exists | `pnpm run vectors` in that directory |
| wasm build | `bindings/wasm/` exists | `bindings/wasm/vectors.sh` |

The PHP extension, the Python packages, the Go module, the Swift package and
the JVM packages are not run here: each builds against its own toolchain,
and `just php-ext`, `just python vectors`, `just go wasm vectors`,
`just swift engine vectors` and `just jvm wasm check` run them, in CI too.

The run passes while an implementation does not exist yet, and it fails
when:

- an implementation that exists fails a vector, or its command fails for any
  other reason, a missing tool included;
- `vectors/<component>/` holds a vector and the Rust crate has no
  `tests/vectors.rs` to run it, so a vector cannot be added and never read;
- `tests/vectors.rs` exists and neither its component nor the port it is
  an adapter of has a vector, or it runs no test, so a runner cannot pass
  by reading nothing;
- a TypeScript package of a component that has vectors defines no
  `vectors` script, or the wasm binding has no `vectors.sh`.

Each implementation's runner reads every `.json` file under its component's
directory, and fails on a file it cannot run.

The Rust runner reads its directory when the test runs, through
`lunarlight_testkit::vectors::answer_vectors`, or `answer_vectors_with`
where it first takes out its component's seams or passes over the cases of
a feature it was built without, with the directory named from its own
manifest's: `concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/<component>")`.

Each file is read as testkit's one `Vector`, with the runner's own types
for its `input` and `expect`, and held to its component and its case. A
vector that was just added is run by the next `just vectors` or `just test`
without a build script, and the published crate builds nothing from
outside its package.

The test kit reads a component's directory at most 16
directories deep and 4096 files in all, and fails a run past either.
`lunarlight-arch` fails while a runner reads its vectors any other way, or
defines a `Vector` of its own.

## Changing an engine

A commit that changes an engine (a crate of layer 2), or any other
component that has vectors, changes that component's vectors in the same
commit or in another of the same push.

CI's `vectors-touched` step fails a push to `main` that changes a
component's `src/` and not its vectors: its crate's, or its TypeScript
package's own `packages/ts/<component>/src/`. It is held against the merge base
with the newest commit on `main` where its job passed, so what one push
leaves red is asked again of the next, and `just vectors-touched` runs the
same before a push.

Which implementations a component has does not matter here: one that
exists only in Rust is held to its vectors by its Rust runner alone.

A change that cannot alter an answer, such as a comment
or a rename inside the crate, says so with a line
`Vectors: unchanged (<component>[, <component>...]), <why>` in one of the
commit messages of the push. It waives the components it names and no
other; a line of another form waives nothing, and the step reports it.

A waiver is its author's word, so the vectors tier tests it. Each crate
that passed by its waiver alone has its mutants of the change run against
its vectors runner alone (`vectors-waived.sh`). Each that survives is a
line no vector reads, and is named in the job's summary.
