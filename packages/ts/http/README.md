# @nightworksio/lunarlight-http

HTTP read as the Rust crate `lunarlight-http` reads it:

- an HTTP date, a date of mail and an RFC 3339 timestamp;
- the wait a `Retry-After` asks for, and whether a response refuses for a
  rate limit and for how long;
- the length a response announces for its body, and a structured field's
  dictionary;
- a host name, a base a credential may be sent below and the GraphQL
  endpoint beside a REST API;
- a reference resolved against a base, and the links a response points
  onward with;
- whether a text is a URI, an IRI, a reference to either or a URI
  Template;
- W3C Trace Context's `traceparent` and `tracestate` read from a
  request and written onto the next, with the ids of a trace and a span;
- the `Authorization` a request carries, and a credential checked once so
  that a header carries it as it is written;
- a header held to what can be written as one header, and its target held
  to its normal form;
- cookies read and written, and kept in a jar by origin or by host;
- a JSON call sent and read;
- an idempotency key made, carried and read, and a UUID's text;
- how a request went unanswered;
- a media type read, and whether a text is a token of RFC 9110;
- a form posted in parts, `multipart/form-data`, read within bounds, a
  file's name held as a stranger's text;
- percent-encoding written and read, and a `Form`'s fields read within
  bounds;
- the content coding an answer is sent in, chosen by a request's
  `Accept-Encoding`, with the `Vary` and the weak `ETag` it is sent with;
- a listing read back by a poll to where the poll before stopped;
- byte ranges read, written and answered;
- the client a request came from as the proxies a server trusts name it,
  and the headers a proxy drops;
- a request held to where a local API listens, and whether a URL is this
  machine's own: a page whose browser says it is offline asks one all the
  same, `navigator.onLine || staysHere(url)`;
- a conversation with a service held as values, which sends nothing itself;
- a session with a service, carried on each request of one and opened again
  where it is refused;
- a request held to the hosts its secrets are bound to;
- the security headers of an answer, what a limit allows and what is left
  of it, a route's retirement and a `Cache-Control`, each written;
- a request's conditions weighed against the version the server holds.

It needs `@nightworksio/lunarlight-shared`, `@nightworksio/lunarlight-calendar`,
`@nightworksio/lunarlight-clock`, `@nightworksio/lunarlight-ip`,
`@nightworksio/lunarlight-secret` and `@nightworksio/lunarlight-units`, and
nothing of Node's: it runs in a Worker as it does in Node.

```ts
import {
    Base,
    HostName,
    dictionary,
    httpDate,
    linksOf,
    rateLimitWait,
    rateLimited,
    resolve,
    retryAfter,
    specialUse,
    timestamp,
} from '@nightworksio/lunarlight-http';

httpDate('Sun, 06 Nov 1994 08:49:37 GMT'); // 784111777, the seconds since 1970

retryAfter([['Retry-After', '1.5']]); // 1500000000n, in nanoseconds
retryAfter([
    ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'],
    ['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT'],
]); // 120000000000n

const refused = {
    status: 403,
    headers: [
        ['X-RateLimit-Remaining', '0'],
        ['X-RateLimit-Reset-After', '30'],
    ],
    body: '',
} as const;
rateLimited(refused); // true
rateLimitWait(refused); // 30000000000n

dictionary('sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:').get('sha-256');
// { bare: { kind: 'bytes', value: Uint8Array(32) }, parameters: Map(0) }

HostName.of('API.Example.').folded(); // 'api.example'
specialUse('printer.local'); // 'local'
Base.new('https://git.example/api/v4', 'refused').holds('https://git.example/api/v4/projects'); // true
resolve('http://a/b/c/d;p?q', '../g'); // 'http://a/b/g'

const page = {
    status: 200,
    headers: [['Link', '<https://api.example/items?page=2>; rel="next last"']],
    body: '',
} as const;
linksOf(page)[0]?.is('next'); // true, and its target() a SecretText
timestamp('2026-01-01T00:00:00.5+01:00'); // 1767222000500000000n
```

