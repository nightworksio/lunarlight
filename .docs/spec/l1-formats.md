# Lunarlight — specification, L1 formats

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the values that
read and write a text in a written form, a data format, a stream of
events or a name in code. Versions, identifiers and URLs are
in [L1 names](l1-names.md), the readers of archives in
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
  whole.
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
- An error is a kind, a byte offset and a line, never a part of the
  document.
- What each refusal says, a pointer's, an envelope's and `strict::Unread`'s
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
  refused as `strict::Unread`: the bounded reader's error, or the line
  and column serde stopped at. A byte order mark is refused or passed
  over as the caller's `strict::Mark` says.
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
  whose `at`, `textLine` and `limit` say where and which bound, and which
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
  fix. `Error::refused` reads another reader's refusal into that place, and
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
  `Reason` is the crate's kind and whose `limit` is the one a stream
  passed.
- What each refusal says is a message of the crate's catalog, and `said()`
  its id with its arguments.

## L1 `lunarlight-codegen` (Rust + TS, ext)

- `codegen` is what a code generator writes for Rust, TypeScript (which
  JavaScript reads alike), PHP and Python. A name is split by `words` and
  joined by a `Casing`, which are `named`'s and exported here too, so a
  generated name holds no letter that looks like another and is cased the
  same in every language.
- Each language's reserved words for a type, a function, a variable and a
  member are written out from the source each cites: the Rust Reference
  (edition 2024), ECMAScript 2025 and TypeScript's checker, the PHP Manual
  (read in any case), and Python 3.13's `keyword.kwlist`. `unreserved`
  writes a raw identifier in Rust where one can be and `_` after the word
  elsewhere; `identifier` cases a text, puts `_` before a leading digit,
  and gives none for a text without a word or in kebab case.
- `Scope` holds the names of one scope, of one place in one language, and
  no two of them are one name. `numbered` writes a name as `identifier`
  does and gives one that is taken the first number from 2 that frees it,
  a word after it as the casing joins one (`user_id_2`, `UserId2`, `V1_2`);
  the generator names its own fields and variants through it.
- `reported` cases a text itself and takes the name as it is, or refuses
  it as an `Unnamed`, the first that holds of: `empty`, `malformed`,
  `long`, `reserved`, `taken`, which names the first source beside the
  second, and `full`. `a.b` and `a_b` are one name in snake case, so the
  second is `taken`. A call that is refused takes nothing.
- Before any of those, `reported` refuses as `malformed` a text that
  holds a letter of any script, a number or a combining mark beyond
  ASCII, and names the first of them as `held`: `café` is not `caf`, and
  `e` with U+0301 is not `cafe`. Punctuation, a symbol or a space beyond
  ASCII ends a word as `.` does. The letters, the numbers and the marks
  are `unicode`'s tables in every language.
- A scope's name is ASCII letters, digits and `_`: Rust reads names in NFC,
  Python in NFKC, ECMAScript and PHP as written, and which characters each
  takes changes with its version of Unicode, so no name beyond ASCII is
  one. Two names differ by every byte, but in PHP's types and functions and
  in a scope asked to fold case, for PHP's methods and for files. A scope
  holds 1024 names of 255 bytes unless bounded otherwise, and does not
  nest: the names around it are handed to `keeping`.
- `literal` writes a string literal the language reads back as exactly its
  text: the quote, the backslash and PHP's `$` escaped, and every control
  character, every character `shown` calls invisible and every space other
  than U+0020 written as the language's escape, all of non-ASCII on
  request. It takes the preferred quote unless the other needs fewer
  escapes, and never writes a form that interpolates.
- `Writer` indents lines and writes doc comments and comments whose text
  ends nothing early: no `*/`, no PHP `?>`, no line separator, and no
  coding declaration on Python's first two lines. It uses `shown`, in the
  layer below. The TypeScript package answers `vectors/codegen/`.
