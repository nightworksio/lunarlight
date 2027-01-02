# Lunarlight — specification, L1 HTTP

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the values of HTTP:
a request, its answer and what travels in them, and the WebSocket a
request opens. The other values are in [L1 values](l1.md).

## L1 `lunarlight-http` (Rust + TS + Go + Swift + JVM, ext + c + python)

- Values only: `Method`, `Headers`, `Request`, `Response`, status helpers. No
  client. A verifier takes `&Headers` without a `Request`, and headers received
  from elsewhere are held as secrets but for those of `ShownHeaders`. A response
  body longer than the request reads is absent, never cut short, and the
  response names the most bytes of it that were read (`Response::most`,
  `mostBytes` in TypeScript): the limit that held as the client read it,
  which may be less than the request asked for where what sent it on
  reads less, as an egress policy does. A body too long is told by that
  limit (`Response::too_long`, `TooLong`, `CallError::most`), and a body
  read within none, as `Response::new`'s is, names none. Every
  component's own error for an answer too long holds a `TooLong` and
  names its limit by it (`most()` in `registry`, `llm`, `oauth`,
  `activitypub`, `ci`, `oci`, `aws` and `aws-lambda`, `mostBytes` in
  their TypeScript twins), each message its own sentence and then
  `TooLong::clause` (`tooLongClause` in TypeScript): `, which is 1
  byte`, `, which is N bytes`, or nothing where no limit is named. Two
  responses read whole are equal whatever limit they were read within.
- `Request.url: SecretText`, headers `(String, SecretText)`, `body`,
  `sealed: bool` (show the length only), `most: Option<usize>` (the
  caller's own ceiling on the response's body, or none, which reads what
  an egress policy allows, or `Request::MOST` where nothing says, as
  `Request::reads` tells), `addresses: Option<Vec<IpAddr>>` (the
  addresses `egress` checked, and the only ones the request may connect
  to), `connect: Option<Duration>` (what the lookup of its name left of
  a policy's `connect`, which a client that opens its own connections
  holds the opening to, and never the answer). A request's URL,
  its headers and a body that carries a credential are held as secrets in
  every language.
- A token or a key written into a header is a `Credential`: printable
  ASCII and spaces, no space at either end, not empty, checked when it is
  given, so no crate writes one a header cannot carry. `Request::bearer`
  takes one alone; HTTP Basic keeps its own rule. Every crate that takes
  a token checks it with `Credential::refusal` when it is given and
  refuses such a one in `Credential::REFUSED`'s words, explained by
  `Credential::EXPLAINED`, and one a service answers with that fails the
  rule is no token. `credential/` vectors.
- A request is held to the hosts its secrets are bound to.
  `Request::misdirected_to(url)` is the one place it is judged: it reads
  the URL's host as an origin's is read, and asks each bound secret of
  the request's URL, its headers and `Request::carries` whether it may
  go there. `Request::misdirected` asks it of the request's own URL, and
  `Request::unsendable` refuses a misdirected request as `Refused`, with
  the `Misdirected` kept in `HttpError::misdirected`, so no client sends
  one.
- A request shows its URL as an `HttpError` does, by
  `SecretText::without_credentials`: no secret, no login and no query,
  though a caller gave it as plain text. `Request::with_body` shows the
  query and the body, for a dry run and not for a log.
- A body is bytes, so a secret reaches one through
  `Request::sealed_from(&SecretText)`, which keeps each bound secret's
  name and hosts in `Request::carries`. Basic credentials are derived
  from their password and bound as it is. A host only a URL parser
  settles, a name past ASCII among them, is no host a bound secret goes
  to. `vectors/http/bound/` holds both judgements.
- `base::led_from(secret, url, name)` shows a URL written from a secret
  by its origin, as `led` does, and binds what it holds to the hosts
  the secret is bound to.
- The TypeScript twin holds a request the same way: `misdirected`,
  `misdirectedTo`, `sealedFrom` and `ledFrom`, and an `unsendable` that
  refuses by an `HttpError` whose `misdirected` is the refusal. A body
  that is a bound `Secret` is held to its hosts too. It answers
  `vectors/http/bound/`, in workerd as well.
- The extension's `Lunarlight\Http\Request` has `misdirected`,
  `misdirectedTo`, `sealedFrom` and `carries`, and its `HttpError` a
  `misdirected`. A `Secret` handed as a body keeps its hosts as well, and
  it answers `vectors/http/bound/`. A dump of a request shows the name
  and the hosts of each secret its body carries, and `Base::ledFrom`
  stands beside `Base::led`.
- The extension's egress has no client or resolver of its own, so
  `vectors/egress/bound/` is answered by the crate alone.
