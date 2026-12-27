# Lunarlight — specification, Moth's contract

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says the contract of its routes, and what is
written from it.

`moth-contract` reads each route's request and response types as a
contract in the JSON Schema subset `schema` reads (P9.74), and writes from
it an OpenAPI document of 3.1 or 3.2, a diff against the contract last released that
fails a change that would break a client, and a client in Rust,
TypeScript, PHP and Python through `codegen`'s emitters (P9.93).

A type a route reads or answers with implements `Typed`, of the `typed`
component, which the crate hands on: its name, its JSON Schema in
`schema`'s subset, and the types it names. The core keeps
no word of a handler's types, so an application describes each route a
client calls with `describe`, after it adds the route, and an operation
that names no route of the application is refused.

An application that derives its schemas from its types when it runs
describes each as a `Described`, its name and schema, and the types the
schema holds in `$defs` are types of the contract beside it, with `#`
naming the type itself. A type an OpenAPI document writes in place is
read under a name made from its operation, `ShowNoteAnswer`.

The contract is one document of those types, which `schema` reads into
its model. It holds to these rules:

- What a contract says of an operation is plain text to whatever reads a
  client's comments, in all four languages, as `codegen` writes a type's
  description: no end of a comment, no test rustdoc runs, no link and no tag.
- A body or an answer is an object or one of a few, so that a client
  names each type it sends and a body can gain a field without breaking
  one.
- A body or an answer may be a list of such objects, whose type is each
  item's. OpenAPI writes it as an `array` whose `items` name the type. A
  list of texts, of maps or of lists is refused. `diff` holds one value
  that comes to be a list, or a list one value, to break a client.
- A type keeps the name it is given, which OpenAPI and `diff` write. A
  client writes it as `codegen` names it: as it is where every language
  writes a type by it (`PanelArray_of_Downloader`), and otherwise made of
  its words (`body-setup-answer` makes `BodySetupAnswer`). Two written
  alike are refused, or numbered where the client is asked to.
- An option of such a union is named, or written in place as serde writes
  a variant of an enum tagged by its name: an object of one member that is
  always there, no two options of one member. A client names it after the
  union and its member, `AnswerSetupBody` and `indexer-protocol` making
  `AnswerSetupBodyIndexerProtocol`, as `codegen` does.
- An operation answers on one status of success or on several, each with
  a body of a type or none. A client of one takes any status from 200 to
  299 as it; a client of several reads which status was answered, and
  takes one it does not name as an error. `diff` holds a status of several
  newly answered to break a client.
- An operation may decline a request with an answer its caller reads, on a
  status of `4xx` beside its successes: `declines`, a save that comes after
  another's answered `409` with the text that is there. Each client answers
  with it by its status, as with one of several successes. A problem on that
  status is an error still, told by its content type,
  `application/problem+json`. OpenAPI writes both under the one status.
  `diff` holds its type changing to break a client, and a status new or gone
  to break none. An operation of a stream, a file or a `HEAD` declines with
  no answer. A document another wrote is read without them, each listed:
  there an error's JSON is said of every failure.
- An operation may say its body is checked: one off its type is answered
  `422` with a problem whose `errors` names each place, by its JSON
  Pointer in the body and the keyword it does not meet, and whose
  `errors_cut` says whether there are more. Each client reads them.
  `diff` holds an operation that stops checking to break a client.
- An operation may name the kind of each rule its body is held to beside
  its type. The `reason` of a place is then one of those kinds or any
  other text, as a schema's keywords are reasons too. `diff` lists a kind
  that comes or goes, and holds neither to break a client.
- A parameter of the query is a text, or texts given as many times as
  there are, `?tag=a&tag=b`, which each client takes as a list.
- A contract may be guarded by a credential, sent in a header of its own
  or as a bearer token in `authorization`, on each operation but a public
  one. Each client holds the credential its caller gives it and never
  prints it. `diff` holds a credential newly required or sent otherwise,
  and an operation no longer public, to break a client.
