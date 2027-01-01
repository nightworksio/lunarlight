# @nightworksio/lunarlight-cassette

Recording HTTP exchanges to a file with the secrets scrubbed, and replaying
them. A test against a real service is slow and needs a credential; a
recording of one is neither, provided the credential never reaches the file.

It reads and writes the format of the Rust crate `lunarlight-cassette`, and the
shared vectors in `vectors/cassette` hold both to the same answers. It runs in
Node, in a browser and in a Cloudflare Worker. A browser hides `Set-Cookie` on
every `Response` it makes, so a replay in a page answers without the cookies
its cassette holds.

The format is version 1, described in `schemas/cassette.schema.json`. A file
of any other version is refused with a `ReadError` of kind `version`.

```ts
import { Cassette, Recorder, Replay, Scrub, Secret } from '@nightworksio/lunarlight-cassette';

// Recording: the code under test is handed `recorder.fetch`.
const recorder = new Recorder(fetch)
    .knows([Secret.named('API_TOKEN', process.env.API_TOKEN ?? '')])
    .scrubbing(new Scrub().replacing('Jane Doe', 'A. Customer'));
await client(recorder.fetch).listNotes();
writeFileSync('notes.cassette', recorder.cassette().toJson()); // throws Refused on a leak

// Replaying: no network, and no token.
const replay = new Replay(Cassette.fromJson(readFileSync('notes.cassette', 'utf8')));
await client(replay.fetch).listNotes();
replay.finish(); // throws Strayed where a request was not recorded, or a recording not asked for
```

- `Recorder` wraps a `fetch` and keeps what it sends and what comes back.
  `cassette()` scrubs that and hands it over, and refuses with a `Refused` of
  kind `leak` while a secret is still in it.
- `Scrub` says what is kept and what is replaced: the redactor's rules
  (`redacting`, the options of `@nightworksio/lunarlight-redact`), secrets the
  process knows (`knowing`), names to write otherwise (`replacing`), ids to
  renumber (`renumbering` with `Ids`), response headers to keep (`keeping`),
  headers named for a credential whose values a test keeps (`showing`) and
  the longest body (`atMost`). `scrubbed` also scrubs a cassette that was
  recorded elsewhere. A compressed body is left out whole, as the crate
  leaves one out.
- `Replay` is a `fetch` that answers from a cassette: each exchange once, in
  turn, or the last one again with `repeating()`, and only in the order they
  were recorded with `inOrder()`. With `straysAnswered()`, a request the
  cassette lacks is refused as always and `finish()` lets it pass, for a test
  of what the code does with that refusal; an exchange not asked for still
  fails it. `Matching` says which
  requests are the same: path templates, the query keys that count, the headers
  that are compared, or a test's own comparison of bodies. A path template is
  read as `lunarlight-http` reads one, and one it refuses is refused with a
  `TemplateError` of the same kind, such as `adjacent` for `/{a}{b}`. A marker in what was
  recorded stands for any text, and two JSON bodies are the same where they say
  the same.
- `Cassette.fromJson` and `toJson` read and write the file's text, byte for
  byte as every implementation writes it. Nothing here reads or writes a file.
- `Sent`, `Asked`, `Answered` and `Held` keep a URL, the headers and a body's
  bytes in private fields, read through `url`, `headers`, `body` and `bytes`.
  A log of one, JSON, `structuredClone` and the inspector told to show what is
  hidden show the method or the status, the URL without credentials, a header
  by its name and a body by its length. A response a replay answers with is
  logged by its status and the names of its headers. A response the recorder
  hands back is the wrapped `fetch`'s own, untouched, so its `url`,
  `redirected` and `type` stay true; it logs as that `fetch` logs it, header
  values included, as it would with no recorder in between.

## A secret in a URL

A URL is scrubbed as a header's value is, by the redactor: a key in its
query, a login before its host, and a secret in its path, where a webhook's
URL carries its token.

Slack's, Discord's and Telegram's are found by their shapes; a path of the
test's own is named by the segment's prefix with `segmentAfter` of
`@nightworksio/lunarlight-redact`, beside the shapes that ship. What is taken
reads `[REDACTED]`, which a replay takes for any text, so the request with the
secret in it still finds its exchange.

```ts
import { segmentAfter, shapes } from '@nightworksio/lunarlight-redact';

const scrub = new Scrub().redacting({
    shapes: [...shapes, segmentAfter('reset', '/password/reset/')],
});
```

What is taken out of a request's URL is a known secret of the whole recording:
the answer may echo it, as a reset token in a hidden field, a header may carry
it where no rule looks, and an answer before it may have handed the URL out,
as a mail API's answer holds the reset link.

It is taken out of every exchange's headers and bodies, escaped or not and in
each of redact's spellings, and the gate refuses the recording while it still
holds it in another way. A value shorter than `SHORTEST_FROM_URL` (8) characters is taken out
of the URL alone, as one that short is a word or a number of an answer as
often as it is the secret.

## The leak gate

Scrubbing looks for what it knows, and what it does not know stays. So a
recording is not handed over while the gate finds in it a secret the recorder
was told of, one the scrub knows, or a credential in a header or beside the
name of one.

The gate shares no code with what removes credentials, and reads a text as
JSON, URLs, XML, Base64, hexadecimal, quoted-printable and UTF-16 write one. A
secret that nobody named, in a place nothing tells of, is found by neither:
read a new recording before it is committed.

## Where it differs from the Rust crate

A request handed to `fetch` is plain text, where the Rust client's request
says which of it is a secret. So:

- The recorder knows a secret only where it is told of it with `knows`, or
  where a header that carries credentials holds one of 16 bytes or more. A
  token of a request that is not named is not looked for in the responses.
- A named marker, such as `[REDACTED:READER]`, matches any text in a replay,
  as an unnamed one does: no request says the name of what it carries.
- What a replay shows of a request it holds no answer to is its URL without
  what reads as a credential, as `withoutCredentials` of
  `@nightworksio/lunarlight-secret` finds it.

And `fetch` has rules of its own:

- `Headers` gives each name once, in small letters, with its values joined. A
  request whose headers are given as a list of pairs keeps them as they are.
- A response of a status that `Response` refuses (above 599) cannot be
  replayed, and one of 204, 205 or 304 has no body.
- A failure is recorded as the error's `kind` where it is one of the four
  the format names, `refused`, `unconnected`, `broken` or `timed_out`, as
  `timed_out` for a `TimeoutError`, and as `broken` otherwise. One whose
  `kind` is `unsendable`, a request no client sends, was never sent, and is
  not recorded. One that `fetch` does not make, for its URL or a header, is an
  `Unanswered` of the kind `unsendable`, whose words quote nothing of it. A
  replayed failure is an `Unanswered`, which is a `TypeError` as a failed
  `fetch` throws.
- The recorder waits for the whole of a response's body before it hands the
  response on, and leaves no body out for its length: the scrub's `atMost`
  does that.

Two JSON bodies with the same number written as `1` and as `1.0` are the same
here, and not to the Rust crate, which keeps the two apart.
