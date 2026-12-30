# Lunarlight — specification, Moth's requests

Part of [Moth's specification](moth.md), which says what an application
is made of and what every request passes through; this part says what an
application adds to that of its own: routes in groups, a fallback,
middleware, its own words for a refusal, a page's forms, and the
redirects and files a handler answers with; and what a test asks of it.

## Groups

- `App::group` adds routes under a `Group`: a prefix, and what holds a
  request to a route of it, guards, rate limits and middleware. A prefix
  is written as a template is, with no `/` at its end, and may hold
  parameters; an empty one is a group that shares no prefix.
- A route's template inside a group is the prefix and its own. Its own
  is empty, for the prefix's own path, or starts with `/`.
- A group inside a group adds its prefix after the outer one's, and
  holds a request once the outer one let it past. The whole prefix is
  held as one template, so two groups do not name one parameter.
- The table is flat. A group is a way of writing routes, and a host, a
  log line, a watch and the contract each see the whole template. Every
  builder that adds a route adds it to the group it is called in: a
  webhook, a stream of events, a socket, a health route.
- A prefix that is no template or ends with `/`, and a template inside a
  group that starts with no `/`, is refused as `template`, a prefix
  before any route is added.

A group's guard is a function of what the `http` crate holds of a
request, its extensions among it, that lets the request past or refuses
it. It does not wait, as an extractor does not: who sent a request is
found by an admission, and read from the extensions, where `Group::wired`
says that the group reads it.

- What a group holds a request by is given before its routes are added,
  so no route is added ahead of it.
- The groups are passed in order, the outermost first, each whole: its
  guards in the order they were given, then its rate limits, then its
  middleware in the order it was given. The first that does not let a
  request past answers it.
- A group is passed once a route of it is found, each admission it reads
  ran and each `Before` of the application let the request past, and before
  the handler's extractors.
- A path under the prefix that no route matches is the fallback's, or
  `404`, and one routed for other methods `405`; none is asked of a group.

A group's rate limits are `RateLimits`, as the application's are: token
buckets in a store every instance shares, each limit with its subject
and whether it fails open or closed.

- A request is counted after the group's guards, so one a guard refuses
  costs a limit nothing, and before its middleware, so one past a limit
  is not worked on.
- The admissions ran, so a subject may be the account one of them found,
  named by `Group::wired`. A subject that is not named finds nobody, and
  the log says that the limit may hold nobody.
- Each route has buckets of its own. A subject is counted under the
  route's template, written with its length before it, so no path a
  request writes reaches a fresh bucket and no subject of one route
  reads as another's.
- A limit that cannot be counted does as its `Fails` says, and its line
  in the log carries the request's id.
- A request costs one, the application's limits and a group's alike. A
  handler that finds it to ask for several things, as a batch does, counts
  the others by the same limits with `Incoming::costing`, before it begins.
  What the application's limits took stays taken where a group's refuse.

## The fallback

`App::fallback` takes one handler of every path no route's template
matches, whatever the method. `App::has_fallback` says whether there is
one, as `App::routes`, which lists templates, does not.

- It is behind what a route is: the guards, the body limit, a preflight
  and the rate limits, and then each admission it reads and each `Before`.
- A path routed for other methods alone is a route's still, answered
  `405`.
- The path is as the client wrote it. It may hold a `..`, encoded or
  not, be the `*` of an `OPTIONS *`, or be empty, so a handler that finds
  a file or a service by it checks it first.
- A watch is told of no route, so no path a client wrote is the label of
  a metric. The log line names the path, through the redactor, as that
  of a `404` does.
- It has no template and no parameter, `Incoming::template` answers
  none, and it is declared to hold no connection.
- A second one is refused as `fallback_repeated`, and one inside a group,
  whose prefix and guards it would not be held to, as `fallback_grouped`.

## Admitted before a route

`App::admitting_first::<E>(open)` takes an extractor `E` of each request
before a route is looked for. Where it cannot be taken, its refusal answers,
the same for a path that is there, one that is not and a method a route
lacks. It is off unless the application chooses it.

- **What it costs.** The admissions `E` names run for every request, so the
  store or the verifier is asked for each stray one. The rate limits are
  asked first.
- **Where it sits.** After the guard of where a request was sent, a preflight
  and the rate limits; before the body limit, the route, the other
  admissions and each `Before`. The limit of a body is its route's, so it is
  asked once the request is let in. An admission that ran does not run again.
- **What is open.** `open` is a list of path templates it is not asked of:
  the sign-in and a probe, say. A template opens every path it matches,
  routed or not.
- **What it reads.** The request's head and what the admissions put beside
  it. An `E` that needs a body, a parameter or what middleware gives is
  refused as the application starts.
- **What it does not hide.** A host waits for a body its route reads whole
  and not for one read piece by piece, so who holds a body back tells the
  second from the rest. How long an answer takes is not evened out.
- A request a host hands past the router with `App::admit` is held to it.

## A refusal the application writes

`App::refusals` takes a function of a refusal that answers it with a
response of the application's own, such as a page, or with none. A
refusal it answers none for is answered under its code, or as a problem
of none.

- It is asked of every refusal, the core's, a handler's and a feature
  crate's, with the `problems` part on or out. It is handed the refusal,
  the request's head as far as it came, with what each admission that ran put
  beside it, and who [reads its answer](#the-language-of-an-answer) where the
  application finds their language. The body is not handed over.
- The pipeline puts in the answer what a client needs whoever writes
  it: the `Allow`, the `Retry-After` and a feature crate's headers, such
  as a challenge, each in place of any the answer names, and every value
  of one; and the request's id and what CORS says of it.
- The answer to a `HEAD` has no body.
- The refusal's kind and sentence are logged whatever answers it, at the
  level of the refusal's own status, so a fault of the application's is
  an error in the log under any page. One answered under a code is logged
  by that problem as well.

## The language of an answer

A refusal of the core's is a message of its catalog: an id with its
arguments, whose English is its sentence. A problem document of no code has
it in its member `message`, as `{"detail":{"id":…,"arguments":{…}}}`, and one
of a code has all three of its sentences there.

`App::readers` takes a `Readers`, which finds who reads the answer to each
request. The core knows English alone, and names no feature crate:
[`moth-locale`](moth-locale.md) gives one.

- It is asked once, before the request is routed or held to a guard, so a
  misdirected request's refusal is told in its reader's language too.
- A `Reader` names its languages, the nearest first, and puts a message into
  one of them. An answer is tried whole in each: its title, its sentences, its
  remedies and steps, and the problems that led to it. Where none has all of
  it, all of it is in English.
- `Content-Language` names the language, but where a title is no message: a
  code that names no `title_id`, or a status no refusal is usually answered
  with. The place of a remedy is the same in every language.
- The headers the language was found by are added to the answer's `Vary`. The
  log is in English.
- A feature crate gives its refusal as messages by `FeatureRefusal::saying`.
  One that gives texts, by `explained`, is read in English.

## The form of a problem

`App::wire` takes a `Wire` of `problem`'s, which writes each problem for
whoever called: `Rfc9457`, the problem document, until an application hands
over its own.

- It is asked for a handler's problem and for a refusal that has a code. A
  refusal of none stays a problem document of `about:blank`.
- The status, the `Retry-After`, a refusal's own headers and the log are the
  pipeline's in every form.
- A [contract](moth-contract.md) says that errors are problem documents, so an
  application with another form publishes one of its own.

## A body that was not read

A host that read a request's head and could not read its body whole says
so with an `Unread`, from its `HostBody` to `App::answer_from` or with the
head to `App::answer_unread`. The `Unread` says why: `Late`, refused `late`
(408), or `Broken`, refused `broken` (400). No handler, no admission and no
`Before` sees the request.

- The guard of where a request was sent is asked first, and then the
  body limit, by the `Content-Length` alone.
- It is refused before a preflight is answered, as a preflight that was
  not read whole lets nothing in.
- It is refused before the rate limits, and takes nothing from them, as
  a body past the limit is and does. No limit is got past by it, as no
  handler is reached. A client that breaks off its bodies costs the
  limits' store nothing, and takes from no other's bucket.

## A body that goes by in pieces

A body is read whole before its handler runs, and an answer held whole
before it is sent, unless the handler takes them otherwise. A `BodyStream`
is the request's body, asked of the host a piece at a time once every guard,
limit and admission let the request in. An `AnswerStream` makes `Pieces`,
an answer whose `PieceWriter` is written to while it is sent.

- **Each end waits for the other.** A handler that reads slowly holds its
  client back, and a client that reads slowly holds back what writes to it:
  a writer waits while as many pieces wait as the handler said.
- **A size and a time.** `Limits::reading` and `Limits::writing` hold each
  to `StreamBounds`, 64 MiB in five minutes unless the application says. A
  handler holds one body to less with `at_most`.
- **An answer that broke off looks so.** It is whole once its writer says
  `end`. Dropped before, by a fault, a panic or its time, the host breaks the
  connection off, and a line of the request's says why.
- **A client that goes** drops what writes its answer, and the body with it.

| The body of a request | `BodyFault` |
|---|---|
| says it is past the bound | `too_large` (413), before the handler |
| goes past the bound | `too_large` (413) |
| takes longer than it may | `late` (408) |
| breaks off | `broken` (400) |
| ends before its `Content-Length` | `body_shorter` (400) |
| goes on past it | `body_longer` (400) |

A fault is the answer of the piece asked for, and of every one after it. A
host's own server may see that a body is not as long as it said before the
handler does, and answers `broken` or closes the connection.

What needs a body whole cannot stand beside a `BodyStream`: a JSON document,
a form, a webhook's signature, the fingerprint of an `Idempotency-Key`, a
CSRF field, a message of MCP's. Each says so in its `wiring`, by
`Wiring::whole_body`, and an application whose route takes both
[does not start](moth-wiring.md). Nor does one whose answer is to be given
again and is written in pieces.

A stream of events is written through the same pipe, and is not held to a
size or a time: it is meant to last, and its host is one that
[holds connections](moth.md#streams-and-connections).

## Middleware

`App::before` takes a `Before`: what an application of its own does with
each request before the handler runs. It lets the request past, perhaps
with more put beside it in its extensions, or answers it in the handler's
place, and may wait.

`before_fn` makes a `Before` of a function that does not wait.
`Group::before` takes one for the routes of a group alone.

Where it is asked is fixed:

1. The guard of where a request was sent, the body limit, a preflight
   and the rate limits hold the request, and then what the application
   [admits first](#admitted-before-a-route).
2. A route is found for it, or the fallback is to answer it; one answered
   `404` or `405` is asked of no middleware.
3. Each admission that is read puts beside it who sent it.
4. Each `Before` is asked, in the order the application took them. The
   first that answers ends it: no later one is asked.
5. The check of a connection the host holds, each group of the route,
   the handler's extractors and the handler follow.

It sits after everything the application holds a request by, so it takes
none of it out, and after the admissions, so it reads who sent the
request where its `Before::wiring` says so. A request refused in the first
two steps costs it nothing.

What it answers with is written by the pipeline as a handler's answer
is: a refusal as a problem, with the request's id, what CORS says of it,
its line in the log under its route's template, and each watch told how
it ended. The answer to a `HEAD` has no body.

A request a host hands past the router with `App::admit` is asked of
each `Before` too, after its admissions, and one that answers it is the
response `admit` fails with.

## A feature crate's refusal

A feature crate hands the core a refusal of its own kind and status, its
sentence, its component's reason for the log, the headers its answer
carries, such as a challenge, and how it explains itself. It is answered
as `about:blank` or under the code the application names for it, which
names one by the crate's own value, and logged as a refusal.

It may carry members of its problem document, each a name and a JSON
value, as RFC 9457 names an extension member. They are written after the
document's own, in a document of no code and in the application's own
problem alike. A name the document writes itself, one given before and one
that is no letter and then letters, digits and `_` is refused as it is given,
as `MemberRefused` says.

A member is for whoever sent the request. The refusal's line in the
log, its `Debug` and its `Display` hold none.

## Forms

A `Form` body is taken from a request whose one `Content-Type` is
`application/x-www-form-urlencoded`, read strictly through `http`'s
form reader within its bounds, and then into the application's type: a
number from its digits, a list from every value of a name, an `Option`
none where a field is sent empty.

A `Multipart` body is taken from one whose `Content-Type` is
`multipart/form-data` and names one boundary, read through `http`'s
reader of RFC 7578 within the limits the application sets beside its
body's. A file's name is a stranger's text, and is one segment of a
path only through `safe_name`.

Each refuses as a feature crate's refusal does: `form` (400, and 413
past a bound), `form_unfit` (422), which names the field where the
application's type names it, and `multipart` (400, and 413 past a bound
of the body's or a part's bytes).

## Redirects and files

A `Redirect` answers `303`, or `302`, `307` or `308` by name, with its
place in `Location`. The place is a path that starts with one `/`, or an
`http` or `https` URL at an origin the application's `Destinations`
list.

A `\`, a space, a control character, a character past ASCII, a path that
starts with `//`, a login and an origin not listed are each refused as
the redirect is made, as `redirect` (400), so none is sent.

A `File` answers bytes with their media type, their length and
`X-Content-Type-Options: nosniff`, and its name as RFC 6266 writes one:
a `filename*` as RFC 8187 encodes it beside a `filename` of ASCII. It
says its version by an `ETag`, strong or weak, and a `Last-Modified`.
One that cannot be made is refused as `file` (500).

`File::written` is a `File` of a length whose bytes are written as they are
sent, through an `AnswerStream`, so none is held whole. It is handed the first
byte asked for, and an answer it does not end whole breaks off. One longer than
`Limits::writing`, or a part that is, is refused as `file` before its head.

A handler that takes `FileAsked` answers what a `GET` or a `HEAD` asks
of a file, in the order RFC 9110, section 13.2.2 gives:

- a `412` to an `If-Match` or an `If-Unmodified-Since` that is for
  another version;
- then a `304` to an `If-None-Match` or an `If-Modified-Since` of the
  version the file is, with its `ETag`, or its `Last-Modified` where it
  has no tag.

The same answers one range of a `GET` through `http`'s `range`, `206` or
`416`. Several ranges, one that cannot be read and an `If-Range` that
does not name the file are answered the whole: it names the file by its
strong tag, or where it has none by the very second it was last changed at.

## How long an answer is kept

`Cached` puts `http`'s `CacheControl` on a successful answer, with the
version it is, a `Revision` the handler knows or a tag made of its body,
and what it varies by in one `Vary`. Handed the request's `Conditions`, it
answers a client that holds the version a `304` with every header of the
`200` that says nothing of a body, and one that asks for another a `412`.

`precondition` holds a change to the version it is for, refused as
`precondition` (412). A `File` weighs the same conditions by the same code.

What an answer says is held to whose it is:

- One to a request an admission let in, which it says by `mark_admitted`,
  is `private, no-store` unless its handler writes a `Cache-Control`.
  `moth-auth` says it of a bearer token and of a session that held.
- One that sets a cookie is kept by no cache several clients share: a
  `Cache-Control` its handler wrote is made `private`, and without one, or
  with one that cannot be read, it is `private, no-store`.
- One whose handler took the nonce is `no-store`.

The headers that tell a server's own cache otherwise, `CDN-Cache-Control`
among them, are taken from the last two.

## An answer that is packed

An answer is packed with `gzip` for a client whose `Accept-Encoding` takes
it, chosen by `http`'s `coding`. The part `compression` of the pipeline does
it, on as each is, over what every other part wrote: a host does nothing for
it, but for one whose platform packs, which says so.

- **What gains by it.** A body of at least 1024 bytes, which
  `App::compression` changes, of text, JSON, XML, JavaScript or WebAssembly
  by its `Content-Type`. One with a `Content-Encoding`, a `Content-Range` or
  a digest of its bytes is left as it is.
- **What it says.** Each answer that would be packed for another client
  varies by `Accept-Encoding`. A packed one has a weak `ETag` and offers no
  ranges, and the `304` that stands for it says the weak tag. A part of a
  file is always one of its plain bytes.
- **A `HEAD`** is told what its `GET` is told, its length among it.

What is packed tells by its length whether a page repeats what a client
sent, and so a secret that stands beside it (BREACH). The core packs only
what is sure to hold no client's secret:

| An answer | Packed |
|---|---|
| to a request with no `Cookie` and no `Authorization`, that no admission let in | yes |
| whose `Cache-Control` is `public` | yes, whoever asked |
| whose `Cache-Control` is `private` or `no-store`, or cannot be read | no |
| that sets a cookie, or has a `Nonce` | no, as it is one of those |
| any other, to someone known | no |
| in a `Packed::holding_no_secret` | yes, whoever asked |
| in a `Packed::never` | no |

A client that is to send its tag back in an `If-Match` is given a strong
one, which `Packed::never` keeps: a weak tag matches none there.

`Group::idempotent` keeps the plain answer, and one given again is never
packed. A stream, and an answer written in pieces, is sent as its handler
writes it.

## A request sent again

`Group::idempotent` carries out a change once for each `Idempotency-Key`,
as draft-ietf-httpapi-idempotency-key-header-09 describes it, over
`store`'s `Once`. It is asked last, inside every group's guards, so who may
no longer have an answer is not given it again. A route that holds a
connection cannot be added inside: `streamed`.

| The request | The answer |
|---|---|
| no key | `idempotency_key_missing` (400), or carried out where it is `optional` |
| a key that cannot be read, or two | `idempotency_key_unread` (400) |
| it lacks what names its caller | as a handler that takes it refuses it |
| nobody is named by it | `idempotency_key_callerless` (403) |
| the first of its key | carried out |
| sent again | the first answer |
| its key was used for another | `idempotency_key_reused` (422) |
| the first is under way | `idempotency_key_busy` (409), `Retry-After`, or, where it is `waiting`, as one sent again once the first is done |
| its work goes on without its client, `finishing`, and no place is left | `busy` (503), nothing done |
| what became of the first is not known | `idempotency_key_unsettled` (409) |
| the first's answer is not given twice | `idempotency_key_unkept` (409) |
| the first it waited for broke off, `freeing_broken` | as the first's panic, or `idempotency_key_broken` (409) |
| its caller has as many keys as it may | `idempotency_key_full` (429), nothing done |
| the store fails | `idempotency_key_unavailable` (503) |

- A key is its caller's, whom the application names of an extractor, so
  that a group whose routes nothing gives it is `unwired` at the start.
- A request is its method, path, query and body, to the byte, or the parts
  `fingerprint` names of its caller and it.
- `waiting` asks the store again after 50 ms, twice as long each time up to a
  second, by the request's timer, and up to its bound. A first that frees the
  key has the one that waited carried out. A first that never ends, or whose
  process stopped, is waited for as long as its work may take, `working`, and is
  then `unsettled`. Two processes over one store wait for each other alike.
- `finishing` leaves the work, where its client goes away, in a place of
  `App::later` it held from before the key was asked for. It goes on from where
  it was, and settles the key. One its deadline or a stop cuts leaves the key
  held, and the log says so. A job its answer wakes is run. A host whose
  platform cuts a request with its client puts a `Lasting` beside each, and is
  handed a future that is over as such work is, before the key is looked up.
- `giving_again` keeps a `4xx` or a `5xx` it says so of, a refusal and a problem
  as the pipeline writes them. What refuses a request before the key is asked for
  is never kept, nor is a panic.
- Work that runs holds its key past its end: in its process for as long as it
  runs, and over every other as the host's timer has the key held for longer, a
  third of the way to its end each time. So it is never done beside itself.
- `freeing_broken` frees the key of work that panicked, or that its process let
  go of. Without it a panic settles the key as `unsettled`, at once.
- `keeping_no_store` keeps an answer that says `no-store`, over a `Fleeting` store
  alone. `Set-Cookie`, a header marked sensitive and what says of a connection are
  kept by none.
- `bounds` names, for a caller and its request, the `OnceBounds` the key is begun
  with and how long one sent again waits. A key that is held keeps its own.
- A method that is idempotent by RFC 9110 is let past without a key.
- A `2xx` or a `3xx` is kept, without its cookies, its headers marked
  sensitive and what says of the connection. One that says `no-store`, took
  the nonce or is longer than the store keeps is not given again.
- A `4xx` says that nothing was done and frees the key. A `5xx` holds it
  until its end, a day, unless the group says `rolling_back`. A panic, a
  client that goes away and a process that ends hold it as well.

## A test's requests

A test writes a request for the test host part by part, as a
`TestRequest`: its method and path, its query, its headers, and a body
of JSON, of a form's fields or of a form's parts. A part that cannot be
written is told when the request is sent, and so is an application that
does not answer when it is first polled.

The answer is a `TestAnswer`. Its checks are of the status, a header,
the body, the body's JSON at a JSON Pointer, a problem document's type
and its members, a `422`'s `errors`, a redirect's place, and a file's
name and bytes.

A check that does not hold says what was expected and shows the answer,
the value of a `Set-Cookie` and of a challenge withheld. No check stops
the process: each answers a result.

A request is made as someone by an `Actor`, which the core defines and
another crate of Moth gives. `moth-testkit`'s `TestSession` is a session
begun in the application's store, and the crate is only ever a
dev-dependency, so no build that ships takes it. So a test passes the
application's own admission and guards, and nothing stands in for them.

## What every answer carries

Every answer carries `http`'s `SecurityHeaders`, a refusal among them: a
Content-Security-Policy, `nosniff`, a referrer policy and who may frame a
page, as strict as a page that is all its own can be held. The part
`security_headers` of the pipeline, on as each is, writes them.

- `App::security_headers` and `Group::security_headers` change them, by
  `http`'s typed builder, each part left out by its name. A group's
  replace the application's whole, from the group's guards on.
- A header the handler wrote itself is left as it is.
- `Strict-Transport-Security` is written where `App::listening` says the
  application is served over TLS, or a trusted proxy says the client's
  connection is, and nowhere else.
- A handler that takes `http`'s `Nonce` is handed one drawn for its answer
  from the host's random bytes, which the policy then names. The answer is
  `Cache-Control: no-store`, whatever the handler says. An application
  with no source of random bytes, which each host gives it, does not
  start, and a source that fails is refused as `nonce` (500).

## The client behind a proxy

`App::trusting` takes `TrustedProxies`: the ranges the proxies are in, and
which header they write, `Forwarded` or `X-Forwarded-For`. None is
trusted unless it is named.

A list that names nobody is refused, and so is one with a range of every
address, `0.0.0.0/0` or `::/0`: the header would then be read to its far
end, which a client writes itself. Only one header is read, as a proxy that
writes one passes on the other as its client sent it.

The `Peer` of a request that arrives from one is the client `http`'s
proxy reader finds, before a watch, a limit, a guard or a handler reads
it. The header is read from the end the last proxy wrote, so a client that
forges it chooses no address of its own.

Of the rest a proxy says, the scheme decides whether
`Strict-Transport-Security` is written, and nothing else; the host is not
taken, as a forged one would be a way in:

- the guard of `Host` and `Origin`, CORS and the check of a form are told
  the names and origins the application is reached at;
- a cookie of `signin`'s is `Secure` and `__Host-` whatever carried the
  request, and a sign-in's callback and a mailed link are whole addresses
  the application configures;
- a redirect within the application is a path alone.

## What is left of a limit

An answer that a rate limit counted names each limit that holds it in
`RateLimit-Policy`, and in `RateLimit` what is left of the one nearest its
end. Its `w` is the seconds until the limit is whole again, or, on a
`429`, until the next request goes, as `Retry-After` says.

The fields are those of the IETF draft `http`'s `quota` names, in that one
place. A redirect says nothing of the limits, and nor does one of
`RateLimits::untold`, as the fields tell whoever asks how a limit is
built.

## A route that is going

`Group::retired` takes `http`'s `Retirement` for the routes of a group: the
day they are deprecated from, the day they go, what follows them and where
that is explained. Each answer of one carries `Deprecation`, `Sunset` and a
`Link`, beside the links its handler wrote. The route answers as it did.

`App::retirement` says it of a route, which its contract reads.

## A panic

A handler that panics, or an admission, a `Before`, a group's guard or a
limit's subject before it, breaks its own request alone. It is refused as
`panicked` (500), with the request's id and every header a refusal has, and
nothing of what the panic said.

What it said is a line of the log under that id, one line of a bounded
length, every credential withheld, through the application's redactor. A
function of `App::refusals` or `App::codes` that panics leaves the refusal
answered as if it were not there.

A watch or a log's sink that panics is answered a bare `500`, as whatever
would say more is what broke.

The standard library writes each panic to the standard error as it is. A
host sets a hook that writes it through the application's redactor in its
place, unless the application is `App::keeping_panic_hook`. What it said is
withheld before it is cut, as a secret cut short is one no rule knows.

The hook is the process's, and nothing says for sure whose code panicked. So
where one process serves several applications, each panic passes through the
rules of all that started: its words are written where each would write the
same of them, and withheld where they would not.

Each that runs writes the line where its host writes, once where two write by
one function. The rules of the last sixteen that stopped are read still, as a
task one left may panic yet. The hook is set once, so an application that
starts later, or fails to, takes nothing away, and one that keeps its own hook
is left alone.

What a host whose instance ends with a panic does is in [its part of the
hosts](moth-hosts.md).

## On every host

The application every host is held to has a group behind a guard with
middleware of its own, a `Before`, a fallback, who it admits before a
route and a refusal it writes itself.

The shared suite of `vectors/moth/hosts/` asks each host for each:
`groups/`, `middleware/`, `fallback/`, `first/`, `refusals/`, `security/`,
`proxies/`, `panics/`, `caching/`, `packing/` and `idempotency/`. A host
does nothing for any of them, as each is the application's own.

A case that needs a host whose process outlives a panic says so, and is
asked of the test host, a native process and Lambda. One that asks for a
packed answer is asked of every host but Workers. `untaken/` asks as a client
that reads nothing, and holds a host to `Limits::writing`: a native process,
Workers and Spin. Fastly has no way to leave such a client, and Lambda sends
an answer whole.

A body that was not read is no exchange a file can write, so each host
that reads one in parts holds it by a test of its own.
