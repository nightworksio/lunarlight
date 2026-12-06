# nightworksio/lunarlight-redact

Removes credentials from text, from JSON and from streams: by the key they
are under, by their shape, and by their known value. It answers as the Rust
crate `lunarlight-redact` does, and the shared vectors in `vectors/redact`
hold both to that. PHP 8.4, and no other package.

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
  `InvalidRule` where it does not.
- A `Stream` redacts text that arrives in pieces, and answers as `text`
  does wherever the text is cut. A line longer than the longest it reads
  whole comes out as one marker.
- A `Report` says which rule fired and how often, and has nowhere to put a
  value.
- Nothing shows the known values: dumping or serialising a redactor answers
  without them, or not at all.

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
