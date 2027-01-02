# Lunarlight — specification, L1 formats

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the values that
read and write a text in a written form, a data format or a stream of
events.

Schemas and the code written from them are in
[L1 schemas](l1-schemas.md), versions, identifiers and URLs in
[L1 names](l1-names.md), the readers of archives in
[L1 archives](l1-archives.md), and the others in [L1 values](l1.md).

## L1 `lunarlight-xml` (Rust + TS)

- XML a stranger wrote, read over `quick-xml` with the bytes of every part:
  an element's name, start tag, end tag, inside and whole; an attribute's
  name, value and quote; each text, CDATA section, comment and instruction.
  A caller edits a file by replacing one range, and every other byte stays
  as it was.
- `HtmlEscape` writes text and values for HTML, as WHATWG's HTML reads
  them, in one pass: `&`, `<`, `>`, `"` and `'` (as `&#39;`), so one
  escape serves text and a value between either quote (`quotes(false)`
  for text alone); the tab and line ends as they are; and a control
  character, which HTML takes in no spelling, kept (the default) or
  dropped (`Controls::Dropped`). `text` writes element text alone with
  only `&` and `<` escaped, `>` and both quotes as they are: between tags
  nothing else is read as anything but itself, so the text reads as it
  was written.
- `parse` reads a whole `Document`. `Reader` reads an event at a time and
  reads one element into a tree on request, so a large file is never held
  whole. `Reader::pass_over` goes on past an element of XML that nests too
  deep, for a reader of many entries that one is not to stop.
- `decoding` reads a document's bytes as XML 1.0's appendix F tells their
  encoding, through `lines`: UTF-8 or UTF-16, with or without a byte order
  mark, `<` telling UTF-16 without one. An encoding the declaration names
  is not read.
- No document type is read. One is refused, or, where the caller allows
  it, one that only names its definition, as a property list does, is
  passed over. A reference reads as one of XML's five entities or as a
  character by its number that XML allows. Any other is as `Entities`
  says: an error (`Refused`, the default), text that says what it is
  written in (`Kept`), or what HTML's name of it says, with any other name
  kept (`Html`, with the `html` feature). Nothing a document declares is ever expanded. A character
  XML does not allow is refused however it is written.
- The caller sets the depth: 128 holds every document written by hand or
  by a tool. A cap on the text one element holds is optional, and so is
  one on the nodes a document holds (`Options::nodes`, `too_many`),
  counted by the reader for XML and HTML alike. Time and memory are
  linear in the text; a tree is up to 32 times its text on a 64-bit
  target, `<a/>` being a node of up to 128 bytes, and twice that while a
  vector of nodes grows.
- HTML, with the `html` feature and `Options::html`, read by a tokenizer
  of the crate that
  follows WHATWG's, into the same events, elements and ranges, so a
  template is edited as an XML file is. Every byte is in exactly one
  event. Void elements, attributes unquoted, without a value or written
  twice, raw text in `script` and `style`, escapable raw text in `title`
  and `textarea`, HTML's named references (the legacy ones without `;`
  included) and numbered ones, bogus comments, the document type, SVG and
  MathML with their self-closing tags and CDATA. An end tag left out is
  implied where WHATWG's tree construction implies it, as an end with an
  empty range, and a tag that closes or opens nothing is a stray event.
  Template syntax (`{{ }}`, `{% %}`, `@lang`) is text.
  `html::is_reference_name` says whether a name is one of WHATWG's list,
  for a writer of Markdown that escapes an `&` only before a reference a
  CommonMark reader decodes. It is a token
  stream, not a tree builder: nothing is moved or made up, so the adoption
  agency, foster parenting and the elements a browser adds are left out.
  Only a tag the text ends in is refused, besides the limits; time is
  linear in the text: the elements open keep what a tag asks of them.
  With `Options::flat`, an element
  that would nest past the depth is read beside the deepest, as a browser
  puts it, rather than refused: its start and its end straight after,
  what it held after it, and a `script` or another element whose text is
  raw with that text before its end. The feature is off by default: the
  tokenizer and the table of names are most of what the crate weighs, and
  a reader of XML alone, as `statement` is, carries neither. `markdown`,
  `feed` and the `lunarlight` crate turn it on.
- An error is a kind, a byte offset and a line, never a part of the
  document.
- `Escape` writes text and attribute values that read back as they were
  given, with the file's line ends and its habit for `>`, and keeps the
  inline markup the caller accepts. A character XML cannot hold in any
  spelling, such as a control character, is refused rather than written;
  `is_char` is the test the reader applies too.
