# Lunarlight — specification, Moth's wiring

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says how what it is made of is joined: what a
handler takes and what gives it, and when a wire that was left out is
found.

An application writes every wire, and nothing is found by the convention
of a name. A wire that was left out is found before a request is served:
by the compiler where a type can say it, and as the application starts
where one cannot.

## What the compiler checks

- A `Part<T>` a handler takes is one its context `Holds<T>`, or the
  application does not build.
- A route that holds its connection open makes the application an
  `App<C, Held>`, which a host that holds none does not take
  ([streams and connections](moth.md#streams-and-connections)).

## What the start checks

What a handler takes of its request is often put there by something else:
an admission finds a session, middleware a tenant, a webhook's check what
was proven. No type of a route says which of them the application has, so
each extractor says what it needs.

- **An extractor says its wiring.** `Extract::wiring` answers a `Wiring`,
  and has no default, so an extractor that does not say it does not
  build. One that reads the request and the context alone says
  `Wiring::nothing()`, and one that hands the request to another says that
  one's.
- **A need is met by a type.** `Need::admission::<A>` is met by the
  admission `A` the application took, and `Need::middleware::<B>` by the
  middleware `B` of the application or of a group the route is in. What
  gives it is never a name that has to be spelt alike twice; the words
  beside it are for whoever reads the refusal.
- **What else reads a request says it too.** Middleware, a group's guards and
  a host's connections name what they read, as the section below says, and an
  application that lacks it does not start.
- **A need of the route's own.** `Need::parameter(name)` is met by the
  route's whole template, a group's prefix among it. A stream of events
  and a WebSocket are given by `App::events` and `App::socket`, and a
  verified delivery by `moth-webhook`'s `app.webhook`, each to the routes
  it adds.
- **A fault.** `Need::fault(why)` is met by nothing: what is taken cannot
  be made, such as a body of a type that has no schema.
- **When it is asked.** An extractor is asked once, as its route is added,
  and the application as it starts, so an admission may be taken after the
  route that needs it. `App::start` is refused `unwired`, before any step
  runs, with each route and what it takes, all of them at once. The
  fallback is asked as a route is.
- **Kept with the route.** What an extractor makes once for every request,
  `Wiring::keeping` puts beside each request of its route. It is the
  route's, and no state of the process.

A part a feature crate keeps meets a need too: `Need::kept::<F>` is met
where the application keeps a part of the type `F`, and nothing is put
beside a request for it. `Sending`, the webhooks a handler writes and the
context holds, needs the mark `app.run_webhooks` of `moth-webhook` keeps:
the route builds without it, and what it wrote would wait for ever.

A parameter is taken by a type that names it, a `Param<P>` whose `P` says
its name and what its value is read as. `Path` hands over whatever the
template names, and answers none for a name it does not.

## What is found of a request

An admission waits for a store, a verifier or an issuer, so it runs only
for a request that something reads it of. The wiring of what the request
reaches names it, on every host alike:

- what the route's handler takes, and what its `mounted` wiring says;
- middleware, by `Before::wiring`: that of the application is asked of
  every request, that of a group of the group's;
- a group's guards and the subjects of its limits, by `Group::wired`, as
  they are functions and say no wiring themselves;
- what is taken before a route is looked for, by `App::admitting_first`, of
  every request but those to its open paths;
- a connection a host holds past the router, by `App::connecting`, which
  `moth-workers` hands what `Connections::wiring` says.

`Wiring::where_given(need)` names what is read where the application has it,
and asks nothing of the start. A check that is stricter for whoever is
signed in says it, as `SameOrigin` of `moth-auth` does: a session nobody
looked for would read as none.

`Wiring::changing(need)` names what a route whose method is not safe needs,
and the fallback, which answers every method; a route whose method is safe
needs none of it. `Wiring::meeting::<T>()` meets each `Need::given` of `T`
that another extractor of the same route names.

`Session` of `moth-auth` needs a check that its request was not forged of
such a route, and `SameOrigin`, `SameOriginHeader` and `Unchecked` meet it,
so a changing route that reads a session and checks nothing is refused
`unwired` at the start.

What middleware of the application's, `App::before`, and what is taken
first, `App::admitting_first`, need of a change is needed of every route
that changes something and of the fallback, whenever either was added, and
each route's own extractors meet it.

A route that holds a connection, and a connection its host holds,
`App::connecting`, are held to what a change needs whatever their method,
and only the `Origin` check of `App::listening` meets it: a `GET` that opens
a socket is a safe request that no token is asked of.

What nothing names is not found, so a guard that asks for a session and does
not say so refuses everyone. `Need::is_unasked` tells an extractor that does
without a thing whether nobody looked for it, or it was not there. So one of
another's that hands it the request, and does not say its wiring, lets nobody
in by that: `SameOrigin` then refuses each change with `csrf_token` (403),
and the log says why.

## What is not found

An extractor that takes what its wiring does not say, and an application
handed a request that was not started, are refused `unwired` (500) at the
request: the one place left where such a fault shows.

## What a feature crate adds

The core names no feature crate, and what one adds is a typed part of the
application. A part is a type of the crate that adds it, which says so by
implementing `Feature`, and an application keeps one of each.

- **Put and read by name.** The crate's extension trait puts its part there
  and reads it: `app.queue(consumer)` and `app.queues()` of `moth-queue`,
  `app.keep_workflows(workflows)` of `moth-workflow`,
  `app.migrating()` of `moth-sql`, `app.contract()` of `moth-contract`. A
  value of any other type cannot be put in an application.
- **Never read by a request.** A host or a command reads a part as it sets
  up. A handler takes what it needs from the context or its request.
- **It says what is left to a host.** `Feature::work` names what of the
  part its host is to run, the consumers of its queues or its workflows,
  or nothing, as for a contract that is read or migrations the start runs.

- **It says what it leaves untold.** `Feature::unnamed` names the routes a
  part describes without the refusal of whom the application
  [admits first](moth-requests.md#admitted-before-a-route). It is asked as
  the application starts, where every route is known in whatever order they
  were added, and one that is named is a start refused as `unnamed`, before
  any step runs.

## No state of the process

What an application is made of is held by the application: its routes hold
what their extractors made, and its parts what the feature crates added.
Two applications in one process, as two tests are, share nothing.

The one exception is the platform's. A Worker's isolate keeps the
application it started in its module, since the runtime hands nothing from
one event to the next, and hands it on from there as a value
([Cloudflare Workers](moth-hosts.md#cloudflare-workers)).

## What a host runs

A host says what it runs of an application beside its requests as it
starts it, `App::start(runs)`: its scheduled jobs, the work it does once
it has answered, and each part by its type. An application that keeps work its host leaves undone is refused
`unrun` before any step runs, with all of it named, since it would be
found out otherwise by what piled up.

| Host | Jobs | The consumers of its queues | Its workflows |
|---|---|---|---|
| a native process, `Host` | yes | yes | by a job |
| a native process, `Server` | yes | no | by a job |
| Cloudflare Workers | yes | yes | yes |
| Spin | yes | yes | by a job |
| Fastly Compute | no | no | no |
| AWS Lambda | yes | those its deliveries are handed | by a job |

Each of these does the work an application keeps for once it has answered,
such as a mail or a span to send: a host that could not would say so by
leaving `Runs::afterwards` out, and refuse the application. A host whose
platform packs the answers says so with `Runs::packs`, and the application
packs none.

A host that reads a body and sends an answer
[piece by piece](moth-hosts.md#what-streams-a-body) says `Runs::streams`,
which is what gives a route its `BodyStream` and its `AnswerStream`.

Workflows kept with `keep_workflows` are left to the host, and those of
`run_workflows` to a job of the application. On Lambda the consumers an
application keeps are taken out with `take_queues` and handed to its
`Deliveries`. A command of `moth-cli` and a `TestHost` run what they are
told to and refuse nothing.
