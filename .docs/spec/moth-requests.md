# Lunarlight — specification, Moth's requests

Part of [Moth's specification](moth.md), which says what an application
is made of and what every request passes through; this part says what an
application adds to that of its own: routes in groups, and middleware.

## Groups

- `App::group` adds routes under a `Group`: a prefix and guards. A prefix
  is written as a template is, with no `/` at its end, and may hold
  parameters; an empty one is a group that shares a guard alone.
- A route's template inside a group is the prefix and its own. Its own
  is empty, for the prefix's own path, or starts with `/`.
- A group inside a group adds its prefix and its guards after the outer
  one's. The whole prefix is held as one template, so two groups do not
  name one parameter.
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

- A group's guards are given before its routes are added, so no route is
  added ahead of its guard.
- They are asked in the order of the groups, the outermost first, and in
  a group in the order they were given. The first that refuses a request
  answers it.
- They are asked once a route of the group is found, each admission ran
  and each `Before` let the request past, and before the handler's
  extractors.
- A path under the prefix that no route answers is `404`, and one routed
  for other methods `405`; neither is asked of a guard.

## Middleware

`App::before` takes a `Before`: what an application of its own does with
each request before the handler runs. It lets the request past, perhaps
with more put beside it in its extensions, or answers it in the handler's
place, and may wait.

Where it is asked is fixed:

1. The guard of where a request was sent, the body limit, a preflight
   and the rate limits hold the request.
2. A route is found for it; one answered `404` or `405` is asked of no
   middleware.
3. Each admission puts beside it who sent it.
4. Each `Before` is asked, in the order the application took them. The
   first that answers ends it: no later one is asked.
5. The check of a connection the host holds, the guards of the route's
   group, the handler's extractors and the handler follow.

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

## On every host

The application every host is held to has a group behind a guard and a
`Before`, and the shared suite of `vectors/moth/hosts/` asks each host
for both: `groups/` and `middleware/`. A host does nothing for either, as
each is the application's own.