- Reading XML is Rust's alone, as `facts` is; PHP and TypeScript have XML
  readers of their own, and the engines that read XML hold their answers
  in their own vectors. The HTML reader, `unescape`, `is_reference_name`
  and `HtmlEscape` have a TypeScript twin, `packages/ts/xml`, which
  `jsonld`'s package reads a page with. `vectors/xml/` holds what `HtmlEscape` writes, so a writer
  of HTML in any language can be held to the same answers, and the tree a
  few documents of HTML read as, where a reader is easily wrong.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.

## L1 `lunarlight-json` (Rust + TS, ext)

- JSON as RFC 8259 defines it, read with the bytes of every value: each
  value's span, and each key's and string's spelling and what it says. A
  number is kept as it is written. A key an object repeats is kept, marked
  as hidden by the later one and listed, never dropped. A byte order mark
  is passed over. No comments, no comma after the last member, no quote
  but `"`. What a string's escapes are read into is held apart from the
  text and wiped when its document is let go of, or the string refused
  partway, so a secret read from JSON leaves no copy behind.
- The tree is one list, in the order the values start, read with a list
  of what is open: nothing makes a call for each level, to read, walk,
  write or let go of a tree. The caller sets the size (1 MiB by default)
  and the depth (128), and time is linear in the text.
- Edits by path: `set`, `put` (which adds the keys on the way), `insert`
  and `insert_at`, `remove` (with every member of that key) and `rename`.
  Each is planned as `Edits`, the byte ranges to replace, which a caller
  applies or replays itself, and touches only the bytes it must. What is
  added follows the document: the line end of its first line, as `lines`
  reads it with a lone `\r` no line end, its indentation, colon, leading
  or trailing commas, its keys' order where they are in one, and its
  escapes (`\u` beyond ASCII, `\/`, punctuation it escapes, the case of
  hex digits). An edit that would make a text the limits refuse is
  refused.
- `Session` makes several edits on one text, each planned on the text the
  ones before it left, and answers them as byte ranges of the text it was
  given: an untouched byte is in none, an undone edit leaves none, and a
  refused one leaves the text as it was. Its copies of the text are wiped.
  It reads the text once and changes what it read, so a run of edits takes
  time about in proportion to the text and the edits together.
- `canonical` writes a value as RFC 8785, the JSON Canonicalization
  Scheme, writes it, for a hash or a signature over it. A value whose
  canonical form would not be what its author wrote has none: an object
  with a key twice, a number past the largest double, and, unless the
  caller asks for it rounded, an integer that no double holds.
- `parse_unique` (TS `parseUnique`) reads a document within the same
  limits and refuses one in which an object names a key twice, as
  `repeated` at the later key: a key named twice is read as the first by
  some readers and the last by others, so a reader of a service's answer,
  a page or a delivery that believes what it reads takes it from here.
  `parse_object` (TS `parseObject`) reads a stranger's bytes so in one
  call: past the limits before a byte is read, `unexpected` at the first
  byte that is no part of a UTF-8 character, and `not_an_object` at a
  value that is no object, since an answer, a delivery or a record is
  read for its members by name.
  `parse_frame` (TS `parseFrame`) reads a text so within its reader's own
  limits and refuses it as one of the reader's own reasons, which is how a
  message of a connection is read. `Node::as_u64` is a number written in
  digits alone, to 2⁶⁴ − 1, and `Node::as_str` (TS `asString`) a string.
- `Itemised::of` (TS `itemised`, PHP `Json::itemised()`) reads a list of
  many people's things item by item, so that one nested past the limits, or
  that is no JSON inside, costs no other. The outer part is read as strictly
  as any text, each item in it only named, and an item is read when it is
  asked for. An item ends where its brackets do, so the time is linear in the
  text, and nothing calls itself for a level of it.
- An error is a kind, a byte offset and a line, never a part of the
  document.
- What each refusal says, a pointer's, an envelope's and `strict::ReadError`'s
  among them, is a message of the crate's catalog, and `said()` its id with
  its arguments.
- `quoted` writes one string as JSON, as `JSON.stringify` and the
  canonical form write it: the quote, the backslash and the control
  characters escaped, and every other character as it is. A writer of a
  message, a frame or a claim that needs one string in JSON takes it from
  here, so every language writes the same bytes. `New::compact` writes a
  whole value so on one line, and `New::indented` over lines, with the
  caller's indent and line end, as a file is written and `serde_json`
  writes it pretty.
- `Pointer` (RFC 6901), read within `Limits`, and resolved by
  `Document::pointed`.