- `property` writes a property's name as TypeScript and JavaScript read
  one in an object, an interface, a type or a class. A name of ASCII
  letters, digits, `_` and `$` that no digit starts is bare, a word the
  language keeps among them, since a property is named by any
  `IdentifierName`. Any other is a string literal in the style asked for.
- A name beyond ASCII is quoted, since the letters a compiler reads bare
  change with its version of Unicode. A name of digits is quoted too: bare
  it is a number, which names the property its value is spelled as, so
  `1.0` would name `1`.
- `__proto__`, `constructor` and `prototype` are computed names,
  `["__proto__"]`. In an object literal `__proto__: v` sets the prototype
  whether or not the name is quoted (ECMAScript, Annex B.3.1), and in a
  class `constructor` is the constructor either way. The generator names
  the members of an interface through `property`.
- The generator writes Rust as rustfmt writes it in the 2024 edition and
  TypeScript as Prettier writes it, each with its defaults, so that
  `cargo fmt --check` and `prettier --check` find nothing to change in a
  file. A line a name makes wider than 100 columns in Rust or 80 in
  TypeScript is broken where the formatter breaks it.
- In Rust that is a field, a type alias, a variant, a `derive`, a
  `rename` or a `tag`, and the order of each `pub use`. The `impl` that
  reads an open enum is marked `#[rustfmt::skip]`, since rustfmt breaks
  an arm of a pattern and a name in more ways than its width says.
- In TypeScript that is a union, an array of one, a tuple and an object
  of any key, in an alias or a member. A line Prettier lays out by a rule
  the generator does not hold is written under `// prettier-ignore`: a
  type nested deeper than those, and a member named beyond ASCII, whose
  quotes Prettier takes off where it reads an identifier.
- A number of the schema is written in TypeScript as Prettier writes the
  literal: `2.50` as `2.5`, `1E+05` as `1e5` and `3e00` as `3`, with `1.0`
  and `100` as they are.
- A width is counted in characters. A name in the JSON with a character a
  terminal shows two columns wide, or none, is laid out by its count.
- `inert` writes a text from anywhere for a doc comment, so that what reads
  one besides the language takes it for plain text. A line loses the spaces
  and tabs around it. `` \ ` * _ [ ] | ~ @ `` are each written after a
  backslash, and `&`, `<` and `>` as `&amp;`, `&lt;` and `&gt;`, which a
  reader of HTML takes for text too.
- Where a line starts with `#`, `+`, `-`, `=`, `:` or `.`, that mark is
  written after a backslash, and so are the `.` or `)` after the digits a
  line starts with, the `:` before a `/` and the `.` after `www`. `{`, `}`
  and quotes stay, and so do `--` and `...`, which rustdoc alone writes as
  other characters.
- What that stops, by its reader: in Rust a fenced or indented block, which
  `cargo test` runs, a link to an item and HTML; in PHP a tag at the start
  of a line and `{@inheritdoc}`; in TypeScript a tag, `{@link}` and the
  Markdown of a hover; in Python a line `doctest` runs and a directive of
  reStructuredText. `Writer::doc` then keeps the comment or the docstring
  from being closed and shows each character that hides or ends a line.
- `span` writes a text as Markdown's inline code, on one line, between runs
  of backticks one longer than the longest it holds, a space inside each
  where it starts or ends with a backtick or a space. Nothing in it is
  escaped, so it is for a reader of Markdown.
- `Generator` writes the types of a client from `schema`'s model, a rank
  below it in its own layer (SPEC 2.2): a file for each type, in the order
  of their paths, each opening with a comment that says it is generated.
  The document's type takes the root's name (`Root` by default), and a
  type written in place takes one made from where it is (`PetOwner`,
  `PetTagsItem`, `ShapeCircle`). `mod.rs` and `index.ts` are no type's
  file, and every other name the generator keeps for itself starts with
  `_` and a letter, which no name made from words does.