- `httpDate` reads the form every sender writes (RFC 9110, section 5.6.7),
  with what RFC 5322 also allows of it: a zone written as `+0000` or by an
  obsolete name, seconds left out, a comment after the zone. The two obsolete
  forms of HTTP are not read. The weekday has to be one, but is not held
  against the date: services copy examples that name the wrong one.
  `writeHttpDate` writes a second as one.
  `mailDate` reads a date as RFC 5322 writes it, as mail and RSS do: the
  weekday left out, or written in any case and not held against the date.
- `retryAfter` is the wait in nanoseconds, a `bigint`, as the crate's
  `Duration` holds it: the seconds it names, decimal digits with a fraction
  where a service writes one, or the time from the response's `Date` to the
  date it names. No sign, exponent or word is read as a number, and the
  number is read exactly as it is written, as `units`' `readDecimalDuration`
  reads it, a part of a nanosecond a whole one, so no wait comes out a
  millisecond short as a number of seconds would. `header` is the first value of a
  header, its name in any case, and `headerValues` every value of it in the
  order sent, as the crate's `Headers::all` gives them.
- `HttpResponse` is what a request came to, as the caller's client received
  it: the status, the headers in order, and the body, or `null` where it was
  longer than the client reads, with `mostBytes`, the most bytes the client
  read, the limit that held, which may be less than the request asked for.
  `headerOf`, `retryAfterOf` and `succeeded`
  read one. `announcedLengthOf` is the length its `Content-Length` announces
  for the body, as a `bigint`, for a client that reads a stream and reads
  none of a body announced as longer than it reads: nothing for `1xx`, `204`
  and `304`, nor where a `Content-Encoding` or a `Transfer-Encoding` is
  named, nor where the lengths differ or one is not decimal digits.
- `rateLimited` says whether a response refuses for the service's rate
  limit: a `429`, or a `403` that asks to be retried after a while or says no
  request is left, as several services answer a rate limit with the status
  they refuse a credential with. `rateLimitWait` is how long it asks to wait,
  in nanoseconds: its `Retry-After`, or else how long until the limit resets, as
  `RateLimit-Reset`, `X-RateLimit-Reset-After` or `X-RateLimit-Reset` names
  it, a wait or a moment measured from the response's `Date`.
  `rateLimitRemainingOf` counts the requests left before it resets, as
  `RateLimit-Remaining` or else `X-RateLimit-Remaining` says, on any answer:
  a service that lists its refusal in a success's body says by it that none
  is left.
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
- `specialUse` says which name of IANA's registry of special-use domain
  names, or `internal`, a host is or is under, and `customary` the same of
  `lan` and `localdomain`, which a caller asks for apart; a `HostName`
  answers both of itself.
- `Base.new` takes a URL a credential may be sent below: `https`, or plain
  `http` where the `Plain` given allows it, `'loopback'` to this machine's
  own address alone or `'allowed'` to any host, with a host and no login,
  query or fragment; `Base.endpoint` also takes a query. It is read byte by
  byte from the text and kept as written, which `asStr` gives back;
  `isPlain`, `path`, `query`, `isOrigin` and `origin` read it, and `holds`
  says whether a URL is below it by its origin and path, one with a login
  below none. `originOf` writes
  any `http` or `https` URL's origin as a browser compares it: the scheme
  and host in lower case, no login, and the scheme's own port left out. A
  `BaseError` names the fault, its `kind`, and never the text.
  `hostAndPort` splits a URL's authority one way for every component that
  dials or matches a host: the host to its first `:`, or an address in
  brackets, and a port of decimal digits up to 65535; an `AuthorityError`
  names the part that cannot be read, `host` or `port`. `hasLogin` says
  whether a URL carries a login, as RFC 3986 or the WHATWG URL standard
  finds one, and `withoutLogin` leaves it out, or gives nothing where the
  two would end the authority apart. `graphqlEndpoint` writes the GraphQL
  endpoint beside a REST API, where the version the caller names would
  be in the base's path: `https://git.example/api/v4` answers GraphQL at
  `https://git.example/api/graphql`.
