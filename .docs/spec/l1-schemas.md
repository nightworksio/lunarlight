# Lunarlight — specification, L1 schemas

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the values that read
what a schema or a query says a value holds, and write the code that holds
it; the data formats themselves are in [L1 formats](l1-formats.md).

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
- A date, a time and a moment are read by `calendar`'s `is_date`,
  `is_time` and `is_date_time`, and a reference, an IRI and a template by
  `http`'s `is_uri` and its kin, in TypeScript by the same names of those
  packages, which a reader of a value that has no schema asks too.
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

## L1 `lunarlight-codegen` (Rust + TS, ext)

- `codegen` is what a code generator writes for Rust, TypeScript (which
  JavaScript reads alike), PHP, Python, Go, Java and Swift. A name is split
  by `words` and joined by a `Casing`, which are `named`'s and exported here
  too, so a generated name holds no letter that looks like another and is
  cased the same in every language.
- Each language's reserved words for a type, a function, a variable and a
  member are written out from the source each cites: the Rust Reference
  (edition 2024), ECMAScript 2025 and TypeScript's checker, the PHP Manual
  (read in any case), Python 3.13's `keyword.kwlist`, and the
  specifications of Go, Java and Swift. `unreserved` writes a raw
  identifier in Rust where one can be and `_` after the word elsewhere;
  `identifier` cases a text, puts `_` before a leading digit, and gives none
  for a text without a word or in kebab case.
- `Scope` holds the names of one scope, of one place in one language, and
  no two of them are one name. `numbered` writes a name as `identifier`
  does and gives one that is taken the first number from 2 that frees it,
  a word after it as the casing joins one (`user_id_2`, `UserId2`, `V1_2`);
  the generator names its own fields and variants through it.
- `reported` cases a text itself and takes the name as it is, or refuses
  it as a `ScopeError`, the first that holds of: `empty`, `malformed`,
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
- Types are written in the four languages of `Generator::LANGUAGES`, Rust,
  TypeScript, PHP and Python; of any other a generator writes no file and says
  `unwritten`.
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
  says, all of it is replaced, and so is each item of a tuple that holds one.
  Any other member no type names is copied as it is.
- `_hiding(name, value)` holds the value in a dict that prints as that copy
  does, by `repr`, a log, `pprint` and in whatever holds it. It is else the
  dict it is: read, compared and written as JSON as the value.
- Each dict and list read out of it hides its own, and so does what is put in
  later, a copy, a pickled one, and `|` with a plain dict on either side.
- Both hide a marked member by its name as well, wherever it turns up in the
  value: a newer service may send it in an object the schema does not name, in
  another place, or in another form.
- A dict or a list made by its own type alone, as `dataclasses.asdict` does,
  hides every member any type of the package marks, and each text in a list
  where any type marks the items of one.
- A text or a number read out of it is the value and prints, and so does what
  `dict(held)`, `{**held}` or `json.dumps` makes of it. Both functions take the
  text shown in place of a secret, `[REDACTED]` by default.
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