- `rpc` is JSON-RPC, 2.0 and 1.0: `Call` and `Reply` write a call, by
  position or by name, and a result or a `Failure` (the five standard
  ones named), `batch` puts several in one array, and `requests` and
  `answers` read what a server received and what a client was answered,
  one envelope or a batch, each on its own. An envelope is refused,
  `Invalid` with its `Flaw`, its byte and the id a reply repeats, for a
  key written twice, a `jsonrpc` other than `"2.0"`, a method that is no
  string, params that are no array (or, in 2.0, object), an id that is no
  string, number or null, an answer that is not a result or an error
  alone, and, in 2.0, an error without an integer code within ±(2⁵³ − 1)
  and a string message; an empty batch is one invalid envelope. A 1.0
  call has an id, `null` for a notification, and a 1.0 answer holds the
  one of `result` and `error` that is not `null`. Params, results and
  data are the document's own nodes. It is a module of `json` since it
  needs nothing else, and `http` is in the same layer.
- With the `serde` feature, `strict` reads JSON through serde into a
  caller's types as `serde_json` does, a struct, at any depth, from an
  object alone, so a reader in Rust refuses the array its twins refuse.
  With it, `canonical` writes a `serde_json::Value` as
  `Document::canonical` writes the same value read from text, and
  `Node::to_serde` hands a value read here over as one, so a caller that
  holds its values in serde neither writes them as text nor reads them
  again.
- With the same feature, `strict::unique` reads a stranger's text in one
  call: within `Limits` and with each key of an object once, as
  `parse_unique` reads it, then through serde as `strict` does. It is
  refused as `strict::ReadError`: the bounded reader's error, or the line
  and column serde stopped at. A byte order mark is refused or passed
  over as the caller's `strict::Mark` says. `strict::unique_bounded`
  reads bytes the caller has bounded, however many they are.
- A TypeScript package reads as the crate reads, with each value's
  bytes, a key written twice noticed and the same refusals by the same
  kinds, writes `quoted`, `compact` and `indented` as `quoted`,
  `New::compact` and `New::indented` do, and edits as the crate does, half
  a surrogate pair written as U+FFFD, writes and reads JSON-RPC as
  `rpc` does, and writes a document's canonical form as
  `Document::canonical` does, refusing it by the same kinds.
  The packages that read a stranger's JSON (`oauth`, `gateway`,
  `activitypub`, `forge`) read it with it. `Node::duration` reads a
  number as a span of time in seconds or milliseconds, in decimal as it
  is written, fraction and exponent included, a part of a nanosecond
  taken as a whole one, and nothing for a number below nothing or longer
  than a `Duration` holds. `vectors/json/` holds every answer.
- The extension's `Lunarlight\Json\…` answers every one of them over the
  crate, the canonical form among them: a text taken as the bytes it was
  read as, and what a value says told by methods, so that a dump of a
  document or a node shows where a value is and not what it says. Its
  `JsonError`, `PointerError` and `RpcInvalid` implement
  `Problem\Explain` where the build carries `problem`.

## L1 `lunarlight-yaml` (Rust + TS, ext)

- YAML a stranger wrote, read within bounds into the values the core
  schema of YAML 1.2.2 says it holds, whatever a `%YAML` directive says:
  `yes`, `no`, `on`, `0b101` and `2001-12-14` are text, as YAML 1.1 did not
  read them. The syntax is YAML 1.2, as `saphyr-parser` reads it. `read`
  reads the one document of a text and `read_all` every document of a
  stream, each value a `Node` that knows where it starts. What readers
  disagree on is refused by name: any tag, a merge key, a key that is not
  a scalar or is written twice, an alias inside the value it names, and an
  integer that 64 bits do not hold. An alias is the very node its anchor
  is on, never a copy. The bytes, the depth and the number of values are
  bounded, each counted with every alias expanded as the text is read, so
  a "billion laughs" is refused at the first alias that passes a bound and
  nothing is expanded to find out. An error is a kind, a byte offset and a
  line, never a part of the document, and behind the `problem` feature it
  explains itself as a `Problem`. `vectors/yaml/` holds the YAML test
  suite's cases beside its own.
- A file of settings may name a value it keeps elsewhere by a tag its own
  program reads, as `password: !secret db_password` does. With
  `Options::tags`, off by default, a tagged scalar is read as the text it
  says, with its tag as written, which `Node::tag` answers; a tag is not
  followed, so `!!int 5` is the text `5`. A tag on a sequence or a
  mapping is still refused. A value set over a tagged scalar takes the
  place of its tag too: what the caller wrote is the value, and a tag such
  as `!secret` would make it mean something else.