- `linksOf` reads a response's `Link` fields as RFC 8288 writes them, all of
  them as one list, and `Link.parse` one field: each `Link` its target as
  written, unresolved, its `relations` from its first `rel`, and its
  `parameters`, each name in lower case. `is` matches a relation whatever
  its case. The target, and every parameter but `hreflang`, `media`, `rel`,
  `rev`, `title`, `title*` and `type`, is a `SecretText`, as a service often
  signs the link to its next page. Fields longer than 16 KiB together, more
  than 64 links or more than 16 parameters on one, or a list not written as
  RFC 8288 says, are refused whole with a `LinkError`, whose `kind` is
  `too_long`, `too_many` or `malformed`. `linksLenientOf` and
  `Link.parseLenient` pass over a link that cannot be read, to the next
  comma outside a target and a quoted string, and read the rest within the
  same bounds, for a service that writes one link no reader takes: a `<`
  opens a target only where a link starts, and a `"` a quoted string only
  where a named parameter's value starts. `linksAsWrittenOf` and
  `Link.parseAsWritten` split the field the same way and keep each link
  whatever its target holds, as a `WrittenLink` whose `targetUnchecked` is
  for a caller that judges each target itself. `nextPageOf` gives the next
  page of a listing: the `next` link, read strictly, resolved against the
  page's URL as RFC 3986 resolves a reference, nothing normalised, and
  held to the page's origin, or a `NextPageError` that names the origin
  it is at; one with a login in it is at none. `nextPageAsWrittenOf`
  reads the links as `linksAsWrittenOf` does, so a part that is no link is
  passed over, and follows the `next` one the same way, or hands it back
  as `untaken` with why, `unreadable` (no URI reference) or `elsewhere`
  with the origin it is at, for the caller to refuse in its own words;
  only the bounds throw, as a `LinkError`.
- `timestamp` reads an RFC 3339 timestamp, with what ISO 8601 also allows of
  it and any RFC 9557 annotations, as the nanoseconds since 1970 in a
  `bigint`, as `Temporal.Instant` holds them: a float holds no nanoseconds
  this far from 1970, and a `Date` no more than milliseconds. It reads the moments the Rust crate
  holds, from `EARLIEST_TIMESTAMP` to the last nanosecond of
  `LATEST_TIMESTAMP`, and a leap second as the second before. A rate limit's
  reset is read with it, and a package reads an API's moments with it.
- A listing read back by a poll, a page at a time, to where the poll before
  stopped: a `Cursor` keeps the `Validators` the first page last answered
  with, its `mark`, in nanoseconds, when the newest item read was made or
  last changed, and the ids `seen`, newest first. A `ReadBack` asks for the
  first page with the validators (`asked`), weighs each page by every item
  it lists as a `Stamped` (`page`), and is handed the page after it
  (`onward`, `{ page }`, `'unfollowed'` or `'end'`) while no item is one
  the poll before had read: stamped before the mark, or at it with an id
  seen, or an id seen where there is no time to compare. It stops at the
  most pages it reads, and says it was `cut` where it stopped there before
  it reached what was read, or at a later page that was no success, which
  keeps the cursor as it was; `cursor(remembered)` is the cursor the next
  poll reads with, keeping the ids at its mark. A listing not ordered by
  time, newest first, is read whole (`ReadBack.whole`): every page up to the
  most, whatever a page holds, the first asked for with no validators, or
  with them where it is made `conditional`. A `304` says that nothing
  changed only where the page was asked with one (`unchanged`), and is a
  refusal else. A count that is no whole number of none or more is a `RangeError`.
