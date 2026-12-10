# nightworksio/lunarlight-redact

Removes credentials from text, from JSON and from streams: by the key they
are under, by their shape, and by their known value. It answers as the Rust
crate `lunarlight-redact` does, and the shared vectors in `vectors/redact`
hold both to that. PHP 8.4, `nightworksio/lunarlight-bytes`, the helpers
the Lunarlight packages share, and `nightworksio/lunarlight-secret`.

```php
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;

$redactor = new Redactor(known: ['database' => getenv('DB_PASSWORD') ?: '']);
$redactor->text('connecting with password=hunter2'); // 'connecting with password=[REDACTED]'

$report = new Report();
$redactor->value(['headers' => ['Authorization' => 'Bearer abc']], $report);

$stream = $redactor->stream();
$out = $stream->push($chunk) . $stream->finish();
```

Everything that ships is on unless it is replaced: the marker `[REDACTED]`,
the keys of `Keys::credentials()` and `Keys::privateContent()`, and the
shapes of `Shape::standard()`. Only the known values start empty, since
they are the caller's.

- `Keys` are the keys whose value is removed whatever it contains, compared
  without regard to case or to `_`, `-` and spaces.
- A `Shape` is a pattern only a credential is written as. It keeps to what
  the Rust, PCRE and JavaScript engines read alike, and is refused as an
  `InvalidRule` where it does not. With a `Checksum`, it fires only where
  what it finds starts with a value that holds to it: `Checksum::Iban`, an
  IBAN by its country's length and mod 97, and `Checksum::Bsn`, a Dutch BSN
  by the 11-test. Both ship among the standard shapes, as `iban` and `bsn`.
- A `Stream` redacts text that arrives in pieces, and answers as `text`
  does wherever the text is cut. A line longer than the longest it reads
  whole comes out as one marker.
- A `Report` says which rule fired and how often, and has nowhere to put a
  value.
- Nothing shows the known values: dumping or serialising a redactor answers
  without them, or not at all.
- A value is read 256 lists and objects deep, and what is deeper comes out
  as one marker. One of more than `Redactor::MOST_VALUES` values, a million,
  is refused with `TooMany`: an array held in many places is read in each of
  them, which is more reading than its size says.

A known value may also be a `Lunarlight\Secret\Secret` of
`nightworksio/lunarlight-secret`, which a report names by its own name, so
that one name may have several values.

## Beside the redactor

```php
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Spelling;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;

$token = Secret::named('TOKEN', $minted);
$checked = new Gate($token)->redacted($redactor, $line); // a Checked, or throws Leak

Spelling::spellings($token); // as written, for a URL, a form, a JSON string and Base64

$learned = new Learned(shortest: 8)->timed($clock);
$learned->keepUntil($token, $expires);
$learned->sent(SecretText::of('Bearer ')->thenSecret($token));
$learned->redactor()->text($line);

new Alike()->difference($recorded, $taken)?->pointers; // ['/body/id'], or null
```

- `Gate` looks for the secrets it is given in a text as it is, and as JSON,
  URLs, forms, XML, Base64 and hexadecimal write one, `Gate::MOST_LAYERS` (3)
  deep. It shares no code with the redactor, so a fault in one is not hidden
  by the other. `check` and `redacted` hand back a `Checked` text, which
  nothing but a gate makes, or throw a `Leak`, which says neither which
  secret nor where.
- `Spelling::spellings` and `Spelling::spellingsInEitherCase` write a secret
  in every `Spelling`, each a value of its own to hand a redactor, under the
  secret's name. The case is changed for `A` to `Z` alone.
- `Learned` holds values learned while the process runs, for a redactor of the
  rules it is made with: `keep` for good, `keepUntil` until `margin`
  (`Learned::MARGIN`, 600 seconds) past an expiry, and `sent` for `retained`
  (`Learned::RETAINED`, a day) after a text carried them, each with its
  lines. Through a `Lunarlight\Clock\Clock` of `nightworksio/lunarlight-clock`,
  which a PSR-20 clock can be, a value is let go once it can no longer be
  valid, and never before; without one every value is held for good. Past `crowdedPast` (`Learned::CROWDED`, 4 096) values,
  `crowded()` says how many once. A time past the last one the Rust crate's
  clock holds, the year 9999, is for good.
- `Alike` says whether a recorded JSON value, as `json_decode` answers it,
  holds what is taken again, holding a UUID, 32 hexadecimal digits and an RFC
  3339 moment to their shapes, also in a string that holds JSON, and names the
  first `Difference` as JSON Pointers. A string holds a document only where the
  Rust crate reads one: no more than 127 deep, and every number finite.

## With `ext-lunarlight`

The extension is the Rust engine compiled, and is only faster. Where it is
loaded and says it is of this package's version, the same classes hand
their work to it, and they answer as they do without it: nothing in the
code that uses them changes, and the vectors are run both ways. A redactor
whose marker, known value or known value's name is not UTF-8 is answered by
the code here, because the engine's rules are text, and so is one whose
values of one name are apart, with a value of another name or of none between
them, because the extension takes the values of each name together. The
gate, the spellings and the matching by shape hand their work over too, but
for a secret or a value that is not UTF-8, and values `Alike` compares that
are no JSON the engine reads: a number that is not finite, an object that is
no `stdClass`, or lists and objects more than 128 deep. The proof that a text
was checked, `Checked`, is made here either way.

## Monolog and Laravel

Both are optional, and neither is required by this package.
`Monolog\RedactingProcessor` removes credentials from every record of a
logger. `Laravel\RedactServiceProvider` redacts every log channel of
`config/logging.php`; it is not discovered, so requiring the package does
not change a log.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
