# @nightworksio/lunarlight-bytes

**Internal.** This package is a part of the Lunarlight packages that read
bytes. It is published because they depend on it, and it promises nothing to
anyone else: its exports change with them, without notice.

Those packages are `@nightworksio/lunarlight-` followed by each of these:

- `activitypub`, `backoff`, `cassette`, `cbor`, `ci`, `cloudevents`, `codegen`,
  `config`, `crawl`, `crypto`, `crypto-rustcrypto`, `csv`, `doctor`, `forge`, `gateway`, `http`,
  `ical`, `ip`, `json`, `jsonld`, `locale`, `mail`, `merge`, `messageformat`, `named`,
  `oauth`, `problem`, `redact`, `said`, `schedule`, `secret`, `sse`, `statement`, `token`,
  `units`, `version`, `webauthn`, `webhook`, `webpush` and `yaml`.

It holds the one copy of the helpers those packages share, each answering as
the Rust crates do:

- `utf8`, `textOf` and `lossy`: a text as UTF-8, and bytes as the text they
  are, strictly or with U+FFFD for each byte that is none. A byte order mark
  is a character of the text, and is kept.
- `joined`, `same` and `bytewise`: several runs of bytes as one, whether two
  hold the same, and their order as bytes compare; `byBytes` orders two texts
  by their bytes of UTF-8, which is the order of their code points, without
  encoding either, and `byUnits` by their units of UTF-16, as RFC 8785 does.
- `sha256`: the SHA-256 of bytes, worked out at once where the platform's
  digest is waited for. `isLowerHex` says whether a text is hexadecimal
  digits in lower case alone, as a digest's name and a trace's ids are
  written; bytes are written in hexadecimal and in Base64, and read back,
  by `@nightworksio/lunarlight-encoding`.
  `upperHex` writes a number in hexadecimal with capitals, as wide as it is
  asked at least, as a percent-encoding, a Q-encoding and an escape write a
  byte or a character's code.
- `lower` and `upper`: a text in the lower or the upper case of ASCII alone,
  which is how every package folds a name: JavaScript's own case makes a
  Kelvin sign a `k`. `sameAscii` says whether two texts are the same in any
  case of ASCII, as a header's name, an HTML name and a calendar's name are
  compared; `isDigit` whether a byte or a code unit is an ASCII digit,
  and `isControl` whether a code point is a control character, Unicode's
  `Cc`, as Rust's `char::is_control` says; `holdsControl` whether a text
  holds one.
- `headerFault` and `receivedHeaderFault`: what of a header cannot be written as
  one, or is none at all, and the byte it is at, as `lunarlight-http`'s
  `Headers` holds one. `http` says it as its `HeaderError`, and `sse` asks it
  of the id a reconnection sends.
- `classOf`: the characters a table of Unicode's holds, a copy of a file
  of the crate `lunarlight-unicode`, as the ranges of a character class.
  A pattern made of it answers as the crate does in every runtime, where
  `\p{…}` answers by the Unicode of the engine.
- `trimmed` and `trimmedEnd`: a text without the run at both ends, or at its
  end, of the characters named, each read a character at a time, where a
  pattern anchored at the end would read a long run again from each of its
  characters; `trimmedWhite`, `trimmedWhiteStart`, `trimmedWhiteEnd` and
  `trimmedAscii` take off white space as Rust's `trim` and `trim_ascii` do.
- `epochNanos`, `nanosAt`, `asSecond`, `secondIn`, `nanosPast`,
  `secondBefore` and `dateAt`: an instant to the nanosecond, as the
  nanoseconds since 1970 in a `bigint`, as `Temporal.Instant` holds it, made
  from a `Date` or a whole second and cut to its seconds or to a `Date` as
  the Rust crates' timestamps cut it; `LATEST_INSTANT` is the last one a
  timestamp holds. `secondInDate` is the second a `Date` is in, rounded
  down as `secondIn` rounds, and `NaN` for a date that holds no time.
- `millisOf` and `millisLater`: a `Date` in milliseconds since 1970,
  refused where it holds no time, and the millisecond a wait from one ends
  at, held to the last a timestamp holds, as the Rust crate
  `lunarlight-clock`'s `later` holds a deadline.
- `ByteReader`: the bytes of a binary structure read from the front,
  big-endian, each read refused through the caller's own refusal where too
  few are left, and taking nothing then, as the Rust crate
  `lunarlight-bytes` reads one, whose vectors it answers: a number of
  bytes, a number in one, two or four bytes, a field one byte or two count
  (`countedU8`, `countedU16`), what is left, and the end.
