# lunarlight-wasm

The engines of Lunarlight as one WebAssembly module, for JavaScript hosts such
as Cloudflare Workers. It is published as `@nightworksio/lunarlight-wasm`, and
built with `wasm-bindgen` once per feature, so a Worker carries only the
engines it uses.

## What goes through the module

SPEC 2.3 says which components have a TS package, each with the same API as
the crate, which uses this module where it is handed one that carries its
engine and answers with its own code otherwise. Which components the module
carries follows from what each one is:

| Component | In the module | Why |
|-----------|---------------|-----|
| `redact` | yes | An engine: the TS package answers on its own, and the module is the faster way to the same answers. The redactor, the gate, the spellings, the values learned and the matching by shape are all in it. |
| `openid` | yes | An engine: what it accepts is a forged sign-in. The TS package checks an ID token on WebCrypto, and the module answers the same. |
| `webhook` | yes | An engine: the TS package verifies, checks a bot's token and signs on WebCrypto, and the module answers the same. |
| `statement` | yes | An engine: the TS package reads every format with its own reader, and the module reads the same, sooner. A Worker that reads bank exports takes one or the other. |
| `webauthn`, `token`, `session` | yes | Sign-in (ADR-0015): passkey ceremonies, signed tokens, one-time codes and TOTP codes, a session's id, limits and cross-site check. One answer in production: the TS packages hand their work to the module, and can require it. |
| `messageformat` | no | An engine whose TS package is the engine on its own, in pure TS: the module carries no glue for it. |
| `locale`, `secret`, `clock`, `shown`, `backoff`, `problem`, `json`, `http`, `crypto`, `oauth`, `mail`, `gateway`, `forge`, `activitypub`, `cassette`, `doctor` | no | Values, formats, and requests that wait on a network, small and fast in TS. Their packages are pure TS: crossing into the module would cost more than the work. |
| every other component | no | Rust only (ADR-0007). |

So the features are `openid`, `redact`, `webhook`, `statement`, `webauthn`,
`token` and `session`, and two parts of `webhook`:

- `webhook-id-token`, which is `webhook` and `openid`, with the check of the
  token of a bot's activity and an ID token taken once as a delivery is;
- `webhook-sign`, which is `webhook` with the signer of a delivery and the
  reader of a private key that it needs.

A Worker that verifies vendors' deliveries builds `webhook` and carries
neither, and no rules of a token; the TS package then checks a bot's token
and signs with its own code.
Every engine and both parts of `webhook` are on by default.

`auth` is what a sign-in service carries: `webauthn`, `token`, `session` and
`webhook-sign`, so one module answers passkeys, tokens, codes, sessions, the
cross-site check, and the signing of a request beside the check of its
signature.

## The packages built whole

`bundle.sh` builds a package an application installs with nothing else: the
module of one build with its glue, the TypeScript packages that answer
through it bundled with everything they depend on, their declarations, and
`SHA256SUMS`. `packages/ts/tools/bundled.ts` checks what it built, by the
package's name, in Node and inside workerd.

| Package | Script | Build | Holds |
|---------|--------|-------|-------|
| [`@nightworksio/lunarlight-auth`](auth/README.md) | `auth.sh` | `auth` | `session`, `token`, `webauthn`, `webhook` |
| [`@nightworksio/lunarlight-web`](web/README.md) | `web.sh` | `webhook-id-token` + `webhook-sign` | `webhook`, `openid`, and `webpush`, `ip` and `url`, which are pure TypeScript |

A release carries both. `release.yml` builds each from the release's tag
at its version, `bundle-pack.sh` packs it, and the run that built it
attests the tarball and attaches it to the release, once.

## The module on npm

`@nightworksio/lunarlight-wasm` is the default build with no TypeScript beside
it. [`npm/`](npm/README.md) holds its manifest and the entries that start the
module in Node, in a Worker and in a browser; `npm.sh` writes the package from
what `build.sh` built, and imports it in Node once. `release.yml`'s `wasm` job
packs it from the build it attaches, and `npm-publish` stages it with the
other packages.

## Size

`vectors.sh` builds each feature on its own, webhook whole, and `redact`
and `webhook` together, small rather than fast, and holds each gzipped
module to its budget:

