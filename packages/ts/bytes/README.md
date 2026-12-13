# @nightworksio/lunarlight-bytes

**Internal.** This package is a part of the Lunarlight packages that read
bytes, which are `@nightworksio/lunarlight-activitypub`, `-backoff`,
`-cassette`, `-cbor`, `-ci`, `-codegen`, `-config`, `-crypto`,
`-crypto-rustcrypto`, `-csv`, `-doctor`, `-forge`, `-gateway`, `-http`,
`-ical`, `-ip`, `-json`, `-locale`, `-mail`, `-messageformat`, `-named`,
`-oauth`, `-problem`, `-redact`, `-schedule`, `-secret`, `-sse`, `-statement`,
`-token`, `-units`, `-version`, `-webauthn`, `-webhook`, `-webpush` and
`-yaml`. It is published because they depend on it, and it promises nothing to
anyone else: its exports change with them, without notice.

It holds the one copy of the helpers those packages share, each answering as
the Rust crates do:

- `utf8`, `textOf` and `lossy`: a text as UTF-8, and bytes as the text they
  are, strictly or with U+FFFD for each byte that is none. A byte order mark
  is a character of the text, and is kept.
- `joined`, `same` and `bytewise`: several runs of bytes as one, whether two
  hold the same, and their order as bytes compare.
- `base64`, `fromBase64` and `fromLenientBase64`: standard Base64, written
  padded or not, read back only where it is written exactly as an encoder
  writes it, or as leniently as a secret may be hidden in it.
- `sha256` and `hex`: the SHA-256 of bytes, worked out at once where the
  platform's digest is waited for, and bytes as lower-case hexadecimal.
- `lower` and `upper`: a text in the lower or the upper case of ASCII alone,
  which is how every package folds a name: JavaScript's own case makes a
  Kelvin sign a `k`.
- `trimmed` and `trimmedEnd`: a text without the run at both ends, or at its
  end, of the characters named, each read a character at a time, where a
  pattern anchored at the end would read a long run again from each of its
  characters; `trimmedWhite`, `trimmedWhiteStart`, `trimmedWhiteEnd` and
  `trimmedAscii` take off white space as Rust's `trim` and `trim_ascii` do.
- `days` and `civil`: the days from 1 January 1970 to a date of the
  proleptic Gregorian calendar, negative before it, and the date a count of
  days is, for any year and in whole numbers. `daysIn` is the days of a
  month in a year, and 0 for a month there is not: the one leap-year rule
  every package holds a date to.
- `epochNanos`, `nanosAt`, `asSecond`, `secondIn`, `nanosPast`,
  `secondBefore` and `dateAt`: an instant to the nanosecond, as the
  nanoseconds since 1970 in a `bigint`, as `Temporal.Instant` holds it, made
  from a `Date` or a whole second and cut to its seconds or to a `Date` as
  the Rust crates' timestamps cut it; `LATEST_INSTANT` is the last one a
  timestamp holds. `secondInDate` is the second a `Date` is in, rounded
  down as `secondIn` rounds, and `NaN` for a date that holds no time.
- `ByteReader`: the bytes of a binary structure read from the front,
  big-endian, each read refused through the caller's own refusal where too
  few are left, and taking nothing then, as the Rust crate
  `lunarlight-bytes` reads one, whose vectors it answers: a number of
  bytes, a number in one, two or four bytes, a field one byte or two count
  (`countedU8`, `countedU16`), what is left, and the end.
- `Random`: a source of random bytes, which fills the bytes it is given or
  throws where it has none to give: what a package that draws bytes takes in
  place of the host's own.
- `counts`: the bounds a reader's `Limits` is given, where each is a count,
  a whole number and not negative, as Rust's `usize` is; a `RangeError`
  where one is not.
- `RefusedAt` and `RefusedOnLine`: what a reader's error extends, a
  refusal of a text at a byte of it, and at a byte and the line it is on,
  as the Rust crate `lunarlight-lines`' `Refusal` says it: its kind, the
  byte, the line, and a sentence that never quotes the text.
- `debugQuoted`: a text quoted as Rust's `{:?}` writes a string, which is how
  a message of every language quotes what it refuses, such as a name there is
  not. A value written for a log or a terminal is `shown` of
  `@nightworksio/lunarlight-shown`, Rust's `escape_default`, unquoted and by
  other rules.
