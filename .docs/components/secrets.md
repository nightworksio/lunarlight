---
goal: Keep secrets secret
---

# Secrets and redaction

Credentials that cannot reach a log, and the scrubbing of text that may
hold one anyway.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`secret`](#secret) | a value that prints as its name, never its value | yes | yes | yes |
| [`withheld`](#withheld) | credentials taken out of another system's words | yes | | |
| [`settings`](#settings) | an application's settings read once into its own type | yes | | |
| [`redact`](#redact) | credentials taken out of text, JSON and streams | yes | yes | yes |
| [`shown`](#shown) | text from elsewhere, written so a terminal shows what it is | yes | yes | yes |
| [`prompt`](#prompt) | questions asked at a terminal, and a secret typed with its echo off | yes | | |

## `secret`

A credential held in a type whose `Debug`, `Display` and `Serialize`
write `[REDACTED]`, or `[REDACTED:NAME]` where it has a name. Its memory
is zeroed when it is dropped, and its value leaves only through
`expose`.

<!-- from: crates/lunarlight-secret/src/lib.rs -->

```rust
use lunarlight_secret::{EnvSecrets, Secret, Secrets};
use lunarlight_testkit::answered;

let token: Secret<String> = Secret::named("API_TOKEN", "not-a-real-token");
assert_eq!(format!("{token:?}"), "[REDACTED:API_TOKEN]");
assert_eq!(format!("sent with {token}"), "sent with [REDACTED:API_TOKEN]");
assert_eq!(serde_json::to_string(&token)?, r#""[REDACTED:API_TOKEN]""#);
assert_eq!(token.expose(), "not-a-real-token");

// A component asks the port for a secret by its name.
let vars = [("API_TOKEN".to_owned(), "from-the-environment".to_owned())];
let secrets = EnvSecrets::from_vars(vars);
let read = answered(secrets.get("API_TOKEN"))??;
assert_eq!(read.name(), Some("API_TOKEN"));
assert_eq!(read.expose(), "from-the-environment");
```

In PHP, `json_encode` and a string cast write the redaction too:

<!-- from: bindings/php/tests/SecretClassesTest.php -->

```php
$secret = Secret::named('API_TOKEN', self::VALUE);
self::assertSame('API_TOKEN', $secret->name);
self::assertSame(self::VALUE, $secret->expose());
self::assertSame('[REDACTED:API_TOKEN]', $secret->redacted());
self::assertSame('[REDACTED:API_TOKEN]', (string) $secret);
self::assertSame('"[REDACTED:API_TOKEN]"', json_encode($secret));
```

<!-- from: packages/ts/secret/test/secret.test.ts -->

```ts
const secret = Secret.named('API_TOKEN', VALUE);
expect(secret.name).toBe('API_TOKEN');
expect(secret.expose()).toBe(VALUE);
expect([secret.redacted(), String(secret), JSON.stringify(secret)]).toEqual([
    '[REDACTED:API_TOKEN]',
    '[REDACTED:API_TOKEN]',
    '"[REDACTED:API_TOKEN]"',
]);
```

A key is bound, where it is read, to the hosts of the service it is
for. A request that would take it anywhere else is refused, so a
configuration that keeps the key's name and writes another URL sends
the key nowhere:

<!-- from: crates/lunarlight-secret/src/lib.rs -->

```rust
use lunarlight_secret::{MisdirectedKind, Secret};

let key: Secret<String> = Secret::named("API_KEY", "not-a-real-key");
let key = key.only_to(["api.example"])?;
assert_eq!(key.misdirected(Some("api.example"), true), None);
let refused = key.misdirected(Some("api.evil.example"), true).expect("another host");
assert_eq!(refused.reason(), MisdirectedKind::Unlisted);
assert_eq!(
    refused.to_string(),
    "a secret bound to hosts goes to no other, and api.evil.example is not one of them, \
     in the secret API_KEY"
);
```

The binding is held by the types a secret reaches a request through: a
`Credential`, a header's `SecretText`, a URL, and a body sealed from a
`SecretText`. A client refuses a request to another host before it
sends, and `egress` refuses a redirect that leads off the hosts. It
refuses a connection too, so an application that opens its own socket
is told no before it does.

`expose` hands over the bytes, which carry no binding: a value written
into a request by hand is held to no host.

What is here:

- `Secret<T>`, one value, and `SecretText`, a text with secrets in it,
  such as a URL with a token in its query.
- `SecretText::without_credentials`, a URL as a log shows it: no secret,
  no login and no query, though a caller gave them as plain text.
- `Secret::only_to` and `Bound`, the hosts a secret may be sent to, and
  `Misdirected`, the refusal that names the secret and the host.
- `Secrets`, the port a component asks for a secret by name, and
  `EnvSecrets`, over the environment and the files it names.
- `Secret::matches` and `same`, comparisons whose time follows the
  length presented alone: not where the two differ, nor the held length.
- `Secret::with_expires` and `expired_at`, for a token issued for a time.
- `withheld`, which takes credentials out of a service's own words
  quoted in an error.

A `SecretError` is one of the four ways a secret is not read: it is
missing, two sources clash, it is unreadable, or its store is
unavailable. See the
[crate README](../../crates/lunarlight-secret/README.md),
[the spec](../spec/l0.md) and [`vectors/secret`](../../vectors/secret).

## `withheld`

An error that quotes a driver or a service can quote a credential with
it. `withheld` reads another system's words and takes each credential out:

<!-- from: crates/lunarlight-withheld/src/lib.rs -->

```rust
use lunarlight_withheld::{Quoted, withheld};

let said = "upstream https://ana:not-a-real-one@indexer.example/api refused";
let shown = "upstream https://[REDACTED]@indexer.example/api refused";
assert_eq!(withheld(said), shown);
// An error holds the words in a type only withholding makes.
assert_eq!(Quoted::new(said).as_str(), shown);
```

The TypeScript package and the PHP class of `secret` hold the same rules.
See the [crate README](../../crates/lunarlight-withheld/README.md) and
[the spec](../spec/l0.md).

## `settings`

An application reads its settings once at its start, into a type it wrote,
through the `Secrets` port it hands over. Every one that is missing or wrong
is told at once, by its name and never by its value. A credential is a
`Secret` in the type, and a default is written where it is read:

<!-- from: crates/lunarlight-settings/src/lib.rs -->

```rust
use std::net::SocketAddr;

use lunarlight_secret::{EnvSecrets, Secret, Secrets};
use lunarlight_settings::{Error, Reader};
use lunarlight_testkit::answered;

struct Config {
    listen: SocketAddr,
    database: Secret<String>,
    workers: u8,
    region: Option<String>,
}

impl Config {
    async fn read(secrets: &impl Secrets) -> Result<Self, Error> {
        let mut from = Reader::new(secrets);
        let listen = from.needed("LISTEN").await;
        let database = from.needed("DATABASE_URL").await;
        let workers = from.or("WORKERS", 4).await;
        let region = from.optional("REGION").await;
        from.finish(|| {
            Ok(Self {
                listen: listen?,
                database: database?,
                workers: workers?,
                region: region?,
            })
        })
    }
}

let set = |vars: &[(&str, &str)]| {
    EnvSecrets::from_vars(vars.iter().map(|(name, value)| ((*name).into(), (*value).into())))
};
let given = set(&[("LISTEN", "127.0.0.1:8080"), ("DATABASE_URL", "postgres://app@db")]);
let config = answered(Config::read(&given))??;
assert_eq!((config.listen.port(), config.workers), (8080, 4));
assert_eq!(config.region, None);
assert_eq!(config.database.to_string(), "[REDACTED:DATABASE_URL]");

let refused = answered(Config::read(&set(&[("LISTEN", "8080"), ("WORKERS", "many")])))?;
assert_eq!(
    refused.err().map(|error| error.to_string()).as_deref(),
    Some(
        "3 settings cannot be used: \
         LISTEN is not an address and a port, such as 127.0.0.1:8080; \
         DATABASE_URL is missing; \
         WORKERS is not a whole number from 0 to 255"
    )
);
```

Told the names that are set, the reader names the one that was most likely
meant for a missing setting, and finds a misspelt one that has a default. See
the [crate README](../../crates/lunarlight-settings/README.md),
[the spec](../spec/l1.md) and [`vectors/settings`](../../vectors/settings).

## `redact`

One engine with three kinds of rule, used together:

- **by key**: what is under `authorization` or `client_secret`, in JSON,
  and in text as settings, queries, forms and logs write it;
- **by shape**: text only a credential is written as, such as a JWT, a
  provider's key, a private key, or an IBAN whose checksum holds;
- **by value**: the exact secrets this process holds, each written as
  `[REDACTED:NAME]` where `named_known` is on.

<!-- from: crates/lunarlight-redact/src/lib.rs -->

```rust
use lunarlight_redact::Redactor;
use lunarlight_secret::Secret;
use serde_json::json;

let redactor = Redactor::builder()
    .known(vec![Secret::named("DATABASE_PASSWORD", "hunter2")])
    .named_known(true)
    .build()?;

// By value, under the name it was learned by, and by key.
let line = redactor.text("login failed for hunter2");
assert_eq!(line, "login failed for [REDACTED:DATABASE_PASSWORD]");
let line = redactor.text("GET /export?api_key=k-7f3a&page=2");
assert_eq!(line, "GET /export?api_key=[REDACTED]&page=2");

let mut value = json!({ "user": "ada", "client_secret": "anything at all" });
redactor.value(&mut value)?;
assert_eq!(value, json!({ "user": "ada", "client_secret": "[REDACTED]" }));

// A stream answers as `text` does, wherever its input is cut.
let mut stream = redactor.stream();
let mut written = stream.push(b"login failed for hun");
written.extend(stream.push(b"ter2\n"));
written.extend(stream.finish());
assert_eq!(written, b"login failed for [REDACTED:DATABASE_PASSWORD]\n");
```

In PHP the rules are a `Rules`, and a `Report` counts what fired:

<!-- from: bindings/php/tests/RedactAnswersTest.php -->

```php
$report = new Report();
$redactor = new Redactor(new Rules(marker: '<gone>', known: ['DOOR' => self::KNOWN]));

self::assertSame('say <gone> twice: <gone>', $redactor->text('say opensesame twice: opensesame', $report));
self::assertCount(2, $report);
self::assertSame(['known:DOOR' => 2], $report->toArray());
```

In TypeScript every rule that ships is on unless the options replace it:

<!-- from: packages/ts/redact/test/redactor.test.ts -->

```ts
const text = joined('Authorization: Bearer ab<>c, db://u:p@h');
expect(standard.text(text)).toBe('Authorization: [REDACTED] db://[REDACTED]@h');
```

<!-- from: packages/ts/redact/test/redactor.test.ts -->

```ts
const only = new Redactor({
    marker: '<gone>',
    keys: { named: ['pin'] },
    shapes: [{ name: 'ours', pattern: 'db' }],
    known: known('Bearer'),
});
expect(only.text(text)).toBe('Authorization: <gone> abc, <gone>://u:p@h');
expect(cleaned(only, { pin: 1, token: 2 })).toEqual({ pin: '<gone>', token: 2 });
```

A known value is a `Secret`, as in Rust, or its value and name written out
as `{ value, name? }`. A value handed and the `markerKey` are a `Secret` or a
text. Anything else is refused as a `RuleError`, of kind `known` or
`marker_key`, never looked for as nothing:

<!-- from: packages/ts/redact/test/redactor.test.ts -->

```ts
const redactor = new Redactor({ known: [Secret.named('DB', 'hunter2')], namedKnown: true });
expect(redactor.text('login failed for hunter2')).toBe('login failed for [REDACTED:DB]');
```

Four promises hold for every rule:

- the rules read the text as it arrived, and overlapping matches become
  one marker;
- redacting twice is redacting once;
- a `Stream` answers as `text` does, wherever its input was cut;
- twice the text is twice the work, whatever is in it.

With a `MarkerKey`, each marker is drawn from its value,
`[REDACTED:~1f0c9ae2]`, so a reader of a log sees that two places held one
secret. It is an HMAC cut to 32 bits: without the key, no guess at a PIN or
a password can be tried against it. Whoever holds the key can try them, and
so can whoever has texts of their own redacted with it.

`scan` says what leaked without showing it: for each secret, the rule that
found it and the byte and line it starts at.

Beside the redactor:

- `Gate` checks a text once more for the secrets you hold, before it is
  written, and hands back a `Checked` text, or a `Leak`.
- `Learned` holds values learned while the process runs, such as a token
  minted at run time, until they can no longer be valid.
- `Alike` says whether a recorded body matches a new one, where a
  service makes some values afresh on every run.

Limits and errors: a value deeper than `MOST_DEPTH` or with more than
`MOST_VALUES` values is refused as `TooMany`, and a rule that cannot be
kept as a `RuleError`. The
[crate README](../../crates/lunarlight-redact/README.md) lists what it
leaves and what it takes on purpose. See
[the spec](../spec/l2.md) and [`vectors/redact`](../../vectors/redact).

For PHP, `nightworksio/lunarlight` carries a Monolog processor and a
Laravel provider that redact every log record:
[packages/php/lunarlight](../../packages/php/lunarlight/README.md).

## `shown`

A name, a path or a command's output, written so that a line break, an
escape sequence or a right-to-left override in it shows as its escape and
does nothing to the terminal.

Bytes that are no text are shown as `\xff` is, by `ShownBytes`;
`shown_within` cuts a value to a number of columns, and `wrapped` breaks
text into lines of a width, both as a terminal counts columns. `Cut` cuts a
value in the middle, and `wrapped_whole` breaks no word.

<!-- from: crates/lunarlight-shown/src/lib.rs -->

```rust
use lunarlight_shown::Shown;

let name = "invoice\u{202e}fdp.exe\n\u{1b}[2J";
assert_eq!(Shown(name).to_string(), r"invoice\u{202e}fdp.exe\n\u{1b}[2J");
```

<!-- from: bindings/php/tests/ShownClassesTest.php -->

```php
self::assertSame(
    'a\nb\r\nc\td\u{0}e\u{1b}[31mf\u{7f}g\u{85}h\u{202e}i',
    Shown::value("a\nb\r\nc\td\0e\u{1b}[31mf\u{7f}g\u{85}h\u{202e}i"),
);
```

<!-- from: packages/ts/shown/test/shown.test.ts -->

```ts
expect(shown('user\u202enimda zero\u200bwidth bom\ufeff tag\u{e0041} joined\u200d')).toBe(
    String.raw`user\u{202e}nimda zero\u{200b}width bom\u{feff} tag\u{e0041} joined\u{200d}`,
);
```

`ShownLines` keeps a text's own line breaks and escapes what is in each
line. `is_format` and `is_invisible` are the one list of characters that
show as nothing, and `is_default_ignorable` is Unicode's own of what a reader
may pass over. See the [crate README](../../crates/lunarlight-shown/README.md),
[the spec](../spec/l0.md) and [`vectors/shown`](../../vectors/shown).

## `prompt`

A text, one the caller checks, a yes or a no, a choice and a secret,
asked on the standard error and answered on the standard input. A secret
is typed with the terminal's echo off, set back once it is read, and comes
back as a `Secret`:

<!-- from: crates/lunarlight-prompt/src/lib.rs -->

```rust
let answers = &b"notes\n\n80a\n8080\nyes\n\nhunter2\n"[..];
let mut written = Vec::new();
let mut prompt = Prompt::new(answers, &mut written).secrets_piped();
assert_eq!(prompt.ask("Name")?, "notes");
assert_eq!(prompt.ask_or("Region", "eu")?, "eu");
let port = prompt.ask_checked("Port", Some("80"), |typed| typed.parse::<u16>())?;
assert_eq!(port, 8080);
assert!(prompt.confirm("Deploy now?", Some(false))?);
assert_eq!(prompt.choose("Plan", &["free", "team"], Some(1))?, 1);
let token = prompt.secret("Token")?;
assert_eq!(token.expose(), "hunter2");
```

Where the standard input is no terminal, each question reads a line of
it, and a secret is refused unless `secrets_piped` says it may be read so.
See the [crate README](../../crates/lunarlight-prompt/README.md) and
[the spec](../spec/l3.md#l3-lunarlight-prompt-rust-only).