- A named type keeps its name where every language writes a type by it, a
  capital and then letters, digits and `_` (`PanelArray_of_Downloader`),
  and takes one made of its words otherwise (`body-setup-answer` makes
  `BodySetupAnswer`); a word a language keeps is spelled as any is. Rust is
  told that a `_` within such a name is meant, so it does not warn of it.
- An untagged union whose options written in place are each an object of
  one member that is always there, no two of one member, as serde writes an
  enum tagged by its variants' names, names each of those after its member
  (`Answer` and `indexer-protocol` make `AnswerIndexerProtocol`), by the
  casing the vectors of `named`'s `casing/` hold. Any other union names an
  option by its place (`AnswerOption2`).
- `names` (for a writer of clients) answers the name a language writes
  each named type by.
- `objects` (for a writer of clients) answers the name a
  language writes each object a value of a named type is one of by: itself
  where it is a struct or a tagged union, and of a union each option, named
  or known by its member; none where a value may be something else.
- `Opened` says which parts of a model `open` opens, asked of the parts
  themselves, and `WIDTHS` lists each `format` of a whole number's width;
  the TypeScript package and the PHP extension give these four too, held
  to `vectors/codegen/` `objects/`, `names/` and `opened/`.
- Two names of a schema that the language writes alike are a `Collided`,
  which holds each `Collision`: two types' in any case, or a type's and a
  file's the generator keeps; two fields' of one type; two values' of one
  closed set, where the language names them. `numbered` gives the second
  the first number from 2 that frees it instead, the model's names first,
  for a schema a caller cannot change: which of two is numbered can change
  as a third is added, and a client's code then names another type.
- A type named from a text whose first word
  starts with a digit (`2fa`) is named as a type (`Type2fa`), so that no
  type, module or file name starts with the `_` a digit is given.
- `open` writes types that hold what a later version of the schema may
  say, for a client released apart from its service. A closed set of
  strings and a tagged union each hold a value they do not name: a variant
  `Unrecognised` in Rust, `_Unrecognised` in TypeScript, which narrows away
  from every string that is named, and beside them a type of its own
  (`ShapeUnrecognised`), or `string` and `str` in PHP and Python.
- An untagged union is opened alike where each option has a key of its own,
  a string of a closed set or the one member of an object. Any other is
  read by the first option that takes a value, so it stays closed, and so
  does what its options hold where two of them are one kind of JSON value.
  A value of a tag that is named is read as it or refused with the reason:
  the type beside a union carries the tags it names, in `#[_Known(…)]` in
  PHP and in the field's metadata in Python, for a reader to go by.
- `shapes` writes PHP as phpstan's types of the arrays `json_decode` gives,
  for a client that builds no object: one file, `Shapes.php`, whose interface
  carries a `@phpstan-type` for each type. A field is there by its name in the
  JSON, so no two fields and no two words are written alike, and a number is
  `float|int`.
- phpstan tells the shapes of a union apart by their tag only where each says
  every member it has, so a shape leaves out what the schema allows and does
  not name. It has no type that holds itself, so a circle of types is `mixed`
  where a later one names an earlier. What an open type holds beside what it
  names is `_Unrecognised`, a string no value is.
- `shapes` writes Python as types of the dicts `json.loads` makes: a
  `TypedDict` for each object, by the JSON's names, `NotRequired` for a
  field that may be left out, made by a call where a class can hold no
  member of a name (`api-key`, `class`, `int`).
- What the model marks as a secret is in no printed form of a type, nested
  ones too. Rust and TypeScript hold it in a `_Secret`, which shows
  `[REDACTED]` and hands its value over by `expose`. Python leaves it out of a
  class's `repr`, and PHP shows `[REDACTED]` in `var_dump` and `print_r`.
- An error of reading says nothing of a secret, at any depth. Rust reads every
  type that holds one through a function that drops serde's own words, and
  writes a named list, map or tuple of secrets as a struct of one field. PHP
  keeps every parameter that holds one out of a trace. The other languages
  have no reader here, and the caller's own is to name the field alone.