- A plain `<<` is a merge key, a type of YAML 1.1, and is refused by
  default. With `Options::merge_keys(MergeKeys::Plain)` it is the key `<<`
  it is written as, as a reader of the core schema alone reads it and
  GitHub reads a workflow: nothing is merged, since the readers that merge
  disagree on what a merge says, and a key twice is refused still.
  `MergeKeys` is a closed set, `refused` and `plain`, found by its name.
- A `Yaml` is a file read once, `Yaml::read(text, options)`, and edited
  an edit at a time. It keeps its document between edits, so an edit reads
  only the text it writes, and that read is the document the next edit
  starts from; `text()` is the file as it is, `original()` as it was read,
  and `get(path)` finds a value of it. A refused edit leaves the file as it
  was. A file that holds no document takes a key `put` into it, and every
  other edit refuses it as `empty`.
- `Yaml::set` writes a scalar at a path with every other byte of the text
  as it was, comments and blank lines among them, in the style the old
  value was written in where that style holds the new one; `Yaml::put`
  also adds the keys on the way that a block mapping does not have, each
  on a line of its own after the mapping's last member, at the column of
  its keys and with the line end of the text's first line, as `lines`
  reads it, a lone `\r` among them. A path to a key or an index
  that is not there, through a scalar, to a sequence or a mapping, through
  an alias or an anchor, or that would add a key to a flow mapping is
  refused, each by a kind of its own, and so is a key added that would be
  written in more than 1024 characters, which a reader takes for no key
  on its line: `long_key`, before anything is written. The text written
  is read again and held to the old one, event for event, but for the
  value set or the keys added: where it says anything else, the edit is
  refused as `layout`.
  `config` and `markdown`'s front matter edit YAML with it.
- `Yaml::put_at` puts a key as `put` does, but before the member at an
  index of its mapping, above the comments right above that member. A key
  that is there is set where it stands.
- **What is written is a `Tree`**: a `Scalar`, or a sequence or a mapping of
  values. In a block it is lines of its own, a mapping and a sequence
  indented past their key as far as the text's first of each is, and in
  brackets it is in some of its own. Over a scalar it goes below the key,
  and the comment beside the scalar stays beside the key; a sequence or a
  mapping that is there is not written over, as its comments would go with
  it. What is read back is held to the value asked for, item for item and
  key for key.
- A null, `a:` with nothing after it among them, is where a collection is
  made: a sequence by an item pushed, and a mapping by a key put under it.
- `Scalar::Tagged` writes a text with its tag, `!secret db_password`, where
  the options take tags. A tag YAML does not write as one is refused as
  `tag`.
- `Yaml::push`, `Yaml::insert_at` and `Yaml::remove_at` add a value to a
  sequence and take any item out, in a block or in brackets, every comment
  that is not on the item's own lines kept above what it stands above.
  `[]` is left where the last item goes. The text is read again and held to
  the old one, event for event, but for the one item: where it says
  anything else, as where a comment left behind would be a line of the
  block above, the edit is refused as `layout`.
- A text set over a literal or a folded block is a block of that mark at
  its column, with the chomping indicator that says how the text ends, and
  an empty line more in a folded one where the block would join two lines.
  It is quoted where no block can hold it there.
- `Options::quoting` says which readers an edit quotes a text for, a
  closed set found by its name: `core`, the default, and `yaml_1_1`, which
  also quotes each word and form <https://yaml.org/type/> gives a type,
  such as `no`, `1:30` and `2001-12-14`. A form its readers differ on is
  quoted. How a text is read does not change.
- A TypeScript package reads, refuses and edits as the crate does, with
  the same options, and answers `vectors/yaml/`.
- The extension's `Lunarlight\Yaml\…` answers every kind of
  `vectors/yaml/` over the crate: `Yaml::read()` and `readAll()` within
  `Options` and their `Limits`, a `Document` of `Node`s, `Sequence`s,
  `Mapping`s and `Key`s whose texts are behind methods, an `Edit` file
  that `Edit::read()` makes and `get()`, `set()`, `put()`, `putAt()`,
  `push()`, `insertAt()` and `removeAt()` edit, a `Tree` that
  `Tree::sequence()`, `mapping()` and `tagged()` make for them to write, the enums `Style`, `MergeKeys`, `Quoting` and `Reason`, and `YamlError`,
  whose `at`, `textLine` and `most` say where and which bound, and which
  implements `Problem\Explain` where the build carries `problem`. A text
  that is not UTF-8 is refused as `syntax` at its first byte that is no
  part of a character.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.