- `punycode` and `fromPunycode`: a label's code points written in Punycode
  (RFC 3492) and read back, without `xn--`, as the Rust crate
  `lunarlight-idna` writes and reads one. Each answers `undefined` where a
  sum passes 32 bits, and the reading where the text writes no code points.
- `hostNameFault` and `isHostName`: a host's name as DNS writes it in
  ASCII, by RFC 1123's grammar and the root's dot or wildcard a caller's
  rules add, as the Rust crate `lunarlight-idna` reads one in its `host`,
  whose vectors in `vectors/idna/host/` the `idna` package answers through
  it: the first fault and the byte it is at. `isNumberLabel` is the last label a URL reads as an
  address, and `MOST_HOST_BYTES` and `MOST_HOST_LABEL_BYTES` the lengths.
- `Random`: a source of random bytes, which fills the bytes it is given or
  throws where it has none to give: what a package that draws bytes takes in
  place of the host's own.
- `draw`: two bytes of a `Random` read as a big-endian number, or nothing
  where it has none to give, as the Rust crate `lunarlight-rand` draws one:
  what a wait is spread by, so that a package that cannot draw waits all of
  it rather than stopping.
- `counts`: the bounds a reader's `Limits` is given, where each is a count,
  a whole number and not negative, as Rust's `usize` is; a `RangeError`
  where one is not; `counted` is one such count, held to a most where it
  is given one, its refusal naming it. `MOST_U64`, `LEAST_I64` and
  `MOST_I64` are the bounds of Rust's 64-bit integers, which a package
  holds a `bigint` to.
  `numbered` writes a count with the word for what it counts, `1 byte` or
  `2 bytes`, as every message that says a limit writes it.
  `wholeWithin` says whether a number is whole and within two bounds, both
  held, and `isList` whether a value is a list, which `Array.isArray` does
  not narrow a union that holds a read-only one to.
- `Numbers`: a fixed count of numbers, each 0 until it is set, read and
  written by its place, as a Rust crate holds a `vec![0.0; length]`: every
  place holds a number, so a reader is never handed nothing, and a place past
  the end is a `RangeError`.
- `turned32`, `turned64` and `halves`: a word of 32 bits, or of 64 held as
  its two halves, turned left, and a whole number as the two halves of a
  64-bit word, for the hashes and ciphers written by hand.
- `RefusedAt` and `RefusedOnLine`: what a reader's error extends, a
  refusal of a text at a byte of it, and at a byte and the line it is on,
  as the Rust crate `lunarlight-lines`' `Refusal` says it: its kind, the
  byte, the line, counted by the line ends of the reader's format, and a
  sentence that never quotes the text. `lineAt` is that count of a line
  from bytes, which `lines` answers too.
- `firstLineEnd`: the line end a text's first line ends in, which every
  editor writes the lines it adds with, as `lines` answers it too.
- `placed`, `columnOf`, `bytesBefore`, `byteRanges`, `lineEnd` and
  `indentAt`: what an editor of a file of lines asks of its text. The
  place of a byte as an editor counts it, its line and its column in
  characters from 1; the bytes before a place in a string, and the ranges
  of bytes that ranges of a string are; the line end of the first line,
  which a line added to the file takes; and the spaces and tabs a line
  starts with.
- `withSetting` writes the message of a refusal, a `Worded`, with the key
  path of the setting it is about, after its place, the path as `dotted`
  writes it. `pairs` copies the keyed
  elements a value holds, so that what a caller is handed is its own.
- `debugQuoted`: a text quoted as Rust's `{:?}` writes a string, which is how
  a message of every language quotes what it refuses, such as a name there is
  not. A value written for a log or a terminal is `shown` of
  `@nightworksio/lunarlight-shown`, Rust's `escape_default`, unquoted and by
  other rules.
- `XmlReader`: an XML document read an event at a time, as the Rust crate
  `lunarlight-xml` reads it, an element read whole with `complete` once it
  starts, and `xmlChild`, `xmlChildren`, `xmlPath` and `xmlOwnText` to
  find what is in one. An element and an attribute say where each part of
  them is written, and `xmlHolds` whether XML can hold a text. A document type is refused where it stands, and a
  reference resolves only where it is one of the five XML defines,
  `XML_ENTITIES`, or a character by its number, so nothing a document
  declares is expanded. A
  byte order mark is the caller's to take off. An `XmlRefusal` names its
  kind and where it is, and each reader words it as its own refusal.