- A class written in place in a secret hides each of its fields, and a value
  an open union was not generated with is taken for a secret where any type
  is one. What goes over every field by itself still prints one:
  `dataclasses.asdict`, `var_export`, `json_encode`, and the JSON serde
  writes, which is what is sent.
- An array and a dict print whole, so `shapes` of a model that holds a
  secret is refused as `shown`, with the name of each type that holds one.
- `shapes_with_secrets` writes Python's all the same, for a client whose every
  answer is a dict. Each type that holds a secret says so in its doc, with the
  fields to leave out. PHP's are refused, as they are types for phpstan alone.
- Beside those types, `_HIDDEN` maps the name of each to the paths of its
  secrets at any depth: `/token`, `/#` for any item of a list, `/#1` for the
  second of a tuple, `/*` for any member of a map and `/*!a` for any but `a`.
- A tagged union is in `_HIDDEN` by its own name, its paths after the tag's
  value (`/?kind=basic/pass`), and each variant by the variant's type too. A
  type that holds itself is named in a path (`/@Node`), which goes on there.
- `_redacted(name, value)` answers a copy with `[REDACTED]` in place of each
  secret. Where a secret may be in a value and the value is not what its type
  says, all of it is replaced. A member no type names is copied as it is.
- `defaults` writes a field that may be left out as what its schema's
  `default` says: serde's `default` in Rust, the field's own in Python and
  PHP, `@default` in its doc in TypeScript. One its type does not hold, a list
  or an object of something, and one of a union, any value or a secret is
  passed over.
- `single_option` writes one `Option` in Rust for a field that may be left
  out or null, which are then read alike. `fields_in_place` writes a variant's
  fields in the variant; serde refuses an unknown member for a whole enum or
  not at all, so one is refused only where every variant is closed. An open
  union keeps a struct for each.
- Rust is serde's: a struct for each object, `deny_unknown_fields` where
  it is closed and a flattened map where its other members are typed;
  `#[serde(tag = ...)]` for a tagged union, each variant a struct of its
  own, and `#[serde(untagged)]` for any other; a unit enum for a closed set
  of strings, and `serde_json::Value` for any other set. A field that may be
  left out is an `Option` skipped where it is `None`, one that may be null
  an `Option` that must be there, and one that may be both an `Option` of an
  `Option`, `Some(None)` where it is null. A type that holds itself by value
  is boxed there, an alias that names itself is a transparent struct, and
  every path is whole (`::std::…`, `::serde::…`). `mod.rs` re-exports each
  type through `self::`, so a module named as a crate (`serde`, `uuid`) is
  never ambiguous beside it.
- A description is written through `inert` in every language, so a schema
  from anywhere runs no test of the crate its types are in, adds no tag to
  a class and shows no link.