- Byte ranges, as RFC 9110 §14 has them: `ByteRanges.read` reads a
  `Range` and `ContentRange.read` a `Content-Range`, each refusal a
  `ByteRangeError` naming its kind and byte, and each is written back in
  one form. A `ByteRange` is made as a reader asks for one (`startingAt`,
  `span`, `reading`, `suffix`). `rangeAnswer` says how a whole of known
  length answers a request: its one part, `206`; the whole, `200`, to any
  method but `GET`, to several parts or to a `Range` that is not read; or
  `416` with the whole's length. `rangeReceived` holds what came back to
  the range asked for, and a `PartError` says how it is not. Every
  position is a `bigint`, as 64 bits count it.
- `forwardedClient` is the client a request came from: the address that
  connected, where that is no proxy the caller trusts, and otherwise the
  list of `Forwarded` or `X-Forwarded-For`, whichever the caller names,
  read from the right while each address is one of the trusted `Range`s,
  the first that is not being the client. An entry that cannot be read,
  or names no address, stops the walk at the hop before it. A `Forwarded`
  element is read as RFC 7239 writes one, and its `proto` and `host` come
  with its address. `endToEnd` leaves out the headers of one connection,
  those `HOP_BY_HOP` names and those `Connection` lists, but never those
  `END_TO_END` names, which the server behind a proxy decides by.
- A `Listening` says where an API on this machine listens: its port,
  whether it is served over TLS (`encrypted`), whether it is offered past
  this machine (`beyond`) and the names it answers to besides loopback's
  (`named`). `admits` holds a request's one `Host`, and its `Origin` where
  it has one, to those names at that port, and throws a `NotHere` of the
  kind `host` or `origin` otherwise, so a page that rebinds a name to the
  API is refused: loopback's names and addresses answer, any address
  answers beyond this machine, and a port left out is the scheme's. A
  request with no `Origin` is refused as `origin` where its
  `Sec-Fetch-Site` says `cross-site`. Held `strictly`, `127.0.0.1` and `[::1]`
  answer alone, as they are written, and the port is always wanted.
  `admitsHost` and `admitsOrigin` ask for one of the two alone, for a
  caller to whom the other is somebody else's to hold.
- `SecurityHeaders.strict()` is the security headers of an answer: a
  Content-Security-Policy, `Strict-Transport-Security`, `nosniff`, a
  referrer policy and no framing, each changed by a method and left out by
  its name (`without`). `write` answers them, the second only where the
  client's connection is over TLS. A `Csp` is written from typed parts, so
  no text ends a directive, and `'nonce'` is the answer's `Nonce`, made of
  16 bytes drawn for that answer alone, which is never kept.
- A `Csp` may also ask a page's `http://` addresses over TLS, require
  Trusted Types and name the policies a page may make, and report to a
  group; a source may be a SHA-256, SHA-384 or SHA-512 digest. Its own
  `frame-ancestors` stands aside where the headers say who may frame a
  page.
- `SecurityHeaders` also write an opener and a resource policy,
  `Permissions-Policy` (`allowingNobody`, `allowingOwnOrigin`,
  `allowingAnyone`) and `Reporting-Endpoints` (`reportingTo`), each where
  the caller says it. A name its grammar does not hold throws a
  `NameError` of the kind `name`.
- `quotaPolicies` and `quotaStandings` write `RateLimit-Policy` and
  `RateLimit` by the version of the IETF draft that `RATE_LIMIT_DRAFT`
  names, and are nothing where a limit cannot be written.
- A `Retirement` writes `Deprecation`, `Sunset` and the links to what
  follows a route and to where its going is explained. A `RetirementError`
  is of the kind `moment`, `order` or `target`.
- A `CacheControl` is an answer's, of typed directives: one given twice
  or two that contradict, such as `public` and `no-store`, are a
  `CacheControlError`. `unkept` is `private, no-store`, `unshared` what it
  says of an answer that is one client's alone, and `read` reads one that
  this writes.