## L1 `lunarlight-toml` (Rust + TS, ext)

- A TOML file another program owns, read and edited a value at a time with every
  other byte as it was. `Toml::read` reads the file's structure as TOML 1.1 has
  it: its headers, arrays of tables, dotted and quoted keys, strings with their
  escapes, arrays and inline tables, each with where it is written. How a number
  or a date is spelt is left to the reader of the program the file is for.
- A file answers the `Value` at a key path, each step a key of a table or the
  index of an item of an array from `0`; `keys`, the keys of a table in the
  file's order; `len`, the items of an array; and `span`, the bytes a value is
  written in. A table no one value writes answers the empty span at the first
  byte that names it.
- `set`, `put`, `insert`, `insert_at`, `remove`, `rename`, `push`, `clear`,
  `splice` and `comment` change the file where a person would. A line added
  takes the line end of the file's first line, as `lines` reads it, and lines
  are taken out as `lines` takes them.
- `quoted` and `quote_into` are the one writer of a TOML string: a basic string
  on one line. They escape what such a string cannot hold as it is, `"`, `\` and
  the control characters U+0000 to U+001F and U+007F: by its short escape where
  TOML 1.0 has one, `\b`, `\t`, `\n`, `\f` and `\r`, and by `\u` and four
  capital hexadecimal digits otherwise. Every other character is written as it
  is, those past ASCII among them, which TOML lets a string hold. So every TOML
  1.0 reader reads back the text. `bare` reads a word written without quotes as
  the boolean or the integer it holds.
- `spelt` says what a word written without quotes is where it is spelt as TOML
  spells one, a `Spelt`: a boolean, an integer of any size, a float, a date and
  a time with their offset or of no one place, a date, or a time. A decimal
  integer has no leading zero, a `_` stands only between two digits, a float has
  digits on both sides of its `.`, a date is of the calendar, and a time's
  seconds may be left out, as TOML 1.1 lets them. `Toml::spelling` holds every
  such value of a file to it and refuses the first that is none as `toml`, at
  its first byte: reading leaves that to the program the file is for.
- A file is read within `Limits`, a mebibyte and a hundred thousand lines by
  default, and arrays and inline tables nest at most `MOST_DEPTH`, 80, deep. A
  file past a bound is refused whole, and so is an edit that would make one.
- An `Error` is a `Kind`, the byte, the line and the column it is at, and the
  key path of its setting, never a part of the file. A `Refused` holds the
  `Reason` a TOML reader, or the program, refuses the file for, and carries a
  fix, a sentence of the catalog that a reader has in their own language.
  `Error::refused` reads another reader's refusal into that place, and
  `Error::setting` places a setting a program refuses by a check of its own.
  Behind the `problem` feature it explains itself as a `Problem`.
- The TypeScript package is pure, and reads, edits, writes and refuses as the
  crate does. Vectors under `vectors/toml/`.
- PHP's extension carries it under `Lunarlight\Toml\`: a `Toml` edited in
  place, a `Value` built and read back, and a `TomlError` whose key path is
  behind `path()`, as the crate's is.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments, the path of a setting private.

## L1 `lunarlight-wrangler` (Rust only)

- A Worker's Wrangler file, read for what it deploys: `Wrangler::toml`,
  `Wrangler::json`, which takes a wrangler.jsonc, and `Wrangler::read`,
  by the file's name. Nothing touches a disk.
- **A key at a time.** Only the keys named here are read, each by its
  path through `toml`'s `keys`, `len` and `get` or `json`'s document, so a
  float or a date elsewhere in the file leaves them whole. A key it does
  not know is passed over.
- **JSON with comments.** Each comment, and each comma before a closing
  bracket, is blanked byte for byte, a line's end kept, before `json`
  reads it, so a refusal is at its line and column in the file.
- **A `Deployment`**: the Worker's `name`; `triggers.crons`, none where
  the file writes no `crons`, as a deployment then keeps the triggers it
  had; each `Binding`, by its `BindingKind` and the name the Worker
  reaches it by; and the queues of `queues.consumers`.
- **The bindings**: the arrays `kv_namespaces`, `r2_buckets`,
  `d1_databases`, `durable_objects.bindings`, `queues.producers`,
  `services`, `analytics_engine_datasets`, `vectorize`, `hyperdrive`,
  `workflows`, `send_email`, `mtls_certificates`, `dispatch_namespaces`,
  `secrets_store_secrets` and `pipelines`; the tables `ai`, `browser`,
  `version_metadata` and `images`; `assets` where it names a binding; and
  each key of `vars`. One of a Durable Object or a Workflow names the
  class it runs, `class()`, and is refused `shape` without a
  `class_name`, as Wrangler refuses it.
- **A variable.** `var(name)` is the text of one variable, and none where
  it is unset or holds no text. A file may hold a credential there, so a
  `Deployment` shows the names of its variables and no value.
- **Environments.** Each key of `env` is one, in the order the file writes
  them. It inherits `triggers` and `assets` where it writes none, and its
  name is its own or the file's with `-` and its name after it, as
  Wrangler names it. No other binding is inherited.
- **A check.** `untriggered` names the crons a Worker has jobs for that no
  trigger fires, and `unhandled` the triggers no job is for, each compared
  character for character, as the runtime names the cron that fired and
  `moth-workers`' `Worker::cron` takes it.
- `WranglerError` is `toml` or `json`, with the reader's refusal as its
  source, `shape` for a key that holds what Wrangler does not take there,
  with its key path from `at`, and `unnamed`. Its text never quotes the
  file. No twin and no vectors: a deployment is checked where it is built.

## L1 `lunarlight-sse` (Rust + TS, ext)

- `sse` reads, writes and resumes Server-Sent Events as the HTML standard
  defines them. `Parser` reads one connection fed in chunks, and any split
  of a stream gives the same events, the same reconnect state and the same
  refusal. `Frame` writes an event, and a writer cannot be made to start a
  field: an id or a name that would end its line is refused. `Reconnect`
  is the last event id a `Last-Event-ID` header can carry, as `http`'s
  rule of a header's value says, and the wait `retry` asked for: an event
  keeps the id its stream set, and the reconnection keeps the last before
  it that the header can carry, so a stream cannot stop its reader
  reconnecting. An id to resume from that the header cannot carry is
  refused (`id_unsendable`).
- The bytes of a line, of one event's data, and held at once are bounded
  by `Limits`. An event's `Debug` says how long its data is, never what it
  says. Vectors under `vectors/sse/`, which the TypeScript package
  answers with the same parser, writer and reconnect state.
- The extension's `Lunarlight\Sse\…` answers every kind of
  `vectors/sse/` over the crate, each stream fed in every split the
  vectors ask for: `Parser`, whose `feed()` answers the events a chunk
  completed and, where the chunk is refused, hands the ones before the
  refusal by `beforeRefusal()`; `Event`, whose data is behind `data()`;
  `Reconnect`, a wait in milliseconds; `Frame`; and `SseError`, whose
  `Reason` is the crate's kind and whose `most` is the one a stream
  passed.
- What each refusal says is a message of the crate's catalog, and `said()`
  its id with its arguments.

## L1 `lunarlight-csv` (Rust + TS, ext)

- CSV read from the bytes a person or a tool exports. `Reading` reads
  bytes through `lines`: UTF-8 without its byte order mark, UTF-16 in the
  byte order its mark says, and, where the caller asks, bytes that are not
  UTF-8 as Windows-1252. It reads text already read too, its mark left out.
  Each row has its cells and the line it starts on.
- A cell may be quoted, and then holds the delimiter, a line end or a
  doubled quote; a quote opens a cell only at its very start. A row ends at
  `\n`, with the `\r` before it outside quotes; a `\r` inside quotes, and
  one no `\n` follows, is a character of its cell.
- The delimiter is a `Delimiter`, one of `,`, `;`, tab and `|`: the
  caller's, or the one under which the first row has the most cells, the
  first of them on a tie and `,` where none cuts it.
- `Limits` bound the file's bytes, counted before they are decoded, its
  rows, one row, the cells of a row and of the whole file, and one cell,
  each held as the file is read, where a character starts; a row's line end
  counts toward none. A refusal is `lunarlight_lines::Refusal<Kind>`, as
  every reader's is: it names the limit, and is at the byte of the file the
  row starts at and on that row's line, a file of more rows than are read
  at the first row past them. A byte that is not text is refused at its byte
  and line, never replaced, and a file of more bytes than are read at the
  limit.
- `Writer` writes a row, its cells guarded and quoted, ended with `\r\n`;
  `MARK` is the byte order mark that makes Excel read UTF-8. A cell is
  quoted where it holds a quote, a line end or any of the four delimiters,
  so that it reads back whole whichever a reader finds, or starts with a
  byte order mark, which a reader takes for the file's own at its start.
- `guarded` puts a `'` before a cell a spreadsheet would run as a formula:
  one that starts with a tab or a carriage return, or whose first sign
  after spaces, tabs and line ends is `=`, `+`, `-`, `@` or a full-width
  form of one, as OWASP advises, but a plain decimal number (an optional
  sign, digits, and optionally one `.` or `,` and digits, as `-5`, `+5.5`
  and `-12,50`), which a spreadsheet reads as a number. A cell of `'`s before such a cell
  is guarded too, so `unguarded` takes the guard off exactly where it was
  put on and every cell reads back as it was written.