- `live_markdown` writes each description as its schema has it, for a
  caller who vouches for the schema: a line from `@` is a tag and a link a
  link. A fenced or indented block is a block of code, but in Rust, where
  rustdoc runs one as a test: there each `` ` `` and `~` of three or more
  in a row is written after a backslash, a tab as a space and four spaces
  or more as three, so no block is left. In Python a line after `>>>` is
  one `doctest` runs.
  The writer's `doc` still escapes `*/`, `"""`, line ends, control
  characters and those that turn text around, so the comment stays whole.
- In Rust a whole number is as wide as its `format` says, `int8` to `int64`
  and `uint8` to `uint64`, a machine's own `uint` in 64 bits, and `i64`
  where it says nothing of a width. The other languages have one type of a
  whole number, whatever its `format`.
- TypeScript writes an interface for each object, a field that may be left
  out with `?` and one that may be null as `T | null`, quoted where its name
  is no identifier; a union of literals or of types for the rest, and an
  index signature that holds every field's type where other members are
  typed. Each file imports only types, and `index.ts` exports every one. An
  alias that reaches itself through aliases and unions alone, which
  TypeScript refuses (TS2456), is `unknown`.
- PHP writes a final readonly class for each object in one namespace
  (`Types` by default), its fields promoted in its constructor, those that
  must be there first, with a phpstan `@param` where PHP's type says less;
  a string-backed enum for a closed set of strings, an interface for a
  tagged union, which each variant implements and whose tag is a field with
  its value as its default, and an alias or an untagged union written where
  it is named, `mixed` where it names itself again. A field that may be left
  out is `_Unset::Unset` where it is, and one named apart from the JSON
  carries the JSON's name in `#[_Json('…')]`, an attribute `_Json.php`
  declares.
- Python writes a `kw_only` dataclass for each object and a `type`
  statement (Python 3.12) for the rest, with every annotation read late and
  the types a module names imported for a checker alone. A field that may
  be left out is `_UNSET` where it is; one named apart from the JSON holds
  the JSON's name in its metadata, under `"json"`, and no field is named as
  a built-in type an annotation names. A reader that resolves the
  annotations at run time hands over the package's names as the local ones:
  `typing.get_type_hints(Pet, localns=vars(package))`.
- `kept` hands every file to a grammar of the language before it keeps
  any, and keeps none where one is not read back. The tests read every file
  back with syn, oxc and php-rs-parser in Rust, and with TypeScript's
  compiler, `php -l` and Python's `ast` in the TypeScript package. The
  vectors under `generate/` hold the files each language writes for a
  schema.
- The extension's `Lunarlight\Codegen\…` answers every kind of
  `vectors/codegen/` over the crate: the enums `Language`, `Place` and
  `Quote`, each language's operations a method of its case
  (`Language::Rust->identifier()`, which takes `Lunarlight\Named\Casing`),
  a `Style` and an `Indent`, a `Writer` whose calls
  each answer the writer itself, so they chain, with `Writer::inert()` and
  `Writer::span()` for what a doc comment is handed and
  `Writer::property()` for a property's name, and a `Generator` of a
  `Language` whose `files()` and `kept()` take the schema's documents and
  read them through `schema` inside the extension. `kept()` hands each
  `File` to a callable grammar, and a file it does not read back is an
  `Unread`; names written alike are a `Collided`, whose `collisions()` are
  each a `Collision`. A `Scope` of a `Language` and a `Place` answers a
  `Named` from `numbered()` and throws an `Unnamed` from either call,
  which says its `kind()`, the `$source` it refuses and the `$first` that
  has the name. The three refusals implement `Problem\Explain` where
  the build carries `problem`. Documents that are not a schema are a `ValueError` that says
  why and where, as `schema` does.

## L1 `lunarlight-schema` (Rust + TS)

- `Schema` reads a JSON Schema of draft 2020-12 from the documents a caller
  hands over, each under a name: a path, resolved as RFC 3986 resolves a
  reference against a base of a scheme nothing else uses, or a URI. A
  `$ref` is resolved against its document's URI or its nearest `$id`, to a
  document, or to a schema with an `$id`, and then by its fragment, a JSON
  Pointer or an `$anchor`, read through `http`'s reference and
  percent-decoding. A reference to anything not handed over is refused as
  `remote`, and nothing is fetched; one to a value that is not a schema is
  refused as `unresolved`.
- The keywords taken are stated in `KEYWORDS`, in the order a check
  applies them: every keyword of the core, applicator, validation,
  meta-data, format-annotation and content vocabularies but `$dynamicRef`,
  `$dynamicAnchor`, `$vocabulary`, `unevaluatedItems` and
  `unevaluatedProperties`. A schema that uses any other keyword, anywhere,
  whether a reference reaches it or not, is refused as `untaken` with the
  keyword and its place, never read in part: a misspelling checks nothing.
  `$schema` names 2020-12 or is refused as `dialect`. `format` and the
  `content` keywords assert nothing, as 2020-12 reads them by default.
- A caller that asks for the format-assertion vocabulary gets it
  (`Schema::asserting_formats`; in TypeScript `assertingFormats` of the
  package's `./formats` entry, as its tables of IDNA2008 weigh more than
  the rest of it): a string of one of the 19 formats of 2020-12's section
  7.3 (`FORMATS`) that is not of it is off by `format`, which is applied
  after every other keyword, and a format of any other name still asserts
  nothing.
- A reader of a value that has no schema asks a text for three of them by
  name: `is_date_time`, `is_uri` and `is_uri_reference`, in TypeScript
  `isDateTime`, `isUri` and `isUriReference` of the same entry.
- Each format is read as its RFC writes it: dates and times as RFC 3339
  (a leap second where UTC is 23:59), a duration as its appendix A, a
  mailbox as RFC 5321 and 6531, a host name as RFC 1123 with each A-label
  and U-label held to IDNA2008 (RFC 5891 to 5893, by `idna`'s
  tables), addresses as `ip` reads them, a reference as RFC 3986
  and 3987, a template as RFC 6570, a pointer as RFC 6901 and its relative
  draft, and a `regex` as a `pattern` is read. Each character read is a
  work.
- A pattern is read as the part of ECMA-262's `u` mode that every
  language reads alike, and searched for by a machine of its own, in time
  linear in the text: lookaround, backreferences, Unicode properties and
  modifiers are refused as `pattern`. `\d`, `\w` and `\b` are ASCII's.
- `check` holds a value to the schema and answers the first place it is
  off: the keyword, its document and place, and the bytes of the value,
  never the value. The keywords are applied in one order, members and items
  as they are written, so the place is the same in every language. A
  number is a decimal as it is written, never a double, so `multipleOf`
  divides exactly and `1e400` is past every double; a length counts
  characters. A schema that reaches itself without reading into the value
  is refused as a `cycle` when it is read.
- `check_every` holds a value to the schema and answers every place it
  is off, each by its JSON Pointer in the value, with the first keyword
  the place does not meet. It walks a value before its parts, a
  reference before the schema's own keywords, and `allOf` and the branch
  of `if` after them, so the order is the same in every language.
- A place has one reason. A member `required` or `dependentRequired`
  asks for and the value lacks is a place of its own, at the pointer it
  would have. `anyOf`, `oneOf`, `not` and `contains` are reasons of the
  value they are asked of, and are not walked into.
- The walk stops at the first place past the count asked for and says it
  was cut, so a value that is off everywhere costs no more than that
  count. It is held to the same work and nesting as `check`.
- A pointer is written only for a place that is off, and its bytes are
  work spent, so a deep or wide value that meets its schema costs none.
- A pointer holds the value's own keys, which may be the sender's to
  keep. It is read by its accessor alone: an `Unmet` shows and prints its
  failure and the pointer's length, never its text.
- What an `Error` says is a message of the crate's catalog, and `said()` its
  id with its arguments: what is wrong a message of its own, a line, a
  byte and a limit numbers, and the document's name, the keyword and the
  place private, since a stranger may have written the schema.
- Everything is bounded by `Limits`: each document's bytes (1 MiB) and
  depth (128), the documents (256) and schemas (10,000), each pattern's
  instructions (2,000), how deep a check applies schemas within each other
  (256), and the work of one check (10,000,000: each schema applied; each
  pair of values compared, by the characters of the shorter of two strings
  and the digits of the shorter of two numbers; each member looked up, by
  its key's characters; each keyword a number is held to, by its digits;
  each of these at least one; and each pattern's instructions, a class
  counted by its ranges, for every character searched). A string's
  characters are counted once, as the value is read. Reading a model is
  held to the same work: a schema reached in place in many ways is read
  once, and each type it writes again is spent by its size.
- A limit passed is `too_large`, `too_deep` or `too_much`, with the
  `Bound` it is (`bytes`, `depth`, `documents`, `schemas`, `pattern`,
  `digits` or `nesting`; the work names none) and what it is set to, and
  `is_bound` tells it from a fault. A text the JSON reader refuses keeps
  the reader's own kind, its line and its byte; the reader's bytes and
  depth are this crate's bounds.
- `model` reads the schema into types: every `$defs` member is a named
  type, and so is every named document that says more than its `$defs`,
  by its file's name without its extension; a type is a struct, a
  tagged or untagged union, an alias, a list, a tuple, a map, a closed set
  of values, or nullable, with a field that may be left out told apart
  from one that may be null. Fields beside a `oneOf` join each of its
  options, and a string constant each option holds under one required
  name tags them where no two hold the same. An option that is only a
  `$ref` is read through for its tag, so a `oneOf` of references to
  variants that each hold the tag is tagged, and where nothing tags them
  it is the type it names. A `$ref` with a type beside it, `not`, a
  condition or a pattern of names, what has no type, is refused as
  `unmodelled` by its keyword and place.
- A caller names a keyword that marks a secret (`read_marking`,
  `x-secret`). It says `true` or `false`, anything else is `invalid`, and
  the model has what it marks as a secret type, by whatever reference it is
  reached. A comparison reads past the mark.
- A mark is never lost: where two schemas say what one value is and either
  marks it, it is a secret, and a mark the type has no place for, as on a
  union's tag or what a text holds, is on the whole value.
- A field also holds what its schema's `default` says, where that is one
  value or nothing in a list or an object, and nothing it reaches is a
  secret.
- `compare` lists what changed from one model to another, each named
  type and the entry in turn, and says for each change whether it breaks a
  client that reads values of that type, one that writes them, or both: a
  field gone, retyped or now optional breaks a reader; one now required,
  a value no longer taken, a closed object, or a field gone where the
  members beside the fields are closed or typed narrower than any value
  breaks a writer; a type, field or value added, or a variant added to a
  tagged union, breaks neither.
- An untagged union whose options each have a key of their own, as `open`
  reads one, is compared by those keys, wherever each option is written: one
  added breaks neither, and one taken out both. An object is at `|key`, and
  a string at the union's place with `= "string"` after it. Any other is compared option by option, at
  `|n`, and one with an option more or fewer is retyped, since an option
  added can change which one a value is read as.
- The official JSON Schema Test Suite's cases for 2020-12 are vectors,
  a vector of each case, which expects the suite's answers or the refusal
  of a keyword not taken.
  The TypeScript package answers `vectors/schema/` with its own code,
  the pattern machine among it, and neither binding carries it.

## L1 `lunarlight-typed` (Rust only)

- `Typed` is a type with two constants, its `NAME` and its `SCHEMA`, a JSON
  Schema of the part `schema` reads into types. `uses` adds each type the
  schema names as `#/$defs/Name`, so the compiler holds them to be there.
- `Types` holds types by their names, each once. A name added again with
  another schema is `doubled`. `insert` takes a schema made when the program
  runs, whose `$defs` are types beside it and whose `#` is the type itself.
- `Described` is one type as a value, with the types it names. `document`
  writes them as one schema, the type's own keywords first and the others in
  `$defs`, and refuses a name with two schemas (`conflict`), a format that
  is not known (`format`), a type that is no object (`shape`) and what is no
  schema (`schema`).
- `Unknown::find` names the first `format` of a schema that is not known for
  a value of its type: a text's are `schema`'s `FORMATS`, a whole number's
  `codegen`'s `WIDTHS`, and a number's `float` and `double`. It says the one
  most likely meant, unless the name is another type's.
- `refs` finds each `$ref` and `$id` of a schema and writes the references
  anew, passing over what a schema holds as data: an example or a default
  is no reference.
- No vectors: the trait is Rust's own, and what a schema means is
  `schema`'s, which has them.
- What a refusal says is a message of the crate's catalog.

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
- No vectors: what it answers is Rust's own syntax, which no other language
  reads. Its tests match texts with what it wrote.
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
  a `WriteError`, a `WriteKind` (`empty_name`, `name_label`,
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