- An operation may name the problems it refuses with, each by its code
  and status, `4xx` or `5xx`. Each client tells one of a code its
  operation names from any other error by the problem's `code`, and
  takes any other as before. One code keeps one status across the
  contract, and `diff` holds none of these changes to break a client.
- An operation of a route an application admits somebody to before it looks
  for one, as `App::admitting_first` has it, names the refusal of a
  stranger, which `AppContract::refusing_first` gives its code and status.
  An operation whose every path is open names none. One described where the
  refusal is not named, and a refusal named where nobody is admitted
  first, are each refused as `admitted_first`. An application told whom it
  admits after its routes were described does not start until the refusal is
  named, `unnamed`.
- An operation of a route that is going, as `Group::retired` has it, is
  `deprecated` in the document, with `x-retirement` beside it: `since`,
  `sunset`, `successor` and `documentation`. One said to go otherwise than
  its route does is refused as `retirement`.
- An operation of a route held to an `Idempotency-Key`, as
  `Group::idempotent` has it, names that header in the document, required
  or not, and on `400`, `403`, `409`, `422` and `503` the `kind` of each
  problem a key is refused by, beside any other text. One said to be asked
  otherwise than its route is is refused as `idempotency_key`.
- An operation may answer with a stream of server-sent events, each
  one's data JSON of a type, as its one success. OpenAPI writes it as
  `text/event-stream` whose schema is the event's type. Each client hands
  the stream over unread through a transport that streams, typed by its
  events, and `diff` holds a body answered in another form to break a
  client.
- An operation may answer with a file, as its one success, held in
  memory or streamed as the contract chooses. OpenAPI writes it as
  `application/octet-stream`, with `x-streamed` where a client streams
  it. A client answers one in memory with its bytes, name and content
  type, and hands a streamed one over as a stream of events is. `diff`
  holds a file held otherwise to break a client.
- A file may be of one content type, a type and a subtype in lower case,
  `image/png`, that is no JSON: neither `application/json` nor one of
  the suffix `+json`. OpenAPI writes it as the media type of the answer, and
  each client asks for it in `accept`; a file of any is asked for as
  `*/*`. `diff` holds a file of one content type that comes to be of
  another, or of any, to break a client.
- An application lists each webhook it sends, by a name and the type of
  its body, an object or one of a few. OpenAPI writes each as a `post`
  under `webhooks`, sent without the contract's credential and answered
  with any status of success. No client is written of one. `diff` holds
  one no longer sent, or whose type changes for a reader, to break a
  client.
- Each request says the media type it accepts, and each answer a
  transport hands back holds its headers.
- Two names whose words, each in lower case, join to one text are one
  name, as camel case and PHP's methods read them.
- A route's parameters keep one set of names across its operations, as
  OpenAPI holds each path once.
- No body is read by `GET`, `HEAD` or `TRACE`, nor answered to `HEAD` or
  with `204` or `205`, which carry none.

The contract is written as an OpenAPI document of paths, JSON bodies,
each status of success (`text/event-stream` for a stream of events,
its content type or `application/octet-stream` for a file),
each status of a problem an operation names with its codes, an RFC 9457
problem as every other answer, the credential as its one scheme of
security, and the types as its components.

`openapi` writes 3.1 (3.1.1), and `openapi_in` the version it is asked
for, 3.2 (3.2.1) among them. The two differ in a stream of events alone:

- 3.2 says each event in `itemSchema`: an object whose `data` is a string
  of `contentMediaType` `application/json` and the event's type as its
  `contentSchema`.
- 3.1 has no word for an item of a stream. The event's type is the
  `schema` of the media type there, by a convention of this crate, and
  `itemSchema` is left out.
- `unsaid` lists what a version leaves out, each a `Skipped` of the
  reason `unsaid` at the place it would have.

It reads back the documents it writes, so the contract released is kept
as that file.

`Valid` is the extractor that checks: it reads a body as `Json` does,
holds it to its type's schema with every type the schema uses, and
refuses it through the pipeline, so an application's own code answers
with the same members. It names 32 places at most, in 16 KiB at most.