- Every header is one that can be written as one header: a name that is a
  token of RFC 9110 and a value that is a field-value of it in ASCII (no
  control byte but a tab, no space or tab at either end, and no byte past
  ASCII, which each client sends otherwise, so a caller encodes such a
  value as its header's grammar says), checked when it is given in every
  language, and refused by its kind (`name` or `value`) and the byte of
  the fault, never its text; where the fault is in a secret of the value
  that has a name, the refusal names the secret (`HeaderError::secret`,
  "…, in the secret NAME"), never its value, so its reader knows which
  credential to mend, and so does the reason of the `unsendable` error
  its request goes unanswered with. `Headers::unwritable` is the rule, for
  whatever else writes a header; `Headers::malformed` is RFC 9110's alone,
  bytes past ASCII taken, for whatever reads back a header received, as a
  cassette does. In Rust such a header is not held, one set in its place
  leaves the refusal, as the languages that refuse it where it is given
  do, and `Request::unsendable` names it, or an empty list of addresses,
  as the `HttpError` every adapter and every test double that stands in
  for one answers before anything else, of its own kind, `unsendable`,
  so it is not read as a policy that refused a host, and nothing sends it
  again; headers received are held as they
  arrived, for a verifier, and refused the same way if they are sent.
  A header a client received as bytes is read a character for each
  byte, as Fetch reads one (`Headers::received_bytes`), by every adapter,
  so a value past ASCII is read alike on every host and written back as
  the bytes it came as.
  `Credential` is the narrower rule, for a token or a key written into a
  header. `call/request/` and `call/unsendable/` vectors.
- `ShownHeaders` is the set of received headers whose values are shown
  where a message is printed: `STANDARD`, what a message says of itself
  (`Content-Type`, `Date`) and which format and language it asks for
  (`Accept`, `Accept-Encoding`, `Accept-Language`), or `NONE`, and what
  `with` and `without` make of either. It is handed over where a message
  is received (`Headers::received_showing`, `Headers::from_http`, an egress
  `Policy`'s `shown`), never where one is printed, and there is no global
  one.
- No set of them loosens two things. A name that carries a credential is
  refused, of the kind `credential`, and one that is no token of the kind
  `name`. A value that reads as a credential is a secret under any name:
  one that opens with a scheme, or that `withheld` withholds, whole, and
  each word of another that reads as a key, a browser's drawn `boundary`
  among them. In TypeScript (`receivedHeaders`) and the extension too;
  `received/shown/` vectors.
- `Http` port: `send(Request) -> Future<Result<Response, HttpError>>`. A status
  code is never an `HttpError`. `HttpError` means nothing
  answered, and says how far the request got by its kind (`unsendable`,
  as no client sends it; `refused`, as it may not reach its host;
  `unconnected`; `broken`; `timed_out`), whether it was sent (`unsent`),
  whether it was refused before it left (`refused_before_sending`:
  `unsendable` or `refused`, which asking again does not mend) and
  whether a connection was made (`connected`). Where none was,
  `unconnected()` says why: `timed_out`, `untrusted` for a certificate
  refused, or `other`, as where the client does not tell.
  `vectors/http/unanswered/`.
- `StreamedHttp` port: `stream(Request) -> Future<Result<Streamed,
  HttpError>>`, answered once the head is there. `Streamed::piece()` is the
  next piece of the body as it arrives, `None` at its end, or a
  `PieceError`: `too_long` in place of the piece that passes what the
  request reads, or the `HttpError` of a body that broke off or took too
  long. The end and an error are final, a body announced as too long is
  not read, and `whole()` reads the rest as `Http` answers it. `Streamed`
  counts for every adapter, which hands it a `BodyPieces`; a policy's
  rule wraps the pieces (`around`). It is a port beside `Http`, so a
  client that has only whole bodies is not one where the code is built.
  Rust only.
- Media-type constants: `JSON`, `PROBLEM`. `MediaType` reads a
  `Content-Type`; `essence` is its base value, and `is_json` and `is_xml`
  read the name or the `+json` and `+xml` suffix.
- `MediaType` reads strictly by default, as RFC 9110 writes a media type.
  A caller may choose a lenient reading (`MediaReading`) for peers that
  write it otherwise, which also takes a parameter with no value and an
  unquoted value that a token cannot hold; a quoted value must still end.
  `Response::media_type` and `Response::json_body` read with the
  caller's choice.
- `Request::json` and `Response::json_body`: a refusal quotes at most 300
  characters of its body, withheld before it is cut; a body too long names
  the response's limit (`most_bytes` in `call/answer/`); a success whose
  media type is another is refused, and one with none is read.
- `ServiceAnswer` is what a service answered, as the error of every
  client of one holds it: `status()`, the service's `code()`,
  `retry_after()`, `said()` as a `Quoted`, the limit an answer too long
  was read within and `unanswered_by()`, the `HttpError` of a request
  nothing answered. The code and the words are withheld as they are kept,
  and a `CallError`, an `HttpError` and a `TooLong` each convert into one.
  One made from a `CallError` keeps it as its `source()`, as one of a
  request nothing answered keeps the `HttpError`. `answers!` writes a
  client's error the methods that answer those parts, and after `where`
  what makes the error of an answer, so none spells one itself, and `fmt_after` writes the opening of its message: the reason,
  then the client's account, or the limit and the status. Rust only: a
  twin's error holds the same parts under the same names.
- What a client's own error says around an answer is a message of `http`'s
  catalog, so every client words it alike: `around` the opening, and
  `quoted_after` the service's own words, private, at its end
  (`aroundAnswer` and `quotedAfter` in TypeScript). So are the sentences
  every client explains itself with: that nothing was asked, that the
  answer was not used, that nothing answered, that the service asked for
  a wait and that its answer cannot be read (`explained_unanswered` and its
  like, `explainedUnanswered` in TypeScript).
- What a response says of itself beside its body, each read from its fields
  and absent where the field is missing or cannot be read: `date`,
  `retry_after`, `rate_limit_reset` and `rate_limit_remaining` (the
  `RateLimit-…` fields and the `X-RateLimit-…` spellings services use),
  `sunset` (RFC 8594), `deprecation` (RFC 9745), `links` (RFC 8288, each a
  `Link` picked out by its relation; `links_lenient`, which passes
  over a link that cannot be read and reads the rest; and
  `links_as_written`, which reads each link's target as written and
  unchecked, held as a `WrittenLink` apart from a `Link`, for a caller
  that judges each target itself; all three within the same bounds),
  `next_page` (the `next` link resolved against the page's URL as RFC
  3986 resolves it, nothing normalised, and held to the page's origin,
  one with a login in it at no origin, for every client that follows a
  listing; and `next_page_as_written`, the same through
  `links_as_written`, a part that is no link passed over and a target it
  cannot take, no URI reference or at another origin, handed back as a
  `NextPage::Untaken` with the link and why, which http does not word, for
  the caller to refuse in its own words) and
  `challenges` (the `WWW-Authenticate`
  of RFC 9110). `http_date` reads the dates in the form every sender writes, and
  not in the two obsolete ones. A rate-limit reset of a billion seconds or
  more is a moment, counted from the answer's `Date`, and a smaller one is
  a wait, under either spelling, as services write both. A reset written
  as a moment is an RFC 3339 timestamp, with any RFC 9557 annotations after
  it as jiff reads them, or an HTTP date. A wait in
  seconds, in `Retry-After` as in the rate-limit fields, is decimal digits
  with an optional fraction: a sign, an exponent or a point at an end is
  not a number. It is read exactly as it is written, as `units`'
  `time::decimal` reads it, never through a double, a part of a
  nanosecond taken as a whole one, so every language reads the same wait
  and none is shorter than it asks.
- `HostName` is a DNS host name as RFC 1123 writes it: labels of ASCII
  letters, digits and hyphens, 1 to 63 bytes with no hyphen at an edge,
  at most 253 bytes, and a last label that is not a number a URL parser
  would read as an address (all digits, or `0x` and hex digits). One
  label is a name; how many a name must have is the caller's rule. IDNA
  A-labels are taken as written and nothing is mapped, and a label with
  `--` in its third and fourth places is a label like any other. One
  trailing dot is the root: kept as written and answered by
  `is_rooted`, it is no part of comparing. Case is folded only to
  compare. A refusal names its kind and the byte it is at, and never
  repeats the text. It is `idna`'s `host::check` with the root's dot
  taken, and `Fault`, `MOST_BYTES` and `MOST_LABEL_BYTES` are that
  module's. `egress` holds the names of its lists to it.
  Vectors under `vectors/http/host/`.
- `Request::repeatable` says a request changes nothing when it is sent
  again. A `GET` repeats without it, and no other method does: only the
  caller knows.
- The answer to a `HEAD` has no body, whatever its `Content-Length` says,
  so a client reads none rather than wait for bytes that never come
  (`Method::answered_with_body`).
- `Response::rate_limited` tells a refusal for a rate limit (a `429`, or a
  `403` with a `Retry-After` or no requests left) from a refused
  credential, and `rate_limit_wait` says how long it asks to wait.
- `Response::refusal` names the `Refusal` an answer that is no success is,
  by its status and headers alone: `unauthorized`, `quota`,
  `rate_limited`, `overloaded`, `too_large`, `gone`, `server_error` or
  `rejected`. A client of a service reads the service's own words first,
  and falls back on it; `llm` and `chat` do. In TypeScript and PHP too.
  Vectors under `vectors/http/refusal/`.
- `Base` is the URL a credential may be sent below: `https`, or plain
  `http` only where `Plain` allows it, to the loopback address or to any
  host, with a host and no login, query or fragment, read from the text
  byte by byte and kept as written; `holds` says what is below it by
  origin and path, a URL with a login below none, and `origin_of` writes
  any URL's origin one way. A host past ASCII is refused by a fault of its
  own, `host_not_ascii`, whose text says to write it in its ASCII form,
  as `idna`'s `to_ascii` does; no host is mapped for the caller. An
  origin is given only where RFC 3986 and the WHATWG URL standard find the
  same host, and a path with a dot segment or a `\` climbs out of any
  base, so a URL the two read differently is below none. An endpoint, a
  URL asked itself, may keep a query. `host_and_port` splits a URL's
  authority one way for every component that dials or matches a host:
  the host to its first `:`, or an address in brackets, and a port of
  decimal digits up to 65535, an empty one refused; `bracketed` and
  `unbracketed` read a host's brackets one way for every component that
  takes them off. `host::unrooted` reads a host without the one dot of
  its root, as every list of hosts is compared. `graphql_endpoint` writes
  the GraphQL endpoint beside a REST API, where its version would be: the
  base with the version segment the caller names taken off the end of its
  path, where it ends in it, and `graphql` below, so `/api/v4` answers at
  `/api/graphql` and the root of a host at `/graphql`; the version is
  looked for in the path alone. In TypeScript too. Vectors under
  `vectors/http/base/graphql/`.
- `Flow` is a conversation of several requests held as values, which `run`
  sends through any `Http`; a caller that sends in its own way answers it
  step by step. `oci` and `forge` are written as flows. Where nothing
  answered a request, `run` makes the flow's error through
  `Flow::unanswered`, which is `From<HttpError>` unless the flow tells it
  with what it knows of whom it asked.
- `poll`: a listing read back by a poll, a page at a time, to where the
  poll before stopped. A `Cursor` holds the `Validators` the first page
  last answered with (`ETag` and `Last-Modified`, each dropped where a
  request cannot carry it back), the mark (when the newest item read was
  made or last changed) and the ids seen, newest first, at most
  `remembered` of them. The first page alone is asked with the
  validators; a `304` to it ends the read and keeps the cursor, and is a
  refusal where the request carried none, as `Validators::unchanged` tells
  every client. A `ReadBack` weighs each page by every item, as `Stamped`
  (an id and an RFC 3339 time, if it can be read), and reads the next
  while no item is one the poll before had read: stamped before the
  mark, or at it with an id seen (a service writing whole seconds stamps
  two items of one second alike), or, where the item or the cursor has
  no time, an id seen. An item's id alone never says it was read where a
  time says otherwise, since an item keeps its id when it changes. A
  cursor that has read nothing reads the first page alone. A read stops
  at `most_pages` (one at least) or at a next page the caller does not
  follow, and is then cut where its last page held nothing read; the
  cursor moves all the same. A first page that is no success ends the
  read, and a later one cuts it and keeps the cursor as it was, since a
  cursor moved past the unread page would skip it. The next cursor keeps
  the first page's validators, the newest time read or else the mark it
  had, and the ids at that time, then the ids listed, in order, then
  those seen before, once each; the ids at the newest time are kept past
  `remembered`. The caller names each next page, so a listing is paged as its
  service pages it. A read stopped by an id read holds a listing ordered by
  time, newest first; a listing ordered otherwise (tags by name, or a
  listing held to what changed since the mark that lists items by when each
  was made) is read `whole`: every page up to `most_pages` whatever a page
  holds, a first poll's too, the first asked for with no validators, as
  neither an id read nor a first page unchanged says anything of the pages
  after it; it is cut where it stops before the end, and its `remembered`
  covers the most pages times a page's items where items have no time. A
  caller whose first page does say whether anything changed makes the read
  `conditional`, which asks it with them. An item changed after the mark is
  new whatever its id, so a caller announcing an item once for each of its
  states keeps its own record of what it announced. The read says whether an
  item is `fresh` to the poll (not read before, and asked once), whether a
  page `listed` an id, and makes what the poll found `Polled`: the items, the
  next cursor, and whether the read changed and was cut, which a caller may
  also `cut_short` where nothing proves the read reached what was read before.
  A `Cursor`'s and a `ReadBack`'s `Debug` show how many ids they hold, and a
  `Stamped`'s its time, never the ids, which may be a private feed's links.
  The TypeScript package reads the same, and its inspector prints the same.
  `vectors/http/poll/read/`.
- `reference`: a reference resolved against a base exactly as RFC 3986
  §5.2 resolves it, with nothing normalised, and any text split into the
  five parts of Appendix B. `hls` resolves its addresses with it, and
  `signature` splits a target with it. Vectors under `vectors/http/resolve/`.
  Each part is held to its grammar by `is_uri`, `is_uri_reference`,
  `is_iri`, `is_iri_reference` and `is_uri_template` (RFC 3986, RFC 3987
  and RFC 6570; `isUri` and its kin in TypeScript), which `schema`'s
  formats and an event's `source` and `dataschema` are read by; their
  texts are answered by `vectors/schema/format/`.
- `trace_context`: W3C Trace Context's first level, `SpanContext`,
  `TraceState`, `TraceId`, `SpanId` and `read_traceparent`, as `trace`
  carries them (its section says how each reads and refuses). They are
  values of HTTP's, so a message that carries a trace without making one,
  as a CloudEvent and a queue's message do, needs no tracer; their cases
  are `vectors/trace/`'s `context/`, `traceparent/` and `tracestate/`.
- `structured`: the field values of RFC 9651, read and written, as a list,
  a dictionary or an item, whichever the caller names. A text that is not
  wholly in the grammar is refused whole, and what a value holds is not
  printed.
- `PathTemplate`, a path such as `/notes/{id}`: a template is checked
  (outside its parameters only what a path segment holds as it is; no `%`,
  no dot segment, no empty segment but the last; each parameter named once,
  and parameters parted by text), matched against a path with its values
  named as the path writes them, and filled with values that
  `encode_segment` writes, below a base it cannot climb out of. `cassette`
  matches paths with it. `is_segment_value` says whether a value can fill
  a whole segment: not empty, `.` or `..`.
- The last segment of a `PathTemplate` may be `{+path}`, as RFC 6570 writes a
  value whose `/`s stay: it takes one segment or more, none empty but the
  last, and `.` and `..` never. Anywhere else it is refused as `rest`, and
  `PathTemplate::rest` names it. An `OpenAPI` path has no such parameter, so
  `contract` takes no template with one.
- `Capped` reads a body a piece at a time and refuses it once it is longer
  than the request reads, for the adapter that reads a stream, with a
  `TooLong` that names the limit; every adapter names the request's
  limit on the response it reads (`Response::within`).
  `Response::announced_length` is the length a `Content-Length` announces,
  which every adapter hands `Capped` before it reads a body, so a body
  announced as too long is not read and an answer that then breaks off or
  stalls is a `Response` with no body: none for `1xx`, `204` and `304`,
  nor beside a `Content-Encoding` or a `Transfer-Encoding`, and none where
  the lengths differ or one is not decimal digits within 64 bits. The
  TypeScript package reads it the same. Vectors under
  `vectors/http/announced/`.
- `cookie`: a `Set-Cookie` read as a user agent reads it and written as a
  server writes it, and a request's `Cookie` read and written, each value
  a secret; a `Max-Age` is 0 for none or less and capped at 400 days, as
  RFC 6265bis has it. Vectors under `vectors/http/cookie/`.
- `Jar` keeps the cookies responses set and writes a request's `Cookie`:
  by origin by default, each held to the scheme, host and port that set it
  (a `Domain` that would widen it keeps it, held to that origin), or by
  host as RFC 6265 does. Either way a cookie is checked as RFC 6265bis
  §5.7 checks one, and each refusal names its kind; a `Domain` the host is
  not within, or a public suffix, is refused in both. A one-label domain is
  always one; beyond it the jar reads the rules it is handed as the Public
  Suffix List's file writes them (`*.` wildcards, `!` exceptions, comments
  skipped, a Unicode name matched by its A-label through `idna`), held in
  sets. The `psl` feature carries the list, recorded by its day and
  refreshed by `data/regenerate.py`, which the pins run names when it is
  behind; the TypeScript package carries the same file as
  `publicSuffixList()` of its entry `./psl`, and the PHP extension takes it with
  `public_suffix_list: true`. Expiry is read on a
  `Clock`, never past 400 days. It holds 50 cookies per origin or domain
  and 3000 in all, RFC 6265's minimums, and the one used longest ago goes
  first. Values are secrets. The TypeScript package answers
  `vectors/http/cookie/jar/`.
- `IdempotencyKey`: printable ASCII and spaces within, up to 255 bytes,
  with no `"` first, so that a bare key never reads as a quoted one,
  written bare, read bare or quoted; `Request::idempotent` makes a request
  repeatable.
- `Authorization` reads a request's one field, its scheme in any case,
  and `Authorization::basic_header` writes the one `Basic` value a client
  sends (RFC 7617): a user that holds a `:`, or either part holding one
  of ASCII's control characters, is refused, and the encoded pair is a
  secret shown by the password's name.
- `Target` holds a request-target to the one normal form every reader
  agrees on. `QueryReading::AsWritten` leaves the query as its client wrote
  it, as `?x=a|b` and `?ids[]=1` are: each byte `!` to `~` but `#`, so no
  control byte, no blank, no fragment and nothing past ASCII, and no name
  that holds a `%`. The path is held to the same form either way.
  `vectors/http/target/read/`.
- `percent`: one encoder, a lenient and a strict decoder, in every
  language; it writes a form's value as the WHATWG URL standard does. A
  set that keeps `%` keeps an escape already in the text, a `%` and two
  hexadecimal digits in the case they are in, and writes a `%` that
  starts none as `%25`, so a text escaped in part is not escaped twice.
- `form`: a form's body, or a query written as one, read as the WHATWG
  URL standard reads `application/x-www-form-urlencoded`: a `+` is a
  space, an escape its byte and a `%` that starts none itself, what is
  then no UTF-8 is U+FFFD, a field without `=` has an empty value and
  nothing between two `&` is no field. It is read within a
  `form::Limits` of bytes, checked before anything is read, and fields, a
  mebibyte and a thousand by default, and each value is a secret. A
  field named twice is kept twice, in order, as a header is; where one
  value is asked for (`get`) a name given twice is refused as `repeated`,
  as which is meant cannot be told, and `repeated` names the first, for
  a caller that refuses the whole form. In TypeScript too. Vectors under
  `vectors/http/form/`.
- `multipart`: a form posted as `multipart/form-data` (RFC 7578), read
  whole from a body, or from a `Capped` one, between the lines of a
  `Boundary` checked as RFC 2046 writes one. A line ends in CR LF, and
  after a boundary comes a line's end or the `--` that ends the body:
  padding there, and a boundary after the last, are refused, so no two
  readers split a body differently.
- It is read within `multipart::Limits`: the body's bytes, its parts,
  and of each part its headers, its content and its name, 32 MiB, 1000,
  8 KiB, 32 MiB and 256 bytes by default. Each refusal is its kind, the
  byte of the body and the part: `too_long`, `unopened`, `delimiter`,
  `after_close`, `too_many`, `header_too_long`, `header`, `disposition`,
  `name_too_long`, `part_too_long`, `unclosed` and, for `get`,
  `repeated`.
- A part's name and its file's name are a stranger's text, kept as sent:
  a quoted one is read as a browser writes it, `%22`, `%0D` and `%0A`
  alone decoded. `safe_name` answers a name whole where it is one
  segment of a path, and takes nothing out of one. A parameter with a
  `*`, the `filename*` of RFC 8187 among them, refuses the part, as RFC
  7578 has no form send one. In TypeScript and PHP too. Vectors under
  `vectors/http/multipart/`.
- A TypeScript package reads as the crate reads: an HTTP date, the wait a
  `Retry-After` asks for, a rate limit and its wait, a refusal's kind, a
  structured field's dictionary, a host name, a base and an origin, and a
  reference resolved.
  `oauth` and `forge` hold the URL a credential is sent to to a `Base`
  in every language. Vectors under `vectors/http/`.
- `host::special_use` answers the name of IANA's special-use domain
  registry, or `internal`, that a host is or is under, and
  `host::customary` the same of `lan` and `localdomain`, from
  `data/special-use.txt`, which `regenerate.py` writes with the
  registry's date. Its cookie jar's test of a host that ends in a number
  and `Base`'s loopback list read no address through `ip`: they are
  looser than a strict reader on purpose. Vectors under
  `vectors/http/host/special/`.
- With its `http` feature, a server built on the `http` crate hands its
  requests and answers through: `Request::from_http` reads a request it
  received, its URL put together from its target, its `Host` and the
  connection's scheme as RFC 9110 §7.1 does, and refuses by its kind a
  method none of the six names, a target that is no path, a request
  naming no one host (none, two, one that cannot be read, or a `Host`
  naming another origin than the target) and a login; `expose_http`
  hands a `Request` or a `Response` back as that crate's, each secret
  value marked sensitive; and a response or headers it received are read
  as received ones. A header's bytes are read as the characters of their
  own numbers, as Fetch reads them, so a value past ASCII goes back as the
  bytes it came as. Rust's alone, with no runtime.
- `range` reads and writes a `Range` and a `Content-Range` as RFC 9110
  §14 has them, in bytes alone, every position in 64 bits, a `Range`
  read with no more than 100 ranges and each refusal named by its kind
  and byte. A whole of known length answers a `GET`'s one `Range` with
  its one part (206), several parts or none that reads with the whole
  (200), and a range none of it is in with 416 and its length: a server
  writes no multipart answer, so no list of ranges, overlapping or
  repeated, makes an answer longer than the whole. `range::received`
  holds what came back to the range asked for, so a reader that seeks is
  never handed the whole, or another part, as the part it asked for. In
  TypeScript too, and through the C ABI, which carries this part of the
  crate alone, as `lunarlight_http_*`. Vectors under `vectors/http/range/`.
- `coding::choose` answers which of the codings a server has an answer in
  the client takes best, by its `Accept-Encoding` (RFC 9110 §12.5.3), or
  that it takes none. The server names every one it has, `identity` among
  them, and its order parts those the client weighs the same.
- `identity` that nothing names is taken last, and `identity;q=0`, or
  `*;q=0` alone, refuses it. A request with no field is answered with it
  where it is offered. An entry not written as one is passed over, and so
  is every one after the 32nd.
- `coding::vary` names the header a choice was made by in `Vary`, once, and
  belongs on every answer that might have been another. `coding::weakened`
  is the `ETag` of an answer whose bytes were changed on the way out, weak,
  as a strong one is of one set of bytes. In TypeScript and PHP as in Rust.
- `proxy::client` is the client a request came from: the address that
  connected where it is no proxy in the caller's trusted `ip` ranges, and
  otherwise the list of the one header the caller names, `Forwarded`
  (RFC 7239) or `X-Forwarded-For`, read from the right while each address
  is trusted, the first that is not being the client. An entry that
  cannot be read, `unknown` or an obfuscated node stops the walk at the
  hop before it, as anything left of it may be anyone's. `Forwarded`'s
  `proto` and `host` come with its address. `proxy::end_to_end` drops
  the headers of one connection: `Connection`, `Keep-Alive`,
  `Proxy-Connection`, `TE`, `Transfer-Encoding`, `Upgrade`, `Trailer`,
  the proxy's credential and challenge, and every header `Connection`
  lists but those `proxy::END_TO_END` names, which a server decides by
  (`Authorization`, `Cookie`, `Host`, `Forwarded`, the `X-Forwarded-`
  headers, `X-Real-IP` and the `Content-` headers of the body): no client
  strips them by listing them. In TypeScript too. Vectors under
  `vectors/http/proxy/`.
- `local::Listening` guards an API on this machine against a page that rebinds
  a name to it: `admits` holds a request's one `Host`, and its `Origin` where
  it has one (`http` or `https` and an authority alone, never `null`), to the
  names it answers to at its port, refusing by the kind `host` or `origin`.
  Loopback's names (`localhost` and every name under it) and addresses answer;
  offered past the machine, any address answers too, as an address cannot be
  rebound; each name the caller gives answers anywhere. A port left out is the
  scheme's. Held `strictly`, `127.0.0.1` and `[::1]` are the only loopback
  addresses that answer, as they are written, beside the names, and no port is
  ever left out.
- A request with no `Origin` is refused as `origin` where its
  `Sec-Fetch-Site` (Fetch Metadata) says `cross-site`, as a browser's
  navigation or image of another site's page does, and let through where
  it has neither, as a script or a command-line client has. `admits_host` and
  `admits_origin` ask for one of the two alone: behind a proxy that writes the
  `Host`, or where a service's own CORS lets pages of other origins past. An
  `Origin` held alone stops no rebound name. `local::stays_here` tells a URL
  of this machine's own, which a client that is offline asks. In TypeScript
  and PHP too; `vectors/http/local/`.
- `SecurityHeaders` are what holds a browser to what an answer is meant
  for: a Content-Security-Policy (CSP 3), `Strict-Transport-Security`
  (RFC 6797), `nosniff`, a referrer policy and who may frame a page. The
  strict set is the default, and a part is left out by its name. A policy
  is written from typed parts, a source a keyword, a scheme, a `HostName`,
  a SHA-256, SHA-384 or SHA-512 digest or the answer's `Nonce`, so no
  text ends a directive.
- A policy may also say `upgrade-insecure-requests`,
  `require-trusted-types-for 'script'`, `trusted-types` and `report-to`,
  each name held to its grammar and refused by the kind `name`. Its own
  `frame-ancestors` stands aside where the headers say who may frame a
  page, and is written where that part is left out.
- Beside the strict set a caller says `Cross-Origin-Opener-Policy`,
  `Cross-Origin-Resource-Policy`, `Permissions-Policy` (each feature used
  by nobody, by its own origin and hosts over TLS, or by anyone) and
  `Reporting-Endpoints`; each is a part left out by its name. The strict
  set says none of them, as `same-origin` of either cuts off a sign-in's
  window or an asset served across origins.
- The strict set's referrer policy is `same-origin`: it tells another site
  nothing, and a page's own form keeps its `Origin`, which Fetch has a
  page of `no-referrer` send as `null`.
- An answer over plain HTTP is written no `Strict-Transport-Security`.
  Who may frame a page is one choice, written as `frame-ancestors` and as
  `X-Frame-Options` where that can say it. In TypeScript and PHP too.
  Vectors under `vectors/http/security/`.
- `quota` writes `RateLimit-Policy` and `RateLimit` by the version of the
  IETF draft that `quota::DRAFT` names, its one place: what a limit allows
  and what is left of one. A window is in whole seconds, rounded up, and a
  limit is named once whatever its case. In TypeScript and PHP too.
  Vectors under `vectors/http/quota/`.
- `Retirement` writes `Deprecation` (RFC 9745), `Sunset` (RFC 8594) and
  the `Link`s to a successor and to the notice, refusing by the kind
  `moment`, `order`, for a route that goes before it is deprecated, or
  `target`. In TypeScript and PHP too. Vectors under
  `vectors/http/retirement/`.
- `CacheControl` is a `Cache-Control` of typed directives (RFC 9111), each
  once and none contradicting another, refused by the kind `empty`,
  `repeated` or `contradiction`. A time past 2^31 seconds is written as
  that. `unshared` is the same for one client's own cache. What an answer
  varies by is `coding`'s `vary` to write.
- `Conditions` weighs the conditions of a request against the `Revision` a
  server has, by its `EntityTag`, given or made of a body's SHA-256, or the
  second it last changed, in the order RFC 9110, section 13.2.2 gives:
  `holds`, `not_modified` or `failed`.
- A time that cannot be read is passed over. A list of tags that cannot be
  read is passed over by a `GET` or a `HEAD`, and fails any other method:
  a client that means to change one version changes no other.
- Both are in TypeScript and PHP too. Vectors under
  `vectors/http/cache-control/`, `entity-tag/` and `conditions/`,
  and of `write_http_date`, the date a header holds, under `date-write/`.
- `session::Session` keeps a session with one service, and `signed`
  wraps a `Flow` so each request it asks for carries it: the cookies the
  service sets, kept in a `Jar`, and the token where the session rides
  in a header. `signing_in` sends the caller's sign-in before the first
  request, and again where a request is refused with 401; `handed` keeps
  the id a 409 names in its header. `refused_with` names another status.
  A refused request is sent once more after the session is opened again,
  and a second refusal is the flow's; a flow refused for a session
  another flow has opened again since sends with that one, and opens
  none. A session signed in to again is a new one: the cookies the
  sign-in before it set are let go from the jar first, as `forget` lets
  them go, so neither the sign-in nor any request after it carries the
  id the service refused, and a service that keeps the id a sign-in
  arrives with binds nothing to it. A sign-in answered with no 2xx, or
  an answer that opens no session, fails the flow as a `SessionError` of
  the kind `refused` or `unopened`, with its status. A token is bound as
  it is read (`only_to`) to the sign-in's host, or the host that first
  handed it, or the hosts `for_hosts` names, over plain `http` too only
  where it was read over it: a request a flow asks for elsewhere carries
  it bound, so `Request::misdirected` refuses it loudly, and a refusal
  from another host is the flow's and hands no token. Nothing is sent
  from it: it is sans-IO, as a flow is. In TypeScript too. Vectors under
  `vectors/http/session/`.
- The extension's `Lunarlight\Http\…` carries `http`'s values over its
  crate and answers every case of `vectors/http/`. `Headers`
  holds each value as a `SecretText`, and a text it is given as a
  received one is held, a secret but in one of the standard shown ones; an
  `Authorization`, a `Credential`, a `SetCookie`, a `Jar` and a `Form`
  hold theirs as `secret`'s secrets, show their names and their
  redactions alone in a dump, cannot be serialised, take them as a
  `SensitiveParameter`, and hand them over only as a `Secret` or a
  `SecretText`, whose `expose()` gives the bytes. A `Jar` is told the
  time by the clock it is given, the extension's or PSR-20's, at each
  call. A byte's position and a range's length are their decimal digits,
  as a 64-bit position is past PHP's integers. A `Request` holds its URL
  as a `SecretText` and a body it is given as a `Secret` sealed, and a
  `Response` hands its body over as a `Secret`; each shows its method or
  status, its header names and its body's length alone. A wait is whole
  milliseconds, and a poll's times are RFC 3339 timestamps to the
  nanosecond. A `Session` is opened over a `Jar`, which keeps its
  cookies from then on, and runs a `Flow`, an interface the application
  implements, sending each request through a callable it is handed, which
  answers a `Response` or throws an `HttpError` where nothing did: the
  extension sends nothing, and a request no client sends is refused
  before it reaches the callable. `Polled` is not carried, as PHP keeps
  a page's items itself and asks `ReadBack::fresh()` of each. Each
  refusal is an exception of the crate's error and the enum of its kind,
  named as in every language, which implements `Problem\Explain` where
  the build carries `problem`.

## L1 `lunarlight-socket` (Rust + TS, ext)

- A secret bound to hosts is held to them on a socket too.
  `Handshake::misdirected` judges the handshake's web URL through
  `http`'s `Request::misdirected`, and `Handshake::unsendable` refuses
  one that would take a bound secret elsewhere. What is written once
  the socket is open goes to the host the handshake was held to.
  `Dial::writing(secret)` tells a dial what its protocol writes once it
  is open, by name and hosts alone, and `Dial::misdirects` names the
  first that may not go there. `Dial::misdirected(secret, secured)`
  answers for a secret a protocol learns of after it dials.
- The ports a connection is made through, beside the one a request is sent
  through: `Dialer` makes a `Stream` to where a `Dial` says, and
  `WebSockets` opens a `WebSocket` as a `Handshake` says. Each is a
  service that hands out a connection, boxed as its twin, and each
  connection is a port of `port!`'s connection form (`Send`, `&mut self`).
- `Dial::tls(host, port)` is secured from its first byte and
  `Dial::plain(host, port)` opens plain and may be turned to TLS in place
  with `Stream::start_tls`. The host is a `HostName` or an address written
  as one is, IPv6 with or without its brackets; `127.1` is neither, and
  port 0 is refused (`DialError`). `addresses` is what `egress` checked,
  and the only addresses the connection may be made to; TLS checks the
  certificate for the host's name all the same.
- A `Handshake` is written as a request is: its URL and its headers'
  values are `SecretText`, it offers sub-protocols, and it reads no
  message longer than `most` (16 MiB by default); a longer one closes the
  socket with `1009`. A `Received` is text, binary, `Heard` (a ping or a
  pong, the ping answered by the socket) or `Closed` with its code, and
  its `Debug` shows a message's length alone.
- A handshake's URL is read once, by `Handshake::place()`, for every
  adapter and for the policy in front of them, so all read the same host:
  `ws` or `wss` in any case followed by `//`, no user, a host (IPv6 in
  brackets), a port of decimal digits up to 65535, and a path and query of
  visible ASCII, the fragment never sent. Anything else is a `PlaceError`
  (`scheme`, `user`, `host`, `port` or `target`). `web()` is the `http:`
  or `https:` URL the socket shares a host and a port with, its secrets
  where they were, and `at_web(url)` the handshake to the socket URL a web
  URL spells. `unsendable()`, which every adapter asks before it opens
  anything, refuses a sub-protocol or a header's name that is not a token,
  a header's value that is no field-value, a header the protocol
  writes itself, and a secret over a socket that is not secured unless
  the handshake allows cleartext (`exposes_secret()`).
- Every connection keeps four promises: a read is cancel-safe, nothing is
  read ahead (so `start_tls` refuses where bytes wait unread), a secret
  leaves only through a write, and its words hold none.
- A connection fails with a `SocketError`: an `UnansweredKind`, a place, the
  dial's host and port or the handshake's URL without its secrets, and a
  reason that passes through `HttpError::new`. A request over it fails with the
  `HttpError` it converts into, and PHP throws that one.
- `Guarded` writes no secret over a connection that is not secured unless
  its dial or handshake allowed cleartext, whatever the adapter; plain
  text goes through, so a protocol can greet and ask for TLS.
- No port has a timeout but the opening's. A protocol waits by its
  caller's clock, racing a read against its timer with `port::first`.
- `frame` reads a server's WebSocket frames and writes a client's, with
  no connection of its own, for every adapter that speaks WebSocket over
  bytes it reads itself. `Frames` takes the bytes a read brought and
  answers what arrived whole (text, binary, a ping with its payload, a
  pong, a close with its code) or a `FrameError`, which closes the socket:
  `1002` for a frame RFC 6455 does not allow a server (a masked one, a
  reserved bit or opcode, a fragmented or long control frame, a
  continuation of nothing, a message begun inside another, a length not
  written in as few bytes as hold it, a close code that is never sent),
  `1007` for text that is not UTF-8, failed as soon as a byte can begin no
  character, and `1009` for a message longer than `most`, refused by its
  frame's head before its bytes are held. Nothing is read after a close or
  a fault. `frame(opcode, payload, key)` writes one whole frame masked
  with a key the adapter draws for it, and none for a control frame over
  125 bytes; `sendable` and `closing` say which codes a close carries.
  Every buffer that held a message is wiped as it is done with, a growing
  one included, and a frame written is wiped when dropped.
- `Session` is one side of a WebSocket after its handshake, `client` or
  `server`, sans-io. What is sent is queued whole, `unwritten()` is what the
  connection takes next, and `step()` says what a receive does: write, read, or
  answer. It answers a ping before it is received, echoes a close, closes a
  broken frame with its code, and sends nothing after a close but the answer
  to a ping, until the other side's close came. Every receive
  after the end answers the code the socket closed with first.
- Any wait around a `Session` may be given up on. A client finishes the frame it
  gave up sending, so the same message sent again may come twice, and refuses
  one where more than `most` bytes would wait; a server is `torn` by it and lets the connection go, as a
  client that takes nothing would hold it. Time is the adapter's: `silent()`
  pings a side that says nothing, and fails where it said nothing since.
  `egress-tokio` and `moth-hyper` are the loops around it, and
  `vectors/socket/session/` holds its steps.
- What each refusal says is a message of the crate's catalog, and what is wrong
  with a frame that breaks the protocol, `frame::Broken`, one within it.
- The TypeScript package carries the values: `Frames` (a client's reader
  and, with `Frames.fromClient`, a server's), `frame`, `unmasked`,
  `sendable`, `closing`, `Handshake`, `Place` and `Dial`. A Worker's
  `WebSocket` is the host's, so it carries no port. Every language
  answers `vectors/socket/` but its `session/`: frames read whole, a byte
  at a time and cut in two, frames written, close codes, places, dials
  and what a handshake cannot send.
- The extension carries the same values under `Lunarlight\Socket\`, the
  writers as `Frame::masked()` and `Frame::unmasked()` and the close codes
  as `Close::sendable()` and `Close::payload()`, and `Received`, what its
  WebSocket answers (ADR-0013).
