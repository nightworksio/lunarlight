# Lunarlight — specification, Moth's requests

Part of [Moth's specification](moth.md), which says what an application
is made of and what every request passes through; this part says what an
application adds to that of its own: routes in groups, middleware, a
page's forms, and the redirects and files a handler answers with; and
what a test asks of it.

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
found by an admission, and read from the extensions.

- What a group holds a request by is given before its routes are added,
  so no route is added ahead of it.
- The groups are passed in order, the outermost first, each whole: its
  guards in the order they were given, then its rate limits, then its
  middleware in the order it was given. The first that does not let a
  request past answers it.
- A group is passed once a route of it is found, each admission ran and
  each `Before` of the application let the request past, and before the
  handler's extractors.
- A path under the prefix that no route answers is `404`, and one routed
  for other methods `405`; neither is asked of a group.

A group's rate limits are `RateLimits`, as the application's are: token
buckets in a store every instance shares, each limit with its subject
and whether it fails open or closed.

- A request is counted after the group's guards, so one a guard refuses
  costs a limit nothing, and before its middleware, so one past a limit
  is not worked on.
- The admissions ran, so a subject may be the account one of them found.
- Each route has buckets of its own. A subject is counted under the
  route's template, written with its length before it, so no path a
  request writes reaches a fresh bucket and no subject of one route
  reads as another's.
- A limit that cannot be counted does as its `Fails` says, and its line
  in the log carries the request's id.

## Middleware

`App::before` takes a `Before`: what an application of its own does with
each request before the handler runs. It lets the request past, perhaps
with more put beside it in its extensions, or answers it in the handler's
place, and may wait.

`before_fn` makes a `Before` of a function that does not wait.
`Group::before` takes one for the routes of a group alone.

Where it is asked is fixed:

1. The guard of where a request was sent, the body limit, a preflight
   and the rate limits hold the request.
2. A route is found for it; one answered `404` or `405` is asked of no
   middleware.
3. Each admission puts beside it who sent it.
4. Each `Before` is asked, in the order the application took them. The
   first that answers ends it: no later one is asked.
5. The check of a connection the host holds, each group of the route,
   the handler's extractors and the handler follow.

It sits after everything the application holds a request by, so it takes
none of it out, and after the admissions, so it reads who sent the
request. A request refused in the first two steps costs it nothing.

What it answers with is written by the pipeline as a handler's answer
is: a refusal as a problem, with the request's id, what CORS says of it,
its line in the log under its route's template, and each watch told how
it ended. The answer to a `HEAD` has no body.

A request a host hands past the router with `App::admit` is asked of
each `Before` too, after its admissions, and one that answers it is the
response `admit` fails with.

## A refusal's members

A feature crate's refusal may carry members of its problem document,
each a name and a JSON value, as RFC 9457 names an extension member.
They are written after the document's own, in a document of no code
and in the application's own problem alike.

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
strong tag, or by the very second it was last changed at.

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

A request is made as someone by an `Actor`, which the core defines and a
feature crate gives. `moth-auth`'s is a session begun in the
application's store, behind its `testing` feature, which no build that
ships takes. So a test passes the application's own admission and
guards, and nothing stands in for them.

## On every host

The application every host is held to has a group behind a guard with
middleware of its own, and a `Before`, and the shared suite of `vectors/moth/hosts/` asks each host
for both: `groups/` and `middleware/`. A host does nothing for either, as
each is the application's own.
