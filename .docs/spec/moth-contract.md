# Lunarlight — specification, Moth's contract

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says the contract of its routes, and what is
written from it.

`moth-contract` reads each route's request and response types as a
contract in the JSON Schema subset `schema` reads (P9.74), and writes from
it an OpenAPI 3.1 document, a diff against the contract last released that
fails a change that would break a client, and a client in Rust,
TypeScript, PHP and Python through `codegen`'s emitters (P9.93).

A type a route reads or answers with implements `Typed`: its name, its
JSON Schema in `schema`'s subset, and the types it names. The core keeps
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
- An operation may say its body is checked: one off its type is answered
  `422` with a problem whose `errors` names each place, by its JSON
  Pointer in the body and the keyword it does not meet, and whose
  `errors_cut` says whether there are more. Each client reads them.
  `diff` holds an operation that stops checking to break a client.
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
- Each request says the media type it accepts, and each answer a
  transport hands back holds its headers.
- Two names whose words, each in lower case, join to one text are one
  name, as camel case and PHP's methods read them.
- A route's parameters keep one set of names across its operations, as
  OpenAPI holds each path once.
- No body is read by `GET`, `HEAD` or `TRACE`, nor answered to `HEAD` or
  with `204` or `205`, which carry none.

The contract is written as an OpenAPI 3.1 document of paths, JSON bodies,
each status of success (`text/event-stream` for a stream of events,
its content type or `application/octet-stream` for a file),
each status of a problem an operation names with its codes, an RFC 9457
problem as every other answer, the credential as its one scheme of
security, and the types as its components.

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

A place is named by the body's own keys, so it is in the answer and
nowhere else: the refusal's line in the log holds the number of places.

`read_any` reads an OpenAPI 3.1 or 3.0 document of any writer. It keeps
what a contract holds and lists each other part as a `Skipped`: its JSON
Pointer and a reason named in snake case. Nothing is left out unsaid.

- A 3.0 schema is translated into JSON Schema 2020-12: `nullable`,
  `format: binary`, `format: byte`, a boolean `exclusiveMinimum` or
  `exclusiveMaximum`, and `example`.
- An operation with no `operationId` of its own is named from its method
  and its path, `get notes by id`, and names made alike are numbered in
  the order of the document.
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
- A document is a megabyte, 128 levels and 1024 operations at most, and
  costs in proportion to its length.

`diff` fails a change that breaks a client: an operation removed, a body
newly read or of another type, an answer gone or of another type, a query
newly required, or a change of a type that breaks a client writing it
in a body or reading it in an answer.

A client in Rust, TypeScript, PHP and Python takes its types from
`codegen` and sends each operation through a transport its caller hands
in.

A client refuses an answer that is not of its type. One released apart
from its service is written `open`: it takes a word or a variant the
contract does not name, whole, in the place `codegen`'s open types have
for it, and still refuses a variant the contract does name that is not
made as it says.
