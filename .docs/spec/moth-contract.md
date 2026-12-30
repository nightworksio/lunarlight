# Lunarlight — specification, Moth's contract

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says how `moth-contract` joins the contract of its
routes to an application.

What a contract is, its document, its diff and its clients are
[`contract`](l2-contract.md)'s, a component of the kit. An application
names it for its `Contract`, its `Operation` and the rest, and
`moth-contract` for `AppContract`, `Valid` and `Rules`.

The core keeps no word of a handler's types, so an application describes
each route a client calls with `describe`, after it adds the route:

- An operation that names no route of the application is refused as
  `unrouted`.
- An operation of a route that is going, as `Group::retired` has it, goes
  as its route does. One said to go otherwise is refused as `retirement`.
- An operation of a route held to an `Idempotency-Key`, as
  `Group::idempotent` has it, is asked with one as its route is. One said
  to be asked otherwise is refused as `idempotency_key`.
- An operation of a route an application admits somebody to before it looks
  for one, as `App::admitting_first` has it, names the refusal of a
  stranger, which `AppContract::refusing_first` gives its code and status.
  An operation whose every path is open names none. One described where the
  refusal is not named, and a refusal named where nobody is admitted
  first, are each refused as `admitted_first`. An application told whom it
  admits after its routes were described does not start until the refusal is
  named, `unnamed`.
- `guarded_by` and `sends` give the contract its credential and its
  webhooks, and `contract` answers it.

`Valid` is the extractor that checks: it reads a body as `Json` does,
holds it to its type's schema with every type the schema uses, and
refuses it through the pipeline, so an application's own code answers
with the same members. It names 32 places at most, in 16 KiB at most.

It asserts `format`: a string not of the format its schema names is a
place of the reason `format`, for each format `schema` asserts.

An application whose route takes a `Valid` of a type that names a format
the contract does not know, described or not, does not start. The schema of a `Valid` is read once, as its route is
added, and is that route's: the contract holds no state of the process.

`Rules` hold a body that is of its type to what no schema says. They are
values a route names before its handler, `rules.before(handler)`, each
with a kind in snake case that is no keyword of a schema:

- **Over the value.** `holds` takes a function of the value, and `asks` an
  `Ask`, which waits for one part of the context the context `Holds`. An
  application whose context lacks the part does not build.
- **After the schema.** A body off its schema is held to no rule, as there
  is no value to hold. A route behind rules is wired to its body's schema
  as one that takes a `Valid` is.
- **The store is spared.** Every rule over the value runs, and only where
  none named a place are those that ask asked, in the order written, until
  an answer holds as many places as it can.
- **One document.** Each place is answered in the `422` of a schema's, by
  its JSON Pointer and the rule's kind, within the same bounds and never
  with a value. The refusal is an `Invalid`, whose `is_ruled` tells it
  from a schema's.
- **A failure is no refusal.** An `Ask` that could not be told answers its
  `Failed`, a `503` or a `500` as a handler's own, and no place is said.
- **Read once.** The `Valid` of the handler is the value the rules passed.

A rule that asks decides no race, since two requests may both be told an
address is free. A unique constraint of the database decides it, and the
handler answers its refusal with `Invalid::by_rule`, which is the document
of the rule.

A place is named by the body's own keys, so it is in the answer and
nowhere else: the refusal's line in the log holds the number of places.
