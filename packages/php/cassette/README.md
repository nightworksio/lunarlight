# nightworksio/lunarlight-cassette

Recording HTTP exchanges to a file with the secrets scrubbed, and replaying
them. A test against a real service is slow and needs a credential; a
recording of one is neither, provided the credential never reaches the
file. It reads and writes the format of the Rust crate
`lunarlight-cassette`, and the shared vectors in `vectors/cassette` hold
both to the same answers. PHP 8.4, with the `problem`, `redact` and
`secret` packages.

The format is version 1, described in `schemas/cassette.schema.json`. A
file of any other version is refused with a `ReadError`.

```php
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Recorder;
use Lunarlight\Cassette\Replay;
use Lunarlight\Secret\Secret;

// Recording: the code under test sends through the recorder.
$recorder = new Recorder($http)->knows(Secret::named('API_TOKEN', getenv('API_TOKEN') ?: ''));
$client = new NotesClient($recorder);
$client->list();
file_put_contents('notes.cassette', $recorder->cassette()->toJson()); // throws Refused on a leak

// Replaying: no network, and no token.
$replay = new Replay(Cassette::fromJson(file_get_contents('notes.cassette')));
new NotesClient($replay)->list();
$replay->finish(); // throws Strayed where a request was not recorded, or a recording not asked for
```

- `Http` is what sends a `Sent` and hands back the http package's
  `Response`. The recorder sends through one and a replay is one, and a
  client of the code under test is put in front of it with a few lines.
- `Recorder` keeps what it sends and what comes back. `cassette()` scrubs
  that and hands it over, and refuses with a `Refused` while a secret is
  still in it.
- `Scrub` says what is kept and what is replaced: the redactor's rules
  (`redacting`), secrets the process knows (`knowing`), names to write
  otherwise (`replacing`), ids to renumber (`renumbering` with `Ids`),
  response headers to keep (`keeping`) and the longest body (`atMost`).
- `Replay` answers from a cassette: each exchange once, in turn, or the
  last one again with `repeating()`, and only in the order they were
  recorded with `inOrder()`. `Matching` says which requests are
  the same. A marker in what was recorded stands for any text, and two JSON
  bodies are the same where they say the same. `Matching::path` takes a
  path template, `/notes/{id}`, whose parameters each stand for a
  character or more within one segment, and refuses what is no template as
  `NotATemplate`.
- `Psr18\Client` and `Symfony\Client` put a PSR-18 client and Symfony's
  `HttpClientInterface` in front of an `Http`, so code written against
  either is answered from a cassette, or recorded. Each needs the library
  it is for, `psr/http-client` with a PSR-7 implementation or
  `symfony/http-client`, which Composer suggests and does not install.
  Nothing that answers is PSR-18's `NetworkExceptionInterface` or Symfony's
  `TransportException`, as `Unreachable`, with how far the request got, as
  `nightworksio/lunarlight-http`'s `Unanswered` says it.
- `Cassette::fromJson` and `toJson` read and write the file's text, read within
  `Limits`, 16 MiB unless the caller sets its own.
  Nothing here reads or writes a file.
- A request, a response and a body hold their URL, headers and bytes where
  no dump, `var_export` or cast to an array shows them, and are read
  through their methods.

## The leak gate

Scrubbing looks for what it knows, and what it does not know stays. So a
recording is not handed over while the gate finds in it a secret the
recorder was told of, one the scrub knows, or a credential in a header or
beside the name of one. A secret that nobody named, in a place nothing
tells of, is found by neither: read a new recording before it is committed.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