- `Conditions` are a request's, read by its method and its headers, and
  `weigh` holds them to the `Revision` the server has, or to there being
  none: `holds`, `not_modified`, a `304`, or `failed`, a `412`.
  `letsAPartOf` reads an `If-Range`. A `Revision` has an `EntityTag`, read
  or made of a body's SHA-256, and the second it was last changed at, and
  writes both. `notModifiedKeeps` says which headers a `304` carries.
- A `Flow` is a conversation with a service, held as values: `start` is the
  first `HttpRequest`, and `answer` reads each `HttpResponse` to a `Step`,
  `{ act: 'send', request }` or `{ act: 'done', found }`. It sends nothing,
  so the same code runs on any client, a recorded one included: `run` sends
  each request through the caller's function, and a caller may call `start`
  and `answer` itself. A `Send` is handed a `Sending` beside each request,
  as `fetch` is its second argument, whose `signal` gives the request up;
  `run` hands on the one it is given, and sends nothing once it is aborted. An `HttpRequest`
  is its method, its URL and its headers as `SecretText`, its body, a
  `Secret` where it carries a credential, which the client reads through
  `exposedBody`, and the most bytes of the answer read, `MOST_RESPONSE`
  where nothing says otherwise. It prints its URL without its credentials,
  query and all, its headers with their credentials withheld, given as plain
  text or not, and its body by its length.
  `httpRequest` makes one, and `request.with({ body })` is the same one with
  what is named changed: a plain object or a spread copy is none. `headerIn`
  reads a header,
  `withHeader` adds one, `replacing` sets one alone, in place of any of its
  name, and `repeats` says whether it may be sent again where it failed in a
  way that may pass, as a `GET` or a `HEAD` may. A header given to either is
  one that can be written as one header, a name that is a token and a value
  that is a field-value of RFC 9110 (no control character but a tab, and no
  space or tab at either end), as `unwritable` says, or a `HeaderError`
  names the byte of its fault and neither the name nor the value, and its
  `secretName` names the secret the fault is in, where that has a name;
  `unsendable` says why a request written as a value cannot be sent, and
  `run` sends none it answers for.
- A secret bound to hosts, as `@nightworksio/lunarlight-secret` binds one,
  holds its request to them. `misdirected(request)` names the first secret
  of the URL, the headers and the body that may not go to the URL's host.
  `misdirectedTo(request, url)` asks it of the URL a redirect leads to.
- `unsendable` refuses such a request by an `HttpError` of kind `refused`,
  whose `misdirected` is the refusal: the secret's name and the host, never
  the value. `HttpError.misdirecting` makes one of a refusal.
- `sealedFrom(request, text)` writes a `SecretText` out as a sealed body and
  keeps each bound secret's name and hosts in the request's `carries`.
  A body that is itself a bound `Secret` holds the request to its hosts
  the same way.
  Basic credentials are bound as their password is, and
  `ledFrom(secret, url, name)` shows a URL written from a bound secret by its
  origin, as `led` does, and keeps it bound.
- A `Session` keeps a session with one service, and its `signed` wraps a
  `Flow` so each request carries it. `Session.signingIn` sends the
  caller's sign-in request before the first request, keeps the cookies
  its answer sets in a `Jar`, or the token it answers with in a header
  (`carriedIn`, or `readBy` with a `Reader` for a token in its body), and
  signs in once more where a request is refused with `SIGNED_OUT` (`401`);
  `Session.handed` keeps the id a `HANDED` (`409`) answer names in a
  header, and carries it from then on. `refusedWith` names another
  status. A refused request is sent once more, and a second refusal is
  the flow's to read; another flow's refusal that opened the session
  again is carried, not opened once more. A sign-in refused, or an answer
  that opens no session, throws a `SessionError` of the kind `refused` or
  `unopened`, with its status. The cookies and the token are held
  privately and as secrets, so a printed session shows neither. The
  token is bound to the host it was read from, or to those `forHosts`
  names, so `misdirected` refuses a request elsewhere that carries it,
  and a refusal from another host hands no token.
- `split` parts a text as RFC 3986 does, and `resolve` resolves a reference
  against a base strictly as its section 5.2 says, decoding nothing.
