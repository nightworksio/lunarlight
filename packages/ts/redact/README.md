# @nightworksio/lunarlight-redact

Removes credentials from text, from JSON and from streams: by the key they
are under, by their shape, and by their known value. It answers as the Rust
crate `lunarlight-redact` does, and the shared vectors in `vectors/redact`
hold both to that. It runs in Node, in a browser and in a Cloudflare Worker.

```ts
import { Redactor } from '@nightworksio/lunarlight-redact';
import { Secret } from '@nightworksio/lunarlight-secret';

const redactor = new Redactor({ known: [Secret.named('database', env.DB_PASSWORD)] });
redactor.text('connecting with password=hunter2'); // 'connecting with password=[REDACTED]'

const report = new Map<string, number>();
redactor.value({ headers: { Authorization: 'Bearer abc' } }, report);

const stream = redactor.stream();
const out = [stream.push(chunk), stream.finish()];
```

A known value is a `Secret`, as the Rust crate and the other languages take
one, whose name is what a report calls it. Its value and name written out,
`{ value, name? }`, is one too. Anything else, such as a bare string, a
`Secret` not in a list, or an object whose `value` is no text, is refused as a
`RuleError` of kind `known`, which says where it stands and never what it
holds. A blank value is left out, as a credential that was never set.

Everything that ships is on unless it is replaced: the marker `[REDACTED]`,
the keys of the sets `credentials` and `private_content`, and the shapes in
`shapes`. Text is read as UTF-8, so a length or half a character means what it
means in Rust.

With `namedKnown: true`, a known value with a name is written as
`[REDACTED:NAME]`, so a log says which secret was withheld without showing it.
A name is shown where it is 1 to 64 ASCII letters, digits, `-`, `.` and `_`;
any other, or none, is written as the marker, and so is one marker for values
of different names.

A known value with a `replacement`, `{ value, name, replacement: '<host>' }`, is
written as that text and not as the marker. One that is shorter than
`shortestKnown` characters is not looked for, and is shown: `redactor.leftOut`
names each of them, and never a value.

With `references: { named: ['secret'] }`, a secret's name under one of those
keys (`secret = "API_TOKEN"`) is left, and so is a marker `[REDACTED:API_TOKEN]`
standing alone, a name being words of capitals and digits joined by `_`.

`handed` are values you show a person on purpose, a token or a signed link,
each left, matched exactly, where it stands alone, and
`redactor.handing(values)` is the same redactor handing those. A known value is
never left by a name, and what reaches past a value handed goes. Each is a
`Secret` or a text; anything else is refused as `known`.

A shape with a `checksum` fires only where what it finds starts with a value
that holds to it: `iban`, an IBAN by its country's length and mod 97, and
`bsn`, a Dutch BSN by the 11-test. Both ship among `shapes`, as `iban` and
`bsn`.

A secret in a URL's path is a shape too. Slack's, Discord's, Teams' and
Telegram's webhook and bot URLs ship, as `slack_webhook`, `discord_webhook`,
`teams_webhook` and `telegram_bot`, with `path_key`, a key after a segment
named `key` or `token`. `segmentAfter` names the segment after a prefix the caller knows the
place of, such as the token of a link that resets a password:

```ts
import { Redactor, segmentAfter, shapes } from '@nightworksio/lunarlight-redact';

const redactor = new Redactor({
    shapes: [...shapes, segmentAfter('reset', '/password/reset/')],
});
redactor.text('GET /password/reset/3f9ac2e1?email=a'); // 'GET /password/reset/[REDACTED]?email=a'
```

## What was taken

`taken()` answers what `text()` takes out: a `Secret` for the text each marker
stands for, in the order of the markers. A marker that was in the text already
is none of them. A secret found where it is written plainly, as in a URL's
path, is then known by its value where it is written otherwise.

```ts
import { Redactor } from '@nightworksio/lunarlight-redact';

const redactor = new Redactor();
const found = redactor.taken('GET /password/reset/3f9ac2e1?email=a'); // [Secret]
const everywhere = new Redactor({ known: found });
```

## What leaked

`scan()` tells the same without a part of it: a `Sighting` for each secret, with
the `rule` that found it and the `offset` and `line` it starts at, for a check
that refuses a recording or a log and is read by anyone.

```ts
import { Redactor } from '@nightworksio/lunarlight-redact';

new Redactor().scan('ok\npassword=hunter2'); // [{ rule: 'key:password', offset: 12, line: 2 }]
```

## Two places, one secret

With a `markerKey`, each marker is drawn from its value, `[REDACTED:~1f0c9ae2]`,
so two places that held one secret can be told to be the same:

```ts
import { Redactor } from '@nightworksio/lunarlight-redact';
import { Secret } from '@nightworksio/lunarlight-secret';

const markerKey = Secret.of(Array.from({ length: 2 }, () => crypto.randomUUID()).join(''));
const redactor = new Redactor({ markerKey });
```