- the build is `opt-level = "z"`, LTO and one codegen unit, with the names
  left out by wasm-bindgen rather than stripped, since stripping takes the
  section wasm-bindgen reads the module's Wasm features from;
- the module is then shrunk with the `wasm-opt` of binaryen 134 (`-O1`, and
  the passes that fold identical functions and drop what nothing reaches).

A Worker uploads the module gzipped, and `-Oz` makes it smaller raw but
larger gzipped. The budgets are measured with that wasm-opt, so `build.sh`
refuses any other. A path a panic names is said from a neutral root
(`/cargo`, `/rust`, `/lunarlight`), so the module names neither the machine
nor whoever built it.

| Build | Budget, gzipped |
|-------|-----------------|
| `openid` | 245 000 bytes |
| `redact` | 352 700 bytes |
| `webhook` | 239 500 bytes |
| `webhook-id-token` | 295 000 bytes |
| `webhook-sign` | 290 000 bytes |
| `statement` | 165 000 bytes |
| `session` | 101 100 bytes |
| `token` | 223 900 bytes |
| `webauthn` | 290 400 bytes |
| `auth` | 500 000 bytes |
| `webhook-id-token` + `webhook-sign` | 332 500 bytes |
| `redact` + `webhook` | 470 300 bytes (SPEC 2.3) |

A budget is raised on purpose, in the change that needs it. Those of
`redact`, `session`, `token`, `webauthn` and `redact` + `webhook` are the size
of the build and about 1% more, and the others leave more room.

Most of `redact` is what its rules need at run time: the regex compiler for
the patterns a caller gives, and Aho-Corasick for its keys and known values.

## The API

What crosses into the module and out of it is JSON and bytes, so what a
JavaScript value means is settled by the TS package that calls in, in one
place, the same with and without the module.

A credential, a key, a token, a header that carries one or a value the
redactor is told of, crosses as its own text in a list handed beside the
request, whose JSON names it by its place in the list, `{ "secret": 0 }`.
The module holds it as the bridge's secret handle from there, which wipes
the module's copy of it when it is dropped: a JavaScript host holds no
handle of the module's, and no credential is written into JSON.

A credential the module answers, a token, a code, a session's id, a spelling
or what a redactor took out, is copied from such a handle into a text of the
host's, and the random bytes one is made of are held as one. So no copy the
glue made is left in the memory the module hands out again. The host's own
texts are its garbage collector's.

Every function and class is a turn of `lunarlight-bridge`, the surface of
JSON and bytes that every binding is a layer over, and each of the module's
features turns on the bridge's feature of the same name.

A failure is an `Error` whose `kind` is the name the kind has in every
language, and whose `detail` is an object of the texts it says more, by
name: a refused time of a delivery names which as `timing`, and a refusal
about a header or a claim names it as `what`. Its `said` is what the
engine's error said in no language, `{ "id", "arguments" }` with each
private argument `null`, or `null` where it is said in words alone.

An instant is milliseconds since the Unix epoch, as `Date.getTime()` gives
them: in JSON an object, `{ "milliseconds": 1800000000000 }`, and a number
where it crosses on its own. In JSON, a bare number, a text and a count with a
fraction are refused as a `request`.

What something is kept until is cut up to the millisecond, and to the last
instant there is, about the year 9999, where it is past it. A clock that tells
a time past it tells none. A length of time is whole seconds: a margin and a
time retained are cut up to one.

- `versions()` answers, as JSON, the engines the build carries, each with
  its version: `{ "redact": "0.1.0" }`. A package hands its work only to a
  module that carries its engine at its own version. `webhook-id-token` is
  named beside `webhook` where the build checks a bot's token, and
  `webhook-sign` where it signs.
- `new Redactor(rules, values, names)` takes the rules as JSON: `marker`,
  `named_known`, `keys` (`sets`, `named`, `holding`, `ending`), `shapes`
  and `known`, the places of the values it knows, each the text at its
  place in `values` under the name at the same place in `names`, where it
  has one.
  `text(text)` and `value(json)` answer JSON with the result and its report,
  `taken(text)` answers, as a list of texts beside any JSON, what the
  redactor takes out of a text, and `stream(longestLine?)` gives a `Stream` with `push`, `finish`
  and `report`.
  A value is read up to 1 024 lists and objects deep, deeper than the package
  ever hands one over: it writes what is more than a thousand deep as the
  marker.
