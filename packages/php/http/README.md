# nightworksio/lunarlight-http

HTTP read as the Rust crate `lunarlight-http` reads it: an HTTP date, the
wait a `Retry-After` asks for, whether a response refuses for a rate limit
and for how long, a structured field's dictionary, a host name, a base a
credential may be sent below, a reference resolved against a base, the
links a response points onward with and an RFC 3339 timestamp; a
conversation with a service held as values, which sends nothing itself; and
a URL read and written as the WHATWG parser does. PHP 8.4,
`nightworksio/lunarlight-secret`, `nightworksio/lunarlight-bytes` and
`nightworksio/lunarlight-clock`; ext-intl where a URL's host is beyond ASCII.

```php
use Lunarlight\Http\Base;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HostName;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Reference;
use Lunarlight\Http\Response;
use Lunarlight\Http\Structured;
use Lunarlight\Http\Timestamp;
use Lunarlight\Http\Url;

HttpDate::seconds('Sun, 06 Nov 1994 08:49:37 GMT'); // 784111777, the seconds since 1970

Headers::retryAfter([['Retry-After', '120']]); // 120.0
Headers::retryAfter([
    ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'],
    ['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT'],
]); // 120.0

$refused = new Response(403, [['X-RateLimit-Remaining', '0'], ['X-RateLimit-Reset-After', '30']], '');
$refused->rateLimited(); // true
$refused->rateLimitWait(); // 30.0

Structured::dictionary('sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:')['sha-256'];
// an Item, whose bare item is the 32 bytes of kind `bytes`

HostName::of('API.Example.')->folded(); // 'api.example'
HostName::specialUseOf('printer.local'); // 'local'
Base::new('https://git.example/api/v4', Plain::Refused)->holds('https://git.example/api/v4/projects'); // true
Reference::resolve('http://a/b/c/d;p?q', '../g'); // 'http://a/b/g'
Url::parse('WSS://Gateway.Example:443/?v=10')?->href(); // 'wss://gateway.example/?v=10'

$page = new Response(200, [['Link', '<https://api.example/items?page=2>; rel="next last"']], '');
$page->links()[0]->is('next'); // true, and its target() a SecretText
Timestamp::parse('2026-01-01T00:00:00.5+01:00'); // [1767222000, 500000000]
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
  back, and a dump shows the body by its length alone. `rateLimited` says
  whether it refuses for the service's rate limit: a `429`, or a `403` that
  asks to be retried after a while or says no request is left, as several
  services answer a rate limit with the status they refuse a credential
  with. `rateLimitWait` is how long it asks to wait, in seconds: its
  `Retry-After`, or else how long until the limit resets, as
  `RateLimit-Reset`, `X-RateLimit-Reset-After` or `X-RateLimit-Reset` names
  it, a wait or a moment measured from the response's `Date`.
- `Structured::dictionary` reads a field as an RFC 9651 dictionary: each
  member an `Item` or an `InnerList`, with its parameters, in the order its
  key was first written. A text that is not wholly a dictionary is refused
  whole, a `StructuredError` with the byte where reading stopped. It never
  quotes the field, and a `Bare` item is dumped by its kind alone.

- `HostName::of` takes a host name as RFC 1123 writes one, in ASCII, and
  refuses any other with a `HostNameError` naming the first fault and the
  byte it is at. A last label that is a number is refused, as a URL parser
  would read it as an address. The name is kept as written and compared in
  lower case without its root's dot.
- `HostName::specialUseOf` says which name of IANA's registry of special-use
  domain names, or `internal`, a host is or is under, and
  `HostName::customaryOf` the same of `lan` and `localdomain`, which a
  caller asks for apart; a `HostName` answers both of itself.
- `Base::new` takes a URL a credential may be sent below: `https`, or plain
  `http` where `Plain` allows it, `Plain::Loopback` to this machine's own
  address alone or `Plain::Allowed` to any host, with a host and no login,
  query or fragment; `Base::endpoint` also takes a query. It is read byte by
  byte from the text and kept as written, which `asStr` gives back;
  `isPlain`, `path`, `query`, `isOrigin` and `origin` read it, and `holds`
  says whether a URL is below it by its origin and path, one with a login
  below none. `Base::originOf`
  writes any `http` or `https` URL's origin as a browser compares it: the
  scheme and host in lower case, no login, and the scheme's own port left
  out. A `BaseError` names its `BaseFault` and never the text.
- `Response::links` reads the response's `Link` fields as RFC 8288 writes
  them, all of them as one list: each `Link` its target as written,
  unresolved, its `relations` from its first `rel`, and its `parameters`,
  each name in lower case. `is` matches a relation whatever its case. The
  target, and every parameter but `hreflang`, `media`, `rel`, `rev`,
  `title`, `title*` and `type`, is a `SecretText`, as a service often signs
  the link to its next page. Fields longer than 16 KiB together, more than
  64 links or more than 16 parameters on one, or a list not written as RFC
  8288 says, are refused whole with a `LinkError`, whose `LinkFault` is
  `too_long`, `too_many` or `malformed`.
- `Timestamp::parse` reads an RFC 3339 timestamp, with what ISO 8601 also
  allows of it and any RFC 9557 annotations, as its seconds since 1970 and
  the nanoseconds after them: a float holds no nanoseconds this far from
  1970, and `DateTimeImmutable` no more than microseconds. It reads the
  moments the Rust crate holds, from `-009999-01-02T01:59:59Z` to
  `9999-12-30T22:00:00.999999999Z`, and a leap second as the second before.
  A rate limit's reset is read with it, and a package reads an API's
  moments with it.
- A `Flow` is a conversation with a service, held as values: `start` is the
  first `Request`, and `answer` reads each `Response` to a `Step`, a `Send`
  of another request or `Done` with what it found. It sends nothing, so the
  same code runs on any client, a recorded one included: `Flows::run` sends
  each request through the caller's callable, and a caller may call `start`
  and `answer` itself. A `Request` is its method, its URL and its headers as
  `SecretText`, a URL given as text held as one with no secret, and its
  body, a `Secret` where it carries a credential, which the client reads
  through `exposedBody`; a dump, an export or JSON shows the URL and each
  header redacted and the body by its length. `replacing` sets a header alone, in
  place of any of its name, and `repeats` says whether it may be sent again
  where it failed in a way that may pass, as a `GET` or a `HEAD` may. A
  header whose name is no token, or whose value is no field-value of RFC
  9110 (a control byte but a tab, or a space or a tab at either end), is
  refused with a `HeaderError`, which names the byte of its fault and
  neither the name nor the value; `Headers::unwritable` is the rule, for
  whatever else writes or reads a header.
- `Reference::split` parts a text as RFC 3986 does, and
  `Reference::resolve` resolves a reference against a base strictly as its
  section 5.2 says, decoding nothing.
- `Target::read` takes a request's target only in the one normal form every
  reader agrees on, within 8,000 bytes or the bound given, and refuses any
  other with a `TargetError` naming the rule and the byte: `segments`
  decodes each segment once, a `%2F` kept inside it, and `pairs` gives the
  query's parameters as they came.
- `Authorization::read` reads the one `Authorization` a request carries, and
  `Authorization::parse` one value, as RFC 9110 writes credentials: `is`
  matches the scheme in any case, `bearer` is a `Bearer` token and `basic`
  a `Basic` user and password, each a `Secret`, as is every parameter.
- A JSON call: `Request::json` sends a body as JSON and asks for JSON back,
  and `Response::jsonBody` hands the caller's JSON reader the body of a
  success, or throws a `CallError` for a refusal, one too long or one that
  is not JSON, its `Content-Type` read strictly unless told to read it
  leniently. A refusal quotes at most 300 characters of its body,
  withheld whole before it is cut.
- `HttpError` is nothing answering a request, by the way it went
  unanswered, an `Unanswered`: `unsent` says the request never left, and
  `connected` that a connection was made, so asking again costs the whole
  wait again. Its URL and the client's words are kept with every credential
  withheld, and `after` counts the attempts.
- `IdempotencyKey::new` takes the name of one attempt at a change, printable
  ASCII and spaces within up to 255 bytes, and `fromRandom` writes sixteen
  drawn bytes as a version 4 UUID; `Request::idempotent` carries one and
  makes the request repeatable, and `IdempotencyKey::read` is a service's
  reading of the one field, bare or quoted.
- `SetCookie::parse` reads a `Set-Cookie` as a user agent does (RFC 6265),
  or is null where it is no cookie; `SetCookie::new` and its attributes
  write one as a server does, refusing what would not read back, with a
  `CookieError`. `Cookies::read` reads a `Cookie` header and
  `Cookies::header` writes one, and `Response::cookies` reads every cookie
  an answer sets. A value is a `Secret` throughout.
- A `Jar` keeps the cookies answers set (`store`, `set`) and writes the
  `Cookie` header of a request (`header`). By default each is held to the
  scheme, host and port that set it, so services on one address are handed
  none of each other's sessions and a `Domain` widens nothing;
  `scope(Scope::Host)` keeps them as RFC 6265 does. Either way a cookie is
  checked as RFC 6265bis checks one, and one it would not keep is refused
  with a `JarError` whose `JarKind` says why: `Secure` over plain `http`, a
  domain the host is not within, a public suffix of one label or of
  `publicSuffixes`, `SameSite=None` without `Secure`, a prefix it does not
  hold to, a control character, a name and value past 4096 bytes, plain
  `http` beside a secure cookie, or no URL it can be kept for. It lives as its
  `Max-Age` or `Expires` says, read on the `Clock` it was given and never
  past 400 days, and `limits` holds it to so many for one origin and in all
  (`Jar::PER_KEY`, 50, and `Jar::TOTAL`, 3000), the one used longest ago
  going first.
- `MediaType::parse` reads a `Content-Type` as RFC 9110 writes one, or is
  null where it cannot, and `MediaType::read` with `MediaReading::Lenient`
  also takes a parameter with no value or an unquoted value no token holds,
  as some servers write them: `essence` is its base value in lower case, `suffix`
  its structured syntax suffix, and `isJson` and `isXml` tell JSON and XML
  by name or by `+json` and `+xml`. `Response::mediaType` reads one,
  strictly unless told otherwise, and the class names the JSON, problem,
  form, octet-stream, XML, text and HTML types.
- `Percent::encode` writes bytes percent-encoded, keeping the unreserved
  characters, or a form's (`Percent::FORM`, which keeps `*` and not `~`),
  and any others it is told to; `Percent::form` writes a value as a form
  does, a space as `+`; `Percent::decode` reads a text
  a service wrote into its bytes, a `%` that starts no escape as itself,
  and `Percent::decodeText` reads a value that has to mean one thing,
  refusing that `%` and bytes that are no UTF-8 with a `PercentError` that
  names the byte and never the text.
- `Url::parse` reads a URL with a host as the WHATWG parser, which browsers
  and WebSocket clients follow, reads one, and `href` writes it back as the
  parser does. For `http`, `https`, `ws`, `wss` and `ftp`: the host in lower
  case, an IPv4 address in any form as four numbers, an IPv6 one in its
  shortest form, the scheme's own port left out, dot segments taken out and
  each part escaped. Any other scheme is read where `//` and an authority
  follow it, its host opaque and kept in its case; one with no authority, and
  a `file:` URL, is refused. Its parts are read through methods, the user
  and the password as a `Secret`; no dump, `var_export`, cast to an array or
  `json_encode` shows the login or what the path, query and fragment hold.

A host beyond ASCII needs Unicode's tables, which PHP has only in ext-intl.
Where ext-intl is loaded, `Url::parse` maps such a name by UTS 46 as the
parser does, and a label written in IDNA's ASCII form is held to the same
tables. Where it is not, a name beyond ASCII is refused, and a label in
IDNA's ASCII form is taken where its Punycode decodes. So for such a host the
answer depends on the machine; a name in ASCII is read the same on every one.
`HostName` and `Base` read ASCII alone, and answer the same everywhere.

The answers are those of `vectors/http/date/`, `retry-after/`,
`structured/dictionary/`, `host/`, `resolve/`, `base/`, `rate-limit/` and
`link/`. The rest of the crate, its other fields, its request builders and
its port for a client, is Rust's alone.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