- `Target.read` takes a request's target only in the one normal form every
  reader agrees on, within 8,000 bytes or the bound given, and refuses any
  other with a `TargetError` naming the rule and the byte: `segments` decodes
  each segment once, a `%2F` kept inside it, and `pairs` gives the query's
  parameters as they came. Read `as_written`, the third argument, the query
  is left as its client wrote it, as `?x=a|b` and `?ids[]=1` are: every byte
  of ASCII that is seen but `#`, and so no control byte and no blank.
- `Authorization.read` reads the one `Authorization` a request carries, and
  `Authorization.parse` one value, as RFC 9110 writes credentials: `is`
  matches the scheme in any case, `bearer` is a `Bearer` token and `basic` a
  `Basic` user and password, each a `Secret`, as is every parameter.
- A JSON call: `withJson` sends a body as JSON and asks for JSON back, and
  `jsonBodyOf` hands the caller's JSON reader the body of a success, or
  throws a `CallError` for a refusal, one too long or one that is not JSON,
  its `Content-Type` read strictly unless told to read it leniently. A
  refusal quotes at most 300 characters of its body, withheld whole before
  it is cut, and one too long names the response's `mostBytes`, worded by
  `tooLongClause` as every package's error for an answer too long words
  it: `, which is 1 byte`, `, which is N bytes`, or nothing where the
  response names no limit. `aroundAnswer` puts the limit and the status around
  a client's own message, so its error keeps them as arguments, and
  `quotedAfter` what the service said after it, private.
- What the error of every client explains alike: `explainedUnasked` and
  `explainedUnused` are what a refusal means before the request is sent and
  after it, and `explainedUnanswered` and `explainedUnread` the three
  sentences of a service that did not answer and of an answer that cannot be
  read.
- `HttpError` is nothing answering a request, by the way it went unanswered:
  `unsent` says the request never left, `refusedBeforeSending` that it was
  refused before it left, which asking again does not mend, `connected`
  that a connection was made, so asking again costs the whole wait again,
  and `unansweredSays`
  what happened as the end of a sentence; `UNANSWERED` lists every way.
  Its URL and the client's words are kept with every credential withheld,
  and `after` counts the attempts. Where no connection was made,
  `unconnected` says why: `timed_out`, `untrusted`, a certificate refused, or
  `other`, and `HttpError.unconnecting` makes one that says so.
- `receivedHeaders` holds the headers of a message that came from elsewhere, as
  `shownHeaders` prints them: a value is shown only where its name is one of
  a `ShownHeaders`, and reads as no credential. `ShownHeaders.STANDARD` has
  what a message says of itself and `Accept`, `Accept-Encoding` and
  `Accept-Language`; `with` and `without` add and take away a name, and
  one that carries a credential, or is no token, is a `ShownHeadersError`.
- `IdempotencyKey.new` takes the name of one attempt at a change, printable
  ASCII and spaces within up to 255 bytes, and `fromRandom` writes sixteen
  drawn bytes as a version 4 UUID; `idempotent` carries one on a request and
  makes it repeatable, and `IdempotencyKey.read` is a service's reading of
  the one field, bare or quoted.
- `SetCookie.parse` reads a `Set-Cookie` as a user agent does (RFC 6265), or
  is nothing where it is no cookie; `SetCookie.new` and its attributes write
  one as a server does, refusing what would not read back with a
  `CookieError`. `cookiesOf` reads a `Cookie` header and `cookieHeader`
  writes one, and `cookiesSetBy` reads every cookie a response sets. A value
  is a `Secret` throughout.
