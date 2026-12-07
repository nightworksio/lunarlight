# nightworksio/lunarlight-http

What a response says, read as the Rust crate `lunarlight-http` reads it: an
HTTP date, the wait a `Retry-After` asks for, and a structured field's
dictionary. PHP 8.4, and no other package.

```php
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\Structured;

HttpDate::seconds('Sun, 06 Nov 1994 08:49:37 GMT'); // 784111777, the seconds since 1970

Headers::retryAfter([['Retry-After', '120']]); // 120.0
Headers::retryAfter([
    ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'],
    ['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT'],
]); // 120.0

Structured::dictionary('sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:')['sha-256'];
// an Item, whose bare item is the 32 bytes of kind `bytes`
```

- `HttpDate::seconds` reads the form every sender writes (RFC 9110, section
  5.6.7), with what RFC 5322 also allows of it: a zone written as `+0000` or
  by an obsolete name, seconds left out, a comment after the zone. The two
  obsolete forms of HTTP are not read. The weekday has to be one, but is not
  held against the date: services copy examples that name the wrong one.
- `Headers::retryAfter` is the wait in seconds: decimal digits, with a
  fraction where a service writes one, or the time from the response's
  `Date` to the date it names. No sign, exponent or word is read as a
  number. `Headers::first` is the first value of a header, its name in any
  case.
- `Response` is what a request came to, as the caller's client received it:
  the status, the headers in order, and the body, or null where it was
  longer than the client reads. A package that asks a service takes it
  back, and a dump shows the body by its length alone.
- `Structured::dictionary` reads a field as an RFC 9651 dictionary: each
  member an `Item` or an `InnerList`, with its parameters, in the order its
  key was first written. A text that is not wholly a dictionary is refused
  whole, a `StructuredError` with the byte where reading stopped. It never
  quotes the field, and a `Bare` item is dumped by its kind alone.

The answers are those of `vectors/http/date/`, `retry-after/` and
`structured/dictionary/`. The rest of the crate, its requests, its other
fields and its port for a client, is Rust's alone.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