- `statement` reads its CSV files through it. Vectors under `vectors/csv/`,
  which the TypeScript package answers too.
- The extension's `Lunarlight\Csv\…` answers every kind of
  `vectors/csv/` over the crate: `Reading` with its `Limits`, a `Table`
  of `Row`s whose cells are behind methods, `Writer`, `Guard`, the enums
  `Delimiter` and `Reason`, and `CsvError`, whose `fileLine`, `at` and
  `most` say where and which limit, and which implements
  `Problem\Explain` where the build carries `problem`.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.

## L1 `lunarlight-gitconfig` (Rust only)

- git's config files read as git's own reader, `config.c`, reads them, with
  no `git` to run, so that a program in a checkout knows where `origin`
  points and who commits. Nothing touches a disk: the caller finds and
  reads each file.
- `GitConfig::read` reads a file's text into its settings, in order, and
  refuses it on the line git refuses, by an `Error` of a `Kind`: `header`,
  a section's header not written as git writes one; `key`, a line that is
  no header, setting or comment, or a name followed by something other
  than `=`; `escape`, a `\` before a character git does not escape;
  `unclosed`, a quote its line does not close; or `too_large`, past
  `Limits`, a mebibyte by default, refused before it is read. A refusal
  at the end of a file is on its last line, where git names the line after.
- An `Entry` has its section and its key in lower case and its subsection
  as written: `[remote "origin"]`, where a `\` before any character is
  that character, and the older `[remote.origin]`, which holds it in lower
  case; a dot in a section's name parts it from a subsection. A value has
  the white space around it left out and that inside it kept, a quote's
  marks left out and its white space kept, a `#` or `;` outside quotes
  starting a comment, and `\t`, `\b`, `\n`, `\\` and `\"` read, a `\` at
  a line's end carrying it on. A name with no `=` has no value, which git
  reads as true. A byte order mark before the file is passed over, a
  `\r\n` is one line end, and a setting before any section is kept with
  an empty section, which no name reaches. A header may have a setting or
  a comment after it on its line.
- `get` and `all` reach a setting by the name git writes, the section and
  the key in any case and the subsection everything between the first dot
  and the last, as written; `get` answers the last, which git reads.
  `subsections` names a section's subsections, each once, in order.
- Includes are the caller's: `includes` names each `[include]` and
  `[includeIf "<condition>"]` path with its condition as written, and
  `with_includes` puts the config of each file the caller reads in the
  include's place, so the settings after it override the file's. Whether
  a condition holds, where a relative path or `~` leads, and how deep to
  go are the caller's.
- `remote_url` is the first `url` of a remote, as git fetches from it,
  rewritten by the longest `url.<base>.insteadOf` that starts it, the
  first of two as long. `Remote` reads a URL into the host of its forge,
  in lower case, without a port and an address of IPv6 in its brackets,
  and the repository's path, without `.git` or a `/` at either end: from
  `scheme://[user@]host[:port]/path` and from `[user@]host:path`, where no
  `/` comes before the `:`. A path on the machine, a `file://` URL and a
  path of fewer than two names, or with an empty one, are none. It keeps
  no user or password.