It is an HMAC under the key, cut to 32 bits. Without the key no guess at a PIN
or a password can be tried against it. Whoever holds the key can try them, and
so can whoever has texts of their own redacted with it and reads what comes
out. The key is a `Secret` or a text, and one of fewer than 32 bytes, or of
any other shape, is refused as `marker_key`.

A key drawn for one process, as above, tells that process's places apart; a
secret the processes share tells those of them all. A private key of several
lines, a line too long to be read, and what is no text under a key in a value
are written as the marker.

## Values

`value()` takes what is JSON or becomes it, and gives back a new value. What
has a `toJSON` is read as what it returns, and, as `JSON.stringify` does, it
is told the name it is under: the field's name, the item's index, or `''` at
the top. Bytes become the marker, and so does what leads back to itself or is
more than 1 000 deep. A value that `JSON.stringify` would leave out, such as
`undefined`, is left as it is.

## Beside the redactor

```ts
import { Alike, Gate, Learned, reference, spellings } from '@nightworksio/lunarlight-redact';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

const token = Secret.named('TOKEN', minted);
const gate = new Gate([token]);
const checked = gate.redacted(redactor, line); // a `Checked`, or throws `Leak`

spellings(token); // as written and in Base64; escapes are read by the redactor

const learned = new Learned(8, { marker: '[REDACTED]' });
learned.keepUntil(token, expires);
learned.sent(SecretText.of('Bearer ').andSecret(token));
learned.redactor().text(line);

new Alike().difference(recorded, taken)?.pointers; // ['/body/id'], or nothing

holdsKey({ sets: ['credentials'] }, 'DB_PASSWORD'); // true: what is under it is to be removed

reference.isReference('SERVER_TOKEN'); // true: a name a redactor leaves as a reference
```

- `Gate` looks for the secrets it is given in a text as it is, and as JSON,
  URLs, forms, XML, Base64, hexadecimal, quoted-printable and UTF-16 write one,
  broken over lines or not, `MOST_LAYERS` (3) deep. It reads no other encoding,
  such as Base32. It shares no code with the redactor, so a fault in one is not hidden by the
  other. `check` and `redacted` hand back a `Checked` text, which nothing but a
  gate makes, or throw a `Leak` of kind `leak`, which says neither which secret
  nor where.
- `spellings` and `spellingsInEitherCase` write a secret in every `Spelling`,
  as it is and in Base64, each a `Secret` of its own to hand a redactor's
  `known`, under the secret's name. The case is changed for `A` to `Z` alone.
  A redactor reads each line with its escapes decoded by itself, as a URL
  (`%2f` or `%2F`), a form (`+`) and a JSON string (`\u00e9`, `\/`) write
  them, so a known value is removed whichever encoder wrote it.
- `Learned` holds values learned while the process runs: `keep` for good,
  `keepUntil` until `margin` (`Learned.MARGIN`, 600 seconds) past an expiry, and
  `sent` for `retained` (`Learned.RETAINED`, a day) after a text carried them,
  each with its lines. A secret that carries its expiry (`withExpires`), or
  whose value was learned with one, is held `margin` past it however often it
  is sent. By the host's clock, or the `Clock` given to `timed`, a value is let
  go once it can no longer be valid, and never before; after `forGood()` every
  value is held for good. Past
  `crowdedPast` (`Learned.MANY_VALUES`, 4 096) values, `crowded()` says how many once,
  and `many()` says that count, for a caller to warn as it nears it.
  A time past the last one the Rust crate's clock holds, the year 9999, is for
  good, and a clock that tells one lets nothing go. A margin or a time retained
  below none is a `RangeError`. `timed`, `margin`, `retained`, `crowdedPast` and `spelled` say how the
  values are held before there are any: once one is learned, or anything but
  `many()` is asked, each is a `TypeError`, as it would change what the values
  already held are let go by.
- `Alike` says whether a recorded JSON value holds what is taken again, holding
  a UUID, 32 hexadecimal digits and an RFC 3339 moment to their shapes, also in
  a string that holds JSON, and names the first `Difference` as JSON Pointers,
  each key the rules that ship would change written as `[REDACTED]`.
  An object's names are compared in the order of their bytes of UTF-8. A string
  holds a document only where the Rust crate reads one: no more than 127 deep,
  every number finite and no half of a pair of surrogates.
- `holdsKey` says whether a name alone says that what is under it is to be
  removed, by the same `keys` a redactor is made with, for a program that
  decides before it has a value: which field of a form is masked.
