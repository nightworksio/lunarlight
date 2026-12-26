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
- **A need of the route's own.** `Need::parameter(name)` is met by the
  route's whole template, a group's prefix among it. A verified delivery,
  a stream of events and a WebSocket are given by `App::webhook`,
  `App::events` and `App::socket`, each to the routes it adds.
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

A parameter is taken by a type that names it, a `Param<P>` whose `P` says
its name and what its value is read as. `Path` hands over whatever the
template names, and answers none for a name it does not.

An extractor that takes what its wiring does not say, and an application
handed a request that was not started, are refused `unwired` (500) at the
request: the one place left where such a fault shows.