- `author` and `committer` are `author.*` or `committer.*` where the config
  gives them, else `user.name` and `user.email`, a name with no value
  passed over; the environment, which git reads first, is the caller's.
- `git_dir` reads a `.git` file, which a linked worktree or a submodule
  holds in place of a directory, as git does: `gitdir:`, a space and a
  path, with the line ends after it left out.
- A `GitConfig` prints how many settings it has and an `Entry` its section,
  its key and the lengths of its subsection and its value, never a
  subsection or a value: a remote's URL may carry a token, and a
  subsection is often a URL.
  The error explains itself behind `problem`, and what it says is a message
  of the crate's catalog. Vectors under
  `vectors/gitconfig/`, those named `git-…` answered by git itself.

## L1 `lunarlight-re2` (Rust only)

- A regular expression in RE2's syntax, as Go's `regexp/syntax` parses it
  with the flags `regexp.Compile` gives it, written as the expression of
  the `regex` crate that matches the same text. `codeowners` reads
  Forgejo's patterns through it, and `promql` a label's matchers.
- `rust` answers a text, which the caller compiles within bounds of its
  own. Each part whose reading differs is written out: `\d`, `\s`, `\w` and
  `\b` as their ASCII classes, every member of a class as an escape, so
  `[`, `&&`, `--` and `~~` in one are characters, and `\Q…\E`, an octal
  escape and a `{` that opens no repetition as the characters they are.
  Flags set alone between an item and its repetition come after both.
  Every group is written as a plain `(`, since Go takes names Rust
  refuses (one that starts with a digit, one name given twice); `written`
  answers the text with Go's name of each group, for `$name`.
