# @nightworksio/lunarlight-http

HTTP read as the Rust crate `lunarlight-http` reads it: an HTTP date, the
wait a `Retry-After` asks for, a structured field's dictionary, a host name,
a base a credential may be sent below, and a reference resolved against a
base. No other package, and nothing of Node's: it runs in a Worker as it
does in Node.

```ts
import {
    Base,
    HostName,
    dictionary,
    httpDate,
    resolve,
    retryAfter,
} from '@nightworksio/lunarlight-http';

httpDate('Sun, 06 Nov 1994 08:49:37 GMT'); // 784111777, the seconds since 1970

retryAfter([['Retry-After', '120']]); // 120
retryAfter([
    ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'],
    ['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT'],
]); // 120

dictionary('sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:').get('sha-256');
// { bare: { kind: 'bytes', value: Uint8Array(32) }, parameters: Map(0) }

HostName.of('API.Example.').folded(); // 'api.example'
Base.of('https://git.example/api/v4').holds('https://git.example/api/v4/projects'); // true
resolve('http://a/b/c/d;p?q', '../g'); // 'http://a/b/g'
```

- `httpDate` reads the form every sender writes (RFC 9110, section 5.6.7),
  with what RFC 5322 also allows of it: a zone written as `+0000` or by an
  obsolete name, seconds left out, a comment after the zone. The two obsolete
  forms of HTTP are not read. The weekday has to be one, but is not held
  against the date: services copy examples that name the wrong one.
- `retryAfter` is the wait in seconds: decimal digits, with a fraction where a
  service writes one, or the time from the response's `Date` to the date it
  names. No sign, exponent or word is read as a number. `header` is the first
  value of a header, its name in any case.
- `HttpResponse` is what a request came to, as the caller's client received
  it: the status, the headers in order, and the body, or `null` where it was
  longer than the client reads. `headerOf`, `retryAfterOf` and `succeeded`
  read one.
- `dictionary` reads a field as an RFC 9651 dictionary: each member an item
  or an inner list, with its parameters, in the order its key was first
  written. A text that is not wholly a dictionary is refused whole, a
  `StructuredError` with the byte where reading stopped. It never quotes the
  field.

- `HostName.of` takes a host name as RFC 1123 writes one, in ASCII, and
  refuses any other with a `HostNameError` naming the first fault and the
  byte it is at. A last label that is a number is refused, as a URL parser
  would read it as an address. The name is kept as written and compared in
  lower case without its root's dot.
- `Base.of` takes a URL a credential may be sent below: `https`, or plain
  `http` where the `Plain` given allows it, with a host and no login, query
  or fragment; `Base.endpoint` also takes a query. It is read byte by byte
  from the text and kept as written, and `holds` says whether a URL is below
  it. `originOf` writes any `http` or `https` URL's origin as a browser
  compares it. A `BaseError` names the fault and never the text.
- `split` parts a text as RFC 3986 does, and `resolve` resolves a reference
  against a base strictly as its section 5.2 says, decoding nothing.

A URL to be read and written as a browser does is the platform's `URL`, which
every runtime this runs in has; nothing here stands in for it.

The answers are those of `vectors/http/date/`, `retry-after/`,
`structured/dictionary/`, `host/` and `resolve/`. The rest of the crate, its
requests, its other fields and its port for a client, is Rust's alone.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