- `new Learned(rules, shortest, values, names)` holds values learned while
  the process runs, beside the rules' own, handed as a redactor's are, each
  shorter than `shortest` characters left alone. `timed(clock)` lets go of a
  value by the host's clock, an object whose `now()` gives a `Date`, and
  `margin(seconds)`, `retained(seconds)`, `crowdedPast(many)` and
  `spelled()` set the rest; each answers with the same values, so calls
  chain. `keep(value, name?, expires?)` and `keepUntil(value, name, expires)`
  take a secret's text and its name, and an expiry, and refuse one that is no
  number, `sent(text, values, names, expires?)` a JSON list of `{ "plain" }`
  and `{ "secret": place }` with the secrets beside it, each expiring at the
  milliseconds at its place in `expires` where it is given them; a secret
  that expires is held `margin` past it, kept or sent. `many()` says how
  many values are many, and `crowded()`,
  `redactor()` and `gate()` answer as the engine does.
- `new Gate(values)` takes the secrets' texts as a list, and
  `finds(bytes)` answers whether the bytes hold one, however they are
  written in them. It is the engine's own gate, which shares no code with
  the redactor, and it answers nothing else: the proof that a text was
  checked is the package's.
- `new Alike(uuids, hex, moments)` holds the values it is told of to their
  shape, and `difference(held, taken)` answers, as JSON, the pointers of the
  first difference of two JSON values, or `null`. A value nested deeper than
  the engine's JSON reader reads is refused as a `request`.
- `spelled(spelling, value, name?)` writes a secret's value in one
  spelling, by its name, and `spellings(value, name?, eitherCase)` in
  every one, as a list of texts. The value is held as a secret while it is
  spelled, and each spelling is handed back as a text of its own, never
  inside JSON.
- `holdsKey(keys, name)` answers whether one of the keys, written as rules
  write them, is `name`.
- `isReference(name)` answers whether the UTF-8 bytes `name` are the name
  of a secret that a redactor leaves as a reference.
- `vendors()` lists the webhook vendors. `verify(request, body, secrets)`
  verifies a delivery by a vendor's name or by a scheme, each key and each
  secret of a header the text at its place in `secrets`,
  `verifyToken(request, secrets)` a pushed token against the keys it is
  given, and a `Verified` answers what was proven
  with `proven()`: the scheme it was checked under, the proof, the id, and
  until when its signed time is accepted, an instant. In a build with
  `webhook-id-token`, `checkBotFramework(request, secrets)` holds the token
  Microsoft's Bot Framework sends with an activity to the rules of its cloud for a bot, with the keys
  of the set endorsed for a channel, and answers openid's `IdToken`, whose
  `verified()` is the delivery `once` takes;
  `botFrameworkEndorsement(jwks, channel)` answers, as JSON, the ids of the
  keys of a set endorsed for a channel and of those published for other
  channels alone, `{ "endorsed", "passed_over" }`.
  `once(verified, until)` accepts a verified delivery once, remembered until
  the milliseconds `until`, and leaves
  `verified` to its caller; `release(verified)` forgets one whose handling
  failed, so its sender's next attempt is accepted. Each answers a `Question`,
  or nothing where it is done: `asks()` is what the host's store is asked, as
  JSON, `{ "call": "insert", "id", "until" }` or `{ "call": "release", "id" }`,
  and `answer(json)` takes `{ "ok" }` or `{ "error": "unkept" }` and answers
  the next. The module makes no promise, which would never settle if it broke
  off. A store's failure is never quoted: what it says may hold a credential.
  In a build with `webhook-sign`, `sign(request, body, secrets)` writes the
  headers that sign a delivery as its vendor would, with a shared
  key or the PEM of a private key, the text at its place in `secrets`, as a
  JSON list of `[name, value]`; a refusal to
  sign has the kind of the engine's `Unsigned`.