It asserts `format`: a string not of the format its schema names is a
place of the reason `format`, for each format `schema` asserts.

A type an application declares names only a format the contract knows
for a value of its type: a string's of `schema`'s `FORMATS`, a whole
number's width of `codegen`'s `WIDTHS`, or a number's `float` or
`double`. Another is refused as the contract is built, by the kind
`format`, with the type, the pointer of the keyword and the nearest name.

An application whose route takes a `Valid` of such a type, described or
not, does not start. The schema of a `Valid` is read once, as its route is
added, and is that route's: the contract holds no state of the process.
A document read, by `read` or `read_any`, keeps each format
it names.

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

`read_any` reads an OpenAPI 3.2, 3.1 or 3.0 document of any writer. It keeps
what a contract holds and lists each other part as a `Skipped`: its JSON
Pointer and a reason named in snake case. Nothing is left out unsaid.

- A 3.0 schema is translated into JSON Schema 2020-12: `nullable`,
  `format: binary`, `format: byte`, a boolean `exclusiveMinimum` or
  `exclusiveMaximum`, and `example`.
- An operation with no `operationId` of its own is named from its method
  and its path, `get notes by id`, and names made alike are numbered in
  the order of the document.
- A stream of a 3.2 document is of the type its `itemSchema` says of
  each event's `data`, in place or as a component. One that says no JSON
  leaves its operation out.
- A `$ref` of 3.2 may name a media type among the components, or the
  document by its own `$self`. An operation of `query`, or of a method
  `additionalOperations` names, is listed as an operation left out.
- A webhook whose body is JSON of a component is kept, and any other is
  listed, so a type written in one adds none to a client.
- A `$ref` to a component of its kind is followed, through sixteen at
  most. Any other is listed.
- A body or an answer whose schema is an `array` with `items` is a list,
  written in place or as a component.
- A media type of the structured suffix `+json` is JSON and read as it.
  It is listed, as a client sends and asks for `application/json`.
- An answer that has neither JSON nor a stream of events is a file of the
  content type its media type names, held in memory, or streamed where
  it says `x-streamed`. A body of another media type alone leaves its
  operation out.
- A document is a megabyte, 128 levels, 1024 operations and 1024 webhooks
  at most. The components its references name are 32 megabytes at most,
  each counted as often as it is named, so that one long component many
  operations name is not read past that.

`diff` fails a change that breaks a client: an operation removed, a body
newly read or of another type, an answer gone or of another type, a query
newly required, or a change of a type that breaks a client writing it
in a body or reading it in an answer.

A generated client marks the function of an operation that is going as
its language marks one deprecated: `#[deprecated]`, `@deprecated`,
`#[\Deprecated]`, and in Python, which has no mark before 3.13, a line of
its docstring.

`diff_on` is told an instant, and holds an operation taken out on the day
the contract before gave its clients, or after it, to break none. `diff`
is told none, and refuses it. An earlier day than the one given breaks a
client; a later one, and a route coming to be going, do not.

`diff` holds a key newly required to break a client, and one no longer
asked for, as its client sends a request again and trusts it to be carried
out once. A key that may be left out breaks none.

A function of a generated client takes the key as an argument of its own,
always given where the route asks for one and left out where a request may:
the client's `IdempotencyKey`, which holds no text a header does not carry.

A client makes none up, as a request is sent again by the key it was first
sent by. `IdempotencyKey` draws one where it is asked to, `random`, and in
Rust, whose standard library draws nothing, writes one of bytes its caller
drew, `from_random`.

A client in Rust, TypeScript, PHP and Python takes its types from
`codegen` and sends each operation through a transport its caller hands
in.

A client refuses an answer that is not of its type. One released apart
from its service is written `open`: it takes a word or a variant the
contract does not name, whole, in the place `codegen`'s open types have
for it, and still refuses a variant the contract does name that is not
made as it says.