- A `Jar` keeps the cookies responses set (`store`, `set`) and writes the
  `Cookie` header of a request (`header`). By default each is held to the
  scheme, host and port that set it, so services on one address are handed
  none of each other's sessions and a `Domain` widens nothing;
  `scope('host')` keeps them as RFC 6265 does. Either way a cookie is checked
  as RFC 6265bis checks one, and one it would not keep is refused with a
  `JarError` naming why: `secure` over plain `http`, a `domain` the host is
  not within, a `public_suffix` of one label or that the rules of
  `publicSuffixes` make one,
  `same_site` `None` without `Secure`, a `prefix` it does not hold to, a
  control `character`, `too_long`, an `overwrite` beside a secure cookie, or
  no `url` it can be kept for. It lives as its `Max-Age` or `Expires` says,
  read on the `Clock` it was given and never past 400 days, and `limits` holds
  it to so many for one origin and in all (`JAR_PER_KEY`, 50, and `JAR_TOTAL`,
  3000), the one used longest ago going first.
- `publicSuffixes` reads each rule as the Public Suffix List's file writes
  it: a name, a `*.` wildcard, a `!` exception, comments and blank lines
  skipped, and a name in Unicode matched by its A-label. The list itself is
  an entry of its own, below.
- `MediaType.parse` reads a `Content-Type` as RFC 9110 writes one, or is
  nothing where it cannot, and `MediaType.read` with the `MediaReading`
  `lenient` also takes a parameter with no value or an unquoted value no
  token holds, as some servers write them: `essence` is its base value in lower case,
  `suffix` its structured syntax suffix, and `isJson` and `isXml` tell JSON
  and XML by name or by `+json` and `+xml`. `mediaTypeOf` reads a response's,
  strictly unless told otherwise, and `JSON_TYPE`, `PROBLEM_TYPE`, `FORM_TYPE`, `OCTET_STREAM_TYPE`,
  `XML_TYPE`, `TEXT_TYPE` and `HTML_TYPE` name the common ones.
- Percent-encoding is the encoding package's `percentEncode`,
  `percentForm` and `percentDecode`, which a caller imports from there.
  Beside them `percentDecodeText` reads a value that has to mean one thing,
  refusing that `%` and bytes that are no UTF-8 with a `PercentError` that
  names the byte and never the text. `isSegmentValue` tells whether a value
  can be a whole segment of a path: not empty, `.` or `..`, which no
  encoding keeps from reading as no segment or as climbing out of one.
- `Form.read` reads a form's body, or a query written as one, as the URL
  standard reads `application/x-www-form-urlencoded`, within the bytes and
  fields of a `FormLimits` (a mebibyte and a thousand by default), each
  value a `Secret`; `fields` and `all` give each field, a name given twice
  among them, `get` the one value of a name and a `FormError` of the kind
  `repeated` where it is given twice, and `repeated` the first such name.
  A form past its limits is a `FormError` of the kind `too_long` or
  `too_many`.

A URL to be read and written as a browser does is
`@nightworksio/lunarlight-url`'s `Url`, which answers alike in every runtime.

The entry `@nightworksio/lunarlight-http/psl` carries the Public Suffix
List, as the crate's `psl` feature does: `publicSuffixList()` is its lines and
`PUBLIC_SUFFIX_LIST` the whole file. It is as large as the rest of the
package together, which loads none of it. A jar that keeps cookies by host takes it:
without it, a `Domain` of `co.uk` goes to every site under `co.uk`.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Jar } from '@nightworksio/lunarlight-http';
import { publicSuffixList } from '@nightworksio/lunarlight-http/psl';

const jar = new Jar(systemClock).scope('host').publicSuffixes(publicSuffixList());
```

The answers are those of `vectors/http/date/`, `date-write/`,
`retry-after/`, `structured/dictionary/`, `host/`, `resolve/`, `base/`,
`rate-limit/`, `link/`, `percent/`, `media/read/`, `cookie/`,
`idempotency/`, `unanswered/`, `call/`, `authorization/read/`,
`target/read/` and `form/`.

So are those of `proxy/`, `range/`, `received/`, `coding/`, `local/`,
`security/`, `quota/`, `retirement/`, `cache-control/`, `entity-tag/` and
`conditions/`.

The rest of the crate, its other fields, its request builders and its port
for a client, is Rust's alone.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