- In a build with `openid`, `openidCheck(request, secrets)` holds an OpenID
  Connect ID token, and the values it is held to, each the text at its
  place in `secrets`, to the rules the request states. Its `IdToken`
  answers `said()` (the issuer and the subject), a `claim(name)` a pattern
  reads, `id()`, which token it is, and `until()`, the last instant it is
  accepted, in milliseconds, which a host that takes a token once keeps it
  by; in a build with `webhook-id-token`, `verified()` is it as the delivery
  `once` takes.
  Nothing it says is shown otherwise. `openidScreen(request, secrets)`
  holds the same request with no keys to the rules a token can be held to
  before its issuer's keys are fetched, and answers, as JSON, its issuer
  and the key it names, `{ "issuer", "key_id" }`; nothing is proven by it.
  `openidIsAlgorithm(name)` says whether a token may be signed with an
  algorithm, as JWS names it.
- `detect(bytes)` names the format of a bank's export, and
  `readStatements(bytes, options)` reads it with its self-check.
- In a build with `webauthn`, `webauthnBeginRegistration(request, random)`
  and `webauthnBeginAuthentication(request, random)` begin a ceremony,
  its challenge drawn from the bytes handed, and answer its options and
  the ceremony to keep, as JSON; `webauthnFinishRegistration(request)` and
  `webauthnFinishAuthentication(request)` check the browser's response
  against the ceremony and answer the record, as JSON.
  `webauthnConfiguration`, `webauthnRecord` and `webauthnCeremony` read
  and write each as the crate does.
- In a build with `token`, `tokenMint(request, random, secrets)` mints a
  token, its nonce the bytes handed, `tokenRead(request, secrets)` reads
  one under the keys the request names, `tokenRandom(random)` makes one of
  random bytes alone, and `tokenHash(request, secrets)` works out a
  token's hash or holds a token to one. `codeMint(request, random, secrets)`
  mints a one-time code and its kept form, `codeKept` keeps a code, and
  `codeHolds` holds a presented one to what was kept. `totpCode(request,
  secrets)` works out a TOTP code of a step, its digits as text, and
  `totpCheck(request, secrets)` answers the step a presented one holds at,
  or `null`. Every key, token, code and TOTP secret is the text at its
  place in `secrets`. A token or a code minted is answered as
  `{ json, secrets }`: the JSON names it by its place, `{ "secret": 0 }`,
  among the texts of `secrets`, so no credential is written into JSON.
- In a build with `session`, `sessionDraw(random)` draws a session's id from
  the bytes handed and answers it with its key, as `{ json, secrets }`, the id
  beside the JSON as a token is, `sessionKey(request, secrets)` works out or
  reads a key, `sessionStanding(request)` says where a session stands against
  its idle and absolute limits, its times instants, and `sessionCheck(request,
  secrets)` says where a request was sent from, refusing one sent by another
  site; a cookie's id and the form tokens are texts at their places in
  `secrets`.

## Building

`build.sh <features>` builds the module with the features named, into
`target/wasm-bindgen/<features>`. A feature is an engine, `redact`; a part of
one, `webhook-id-token` or `webhook-sign`; the layer whose engines it turns
on, `engines`; or `auth`, the engines of sign-in.

The default is every engine with its parts, which is what a release attaches:
`just wasm redact` builds a variant and says where it is. It needs the
`wasm32-unknown-unknown` target, the `wasm-bindgen` command of the version
in `Cargo.lock`, and the `wasm-opt` of binaryen 134.

A module that is given on carries the notices of its crates, which cargo-about
writes, so `bundle.sh` and a release need that command too.

The TypeScript packages' `vectors` scripts build their module with `build.sh`,
and run every vector through it.

## Vectors

`vectors.sh` runs every vector of each engine through its build, in Node and,
with `--workerd`, inside workerd through Miniflare, and shows each build to
the TypeScript packages of the other engines, which refuse it. It needs node
and what `build.sh` needs.

Off `wasm32-unknown-unknown` the crate has no glue, and what is left is
`versions()`. What the engines answer as JSON is `lunarlight-bridge`'s, whose
own tests cover it on the host and run every vector through it.