- What Go refuses is refused, in Go's words: `a**`, `x{1001}`, `(x{40}){40}`,
  `\<` and the flags `x`, `u` and `R`, all of which Rust reads. A Unicode
  class, `\pL`, is refused too, since its tables are not carried.
- The one `Error` is of kind `not_re2`. Its sentence quotes the part of the
  expression it is about, as Go's does, and its `Debug` leaves it out.
  Behind the `problem` feature it explains itself as a `Problem`.
- What it writes is Rust's own syntax, which no other language reads, so the
  vectors under `vectors/re2/` ask what that matches: the cases of Go's own
  tests, answered by Go. Left out of them are a Unicode class, which is not
  read, a text that is not UTF-8, and nesting past a thousand, which Go
  refuses and the `regex` crate does where it compiles.
- What a refusal says is a message of the crate's catalog, in Go's words in
  English, and `said()` its id. The part of the expression it quotes is
  private in it.

## L1 `lunarlight-exposition` (Rust only)

- Metrics in the texts a Prometheus server scrapes, read and written:
  `Format::Text`, versions 0.0.4 and 1.0.0, and `Format::OpenMetrics`,
  versions 0.0.1 and 1.0.0. `Format::told_by` tells which a `Content-Type`
  names, by the type as Prometheus does, and refuses the protocol buffers
  and OpenMetrics 2.0, which is experimental, each by its own kind.
- `read` answers a `Family` for each name, in the order first named: its
  type, help and unit, and its samples, each with the `Part` of the family it
  is, its labels, its value as a double, its moment and its exemplar. A
  sample whose name is no declared family's is a family of its own, of
  the type unknown. `Family::began` is when a counter began, from its
  `_created` sample.
- **The grammar is Prometheus' own readers'.** The text format takes blanks
  anywhere between two tokens, skips other comments, needs no comma between
  labels and no last line end. OpenMetrics takes one space where it writes
  one, no blank line and no other comment, and must end with `# EOF`. A name
  between quotes in the braces is the metric's in either.
- **What either refuses, as Prometheus does.** A label given twice, a value
  past the largest double or in hexadecimal, a type the format has not, a
  unit its name does not end with. One fault refuses the whole text, by a
  `Kind`, its byte and its line, with no part of the text.
- A bucket's bound and a summary's quantile are respelled as OpenMetrics
  spells them, `1.0` for `1`, which is what Prometheus stores since its
  version 3, whichever format a scrape is in. `Reading::as_written` leaves
  both as the exporter wrote them.
- `Limits`: 16 MiB, 20 000 families, 200 000 samples, 64 labels of a sample
  and 16 KiB of one text by default, each checked before the memory it
  bounds.
- `Writing` writes families in either format, whichever they were read in.
  Names are written with `_` for what older readers do not take, or as they
  are between quotes with `utf8`. A part the text format has no type for is
  a gauge of its own; it has no units and no exemplars. An exemplar whose
  labels pass 128 characters is left out, as OpenMetrics asks.
- A family Prometheus' readers would refuse is not written: `write` answers
  a `WriteError`, whose `reason()` is a `WriteKind` (`empty_name`, `name_label`,
  `written_alike`, `empty_label`, `foreign_part`) and the family's place in
  the slice, with no name in it.
- `number` holds the spellings: a number read, a bound's, Go's `%g`, a
  moment in seconds and one read exactly from its digits. A double is cut
  to a whole number, and a whole sample written as a double, through
  `lunarlight-number`.
- **Native histograms are not read.** Neither format has them in a stable
  version: Prometheus scrapes them as protocol buffers.
- Labels may hold anything, so `Debug` shows their names alone.
  `MediaError`, a refusal and a `WriteError` explain themselves behind the
  `problem` feature, and each
  says a message of the crate's catalog. Vectors under
  `vectors/exposition/`.
- Rust only (ADR-0007): an application in another language writes its own
  metrics through `trace`, and what scrapes is a server or a tool.