- `reference.isReference` says whether a text, or its UTF-8, is a name a
  redactor leaves under a key of `references`: words of capitals, each with
  digits after it or none, or of digits alone, joined by `_` and beginning
  with a capital, each word at most `reference.MOST_WORD_BYTES` (15) bytes, as
  the shortest Base32 secret that is kept is 16, and the name at most
  `reference.MOST_BYTES` (64), the longest name a marker shows. A program holds
  its own names of secrets to it.

## Patterns

A shape's pattern is read by an engine of this package's own, which reads each
byte once however the pattern is written. A pattern is refused, as a
`RuleError` of kind `pattern`, unless it keeps to what the Rust, PCRE and
JavaScript engines read alike:

- characters, which are matched as their UTF-8 bytes;
- `.` for any byte but a line break, and `^` and `$` for the start and the
  end of the text, with no count after them;
- the escapes `\d`, `\w` and `\s` in their ASCII sense, `\t`, `\n`, `\v`, `\f`,
  `\r`, `\xHH`, and a backslash before an ASCII sign to mean the sign;
- classes `[…]` and `[^…]` of ASCII characters, ranges and those escapes, with
  no `[` within and no `&&`, `--` or `~~`;
- groups `(…)` and `(?:…)`, of which the first that captures is what is
  removed, and `|` between alternatives;
- `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}`, each also with `?` after it.

Refused:

- flags such as `(?i)`, look-around, back-references and named groups;
- `\b`, `\D`, `\W`, `\S`, `\x{…}` and other escapes;
- a count of a count such as `a**`, and `{,n}`;
- POSIX classes, and characters past ASCII within a class;
- groups more than 100 deep;
- a pattern that makes more than 1 800 steps when its counts are written out,
  such as `(?:a{900}){3}`. A step is a byte or a class, an anchor, an
  alternative, and what a count or a group that captures adds.

## The wasm module

The Rust crate, built as `@nightworksio/lunarlight-wasm`, is the engine
wherever it can be loaded. Hand it over once, started:

```ts
import { requireWasm, useWasm } from '@nightworksio/lunarlight-redact';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used

// Or, where the package's own code must never answer in its place:
await requireWasm(import('@nightworksio/lunarlight-wasm'));
```

Every `Redactor`, `Gate` and `Alike` made after that, and every spelling asked
for, hands its work to the module, with the same options, answers and errors.
The gate the module holds is the crate's, which shares no code with its
redactor either, and the `Checked` text is made here either way. `Learned`
makes its redactors and gates with whichever is in use.

The package's own code spells a value that holds half of a pair of surrogates,
which the module reads as U+FFFD. `Alike` compares values the module cannot be
handed as JSON with its own code: one that holds `undefined`, a number that is
not finite, an object that is no plain one or a list with a hole, half of a
pair of surrogates, or lists and objects more than 127 deep.

A module that is missing, not started, built without redact, or of another
version than this package (as its `versions()` says) is refused, and the
package's own code answers: `whyNot()` says which of those it was, in words for
a log, so a version that slipped is seen. The call made last decides,
whichever settles first, and a redactor, a gate or an `Alike` keeps the engine
it was made with.

A module that breaks off where it panicked is asked nothing more: that call and
every later one throws an error of the kind `fault`, until a module started
anew is handed over, and `whyNot()` says so.

`requireWasm(module)`, or `useWasm(module, { required: true })`, requires the
module from then on, for as long as the package is loaded. A module that is
refused rejects with a `ModuleRequired`, whose `kind` is `module_required`, and
so does everything made or asked for that finds no module in use.

What the module cannot be handed, a value to spell with half of a pair of
surrogates or one to compare that is no JSON, is then a `TypeError`. What was
made before keeps its engine, so require the module before the first redactor
is made.

What JavaScript means beyond JSON is settled once, before either engine is
asked, so the module and the package's own code are handed the same JSON:

- a `toJSON` is asked once, with the name it is under, and what it answers is
  what is redacted and what a key's rule judges;
- bytes and what leads back to itself become the marker;
- what JSON cannot write, such as `undefined`, `NaN` or a `bigint`, stays what
  it is unless it is under a key.

An object reached twice is redacted, and counted, each time. A report lists
its rules in the order of their names, by their bytes, and `longestLine` is a
whole number of bytes that fits in 32 bits: what is given is read as `>>> 0`
reads it, and one below zero is a `RangeError`, as PHP refuses it.

A value is read `MOST_DEPTH` (256) lists and objects deep, as in every
language: a list or an object further down becomes the marker whole and counts
as `overlong`, and what is under a key goes by the key first.

No more than `MOST_VALUES` (1 000 000) values of one value are read, an object
held in many places counted in each, and one that holds more is refused with
`TooMany`, of kind `too_many`, leaving the report as it was. What a key
removes is not read and does not count.

The two differ in one thing: the module refuses known values, or the secrets
of a gate, too many or too long to be looked for at once, as a `RuleError` of
kind `known`. The package's own code has no such bound, and runs out of memory
first.
