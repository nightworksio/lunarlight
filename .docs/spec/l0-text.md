# Lunarlight — specification, L0 text

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are what a text is read
and written by: its lines, a domain name in any script, bytes written in
text, and the tables of Unicode. The rest of the layer is in
[L0 base](l0.md).

## L0 `lunarlight-lines` (Rust + TS)

- Where a byte offset is in a text: `Lines` indexes the text once and turns
  an offset into a line and a column, a line and a column back into the
  offset, and a line's number into its bytes with and without its line end.
  `split` and `line_of` answer without an index, for a text asked about once.
- Lines and columns count from 1. A column counts bytes, characters or
  UTF-16 code units, as the caller asks: the Language Server Protocol and
  JavaScript count the last.
- `\n` and `\r\n` end a line, and `\r\n` is one line end. A lone `\r` ends
  one too, as editors, the Language Server Protocol and CommonMark count, or
  is part of its line, as compilers, tree-sitter and git count: the caller
  says which. No other character ends a line.
- `first_end` is the `LineEnd` a text is written with: that of its first
  line, `\n`, `\r\n` or, where a lone `\r` ends a line, `\r`, and none for
  a text of one line. Every editor that adds a line to a text asks it, so a
  file whose lines end in more than one way is added to alike by `json`,
  `yaml`, `toml` and `config`.
- `without` is a text with ranges of its bytes taken out, as an editor
  takes lines out of a file. Where what is taken reaches the end of a text
  whose last line has no line end, the line end before it goes too, so no
  empty line is left at the end; a text that ends in a line end keeps it.
  Ranges that overlap are taken out as the one they make. A range that
  ends before it starts or starts before the one before it is refused as
  `out_of_order`, one past the end as `past_end`, and one that cuts a
  character as `inside_character`, and nothing is taken out.
- An offset past the end, an offset inside a character for a column in
  characters or UTF-16, and a line or a column the text does not have are
  each an error, never a panic. The line of an offset past the end is the
  last line.
- `Place`, the byte and the line a reader's error names, written `line 3`;
  `Refusal<K>`, that error, a kind of the reader's own `Reason` at a
  place, which a reader names its `Error`; and `Limits<BYTES, DEPTH>`, the
  bytes and the depth a reader takes on, with the reader's own defaults as
  its type's arguments. `json`, `xml`, `yaml`, `feed`, `hls` and
  `markdown` say where a text is wrong with them, and `json`, `yaml`,
  `feed` and `markdown` how much they read.
  Wherever a caller sets a reader's limits, they are a `Limits`; a limit
  that is fixed is a constant named `MOST_<WHAT>`.
- `ByteRefusal<K>`, the error of a reader of bytes that are no text, a
  kind of the reader's own `ByteReason` at a count it says (the byte it
  stood at, or the header it read), with no line, and whether the kind
  is a limit passed, which `problem` explains every such error by once.
  `gzip` and `tar` name it their `Error`. It is Rust's alone, as those
  readers are.
- Text from bytes: `Decoding` reads bytes as UTF-8, its byte order mark
  left out; as UTF-16 in the byte order its mark says, or without a mark
  where the format names the ASCII character it starts with; and, where
  the reader asks, bytes that are not UTF-8 as Windows-1252, as WHATWG's
  encoding standard reads it, its five undefined bytes the control
  characters of their number. A bound counts the bytes before they are
  decoded. Nothing is replaced: a byte that is not UTF-8, a lone surrogate
  and half a code unit are each a `DecodeError` with the byte and the
  line. `Decoded` says the bytes each part of the text was read from,
  which a reader holds a line's bound to. `xml` and `statement` read their
  bytes through it.
- `Measure` says how long a whole text is, as a limit counts it: in bytes,
  UTF-16 code units, code points or graphemes, Unicode's extended grapheme
  clusters, and whether it fits a limit without counting past it. A
  store's field, JavaScript, a database and a reader each count one of
  them, so a text is held to a limit in the unit the limit is set in.
  `Measure::shortened` holds a text to a limit, cut between graphemes
  with the caller's ellipsis after it, or answers nothing where not one
  grapheme fits beside the ellipsis. `graphemes_within` is that cut by a
  count of the caller's own, such as the bytes a piece takes escaped into
  JSON. `markdown`'s chat profiles, `chat`'s
  titles and `pace`'s allowances count by it.
- Where a grapheme ends is `unicode`'s, a rank below it, by the Unicode
  its tables are of, so a text `lines` measures is cut where `shown`
  cuts it. Its `Debug` never shows the text. Its vectors hold the answers another
  implementation would give.
- A TypeScript twin, which answers every vector of `vectors/lines/`. It
  re-exports `Limits` and `Refusal` from the bytes package rather than
  holding its own, and reads UTF-8 through it. A column in UTF-16 is
  JavaScript's own index into a string. `measured` and `fits` count
  graphemes with `Intl.Segmenter`, and a half of a character, which a
  JavaScript string may hold and UTF-8 cannot, as the U+FFFD UTF-8 holds
  in its place. Its errors are `LinesError` and `DecodeError`, each with
  the crate's kind.

## L0 `lunarlight-idna`

- A domain name in any script, as IDNA reads it, for every component
  that reads one: `schema` a host name held to IDNA2008, `url` a URL's
  host read as a browser reads it. IDNA2008 (RFC 5890 to 5893) says
  what a registered name holds: `u_label` is a label in any script as
  RFC 5891 takes one, `a_label` the U-label an `xn--` label writes, and
  `bidi_domain` whether a name has a label written right to left, which
  holds each label to the Bidi rule. UTS #46 says how a name a person
  typed is read: `to_ascii` and `to_unicode` map it, fold its case and
  width, normalise it to NFC and check each label by the `Options` a
  caller asks. `Options::new()` is a browser's (the Bidi rule and the
  joiners' rules checked, nontransitional, no rule of hyphens, of STD3's
  characters or of DNS's lengths) and `Options::strict()` adds the
  three; by DNS's lengths a name ending in the dot of its root is
  refused, as UTS #46 has it. `punycode::encode` and `decode` are
  RFC 3492's, which both read.
- `host` is the one check of a host's name in ASCII, RFC 1123's
  grammar, that `http`'s `HostName`, `crypto`'s `Named::dns`, `mail`'s
  `is_host_name` and `webauthn`'s relying party's id are held to:
  labels of 1 to `MOST_LABEL_BYTES` (63) letters, digits and hyphens with
  no hyphen at an edge, at most `MOST_BYTES` (253), and a last label that
  is no number a URL parser reads as an address (`is_number`: all digits,
  or `0x` and hex digits). `check(text, Rules)` names the first `Fault`
  and the byte it is at; `Rules::new()` is the grammar alone,
  `rooted()` takes one dot of the root, and `wildcard()` a first label
  `*` with another after it. `is_host_name` is `check` by `Rules::new()`.
  Its TypeScript copy is `hostNameFault` in the internal `shared` package.
- Every property is read at Unicode 17.0.0 (`UNICODE`, which is
  `unicode`'s), by `unicode`'s tables: IDNA2008's derived property, the
  joining types, the Bidi classes and the compositions of NFC, and
  UTS #46's mapping table, its statuses without STD3's.
- The TypeScript package holds the checks and the mapping: `toAscii`
  and `toUnicode` by `OPTIONS` (`Options::new()`) or `STRICT`, refusing
  a name as an `IdnaError` of the crate's kinds; `uLabel`, `aLabel`,
  `bidiDomain`; and `keptAsAscii`, whether `to_ascii` by `Options::new()`
  gives a host name of ASCII back as it is written, which is all
  `secret` asks of a host on a list. It reads `unicode`'s `idna.txt` and
  `uts46.txt` from the `unicode` package, and `schema`'s, `secret`'s
  and `url`'s packages read through it.
- A refusal is an `Error` of one kind (`disallowed`, `punycode`,
  `hyphen`, `mark`, `normalization`, `joiner`, `bidi`, `std3`,
  `length`, `too_long`) and quotes nothing of the name. A label is held
  to `MOST_LABEL_CHARACTERS` (4096) before a rule that reads the whole
  label for each of its characters reads it, so a long name costs time
  in its length. `problem` explains the error behind its `idna` feature.
- One dependency, `unicode`, a rank below it in its own layer (SPEC
  2.2). Its answers are in `vectors/idna/`, the tests Unicode publishes for
  UTS #46 and for normalization below `unicode/`, in `url`'s vectors of a
  host, `vectors/url/wpt/host/`, and in the host names of its callers'
  vectors,
  `vectors/http/host/`, `vectors/mail/host/`,
  `vectors/crypto/x509/make/` and `vectors/webauthn/configuration/`.

## L0 `lunarlight-encoding`

- Bytes written as text and read back, for every component that writes
  or reads a key, a signature, a digest, a body or a part of a URL:
  base64, hexadecimal and percent-encoding, each in one place. Each
  spelling has a function of its own name and no setting, so a caller
  cannot ask for one and be given another.
- Base64 (RFC 4648) in four spellings, each read back by its twin alone:
  `encode_base64` and `decode_base64`, the standard alphabet with its
  padding; `encode_base64_unpadded` and `decode_base64_unpadded`,
  without it; `encode_base64url` and `decode_base64url`, the URL-safe
  alphabet without padding; `encode_base64url_padded` and
  `decode_base64url_padded`, with it. A strict reader refuses another
  alphabet, a space or a line end, padding that is missing or not asked
  for, and a bit set past the last byte, so a value has one text.
- `encode_base64_bcrypt` and `decode_base64_bcrypt` write and read
  bcrypt's own base64 as strictly: `.` and `/` before the letters and
  the digits, without padding, as `crypto` writes a bcrypt hash.
- `decode_base64_into` and `decode_base64url_into` read into the
  caller's buffer and answer how many bytes, `encode_base64_onto`
  writes after a text, and `encoded_base64_length` and
  `decoded_base64_room` count the room first.
- `decode_base64_lenient` is the one reader that takes more than an
  encoder writes, for a text nobody here wrote: the standard alphabet
  with its padding whole, in part or missing, and with bits set past
  the last byte. It refuses everything else a strict reader does:
  another alphabet, a space or a line end, padding anywhere but at the
  end, and a length no bytes have.
- Hexadecimal: `encode_hex` in lower case and `encode_hex_upper` in
  upper; `decode_hex` in either case; `decode_hex_lower` and
  `decode_hex_lower_into` in lower case alone, for a value with one
  spelling. Each reads and writes a digit in the same time whatever it
  is, through `base16ct`. `hex_digit` is one digit's value, for a reader
  of escapes, and branches on it.
- `percent::encode` keeps the bytes a `Kept` set names and escapes
  every other in upper-case hex (RFC 3986, section 2.1).
  `Kept::UNRESERVED` is letters, digits and `-._~`; `Kept::FORM` is a
  form's, with `*-._`; `with` keeps more, and never a byte past ASCII.
  A set that keeps `%` keeps an escape as it is written and escapes a
  `%` that starts none. `percent::form` writes a space as `+`.
- `percent::decode` reads an escape in either case as its byte and
  anything else as itself. `write_escape` and `unescape` are the one
  escape, for `url`'s sets and `crawl`'s normal form, whose rules of
  what to escape are their own.
- `crypto` and `http` export the same functions under their own names,
  and the decoder that refuses a `%` that starts no escape,
  `decode_text`, is `http`'s.
- Dependencies: `base64` and `base16ct`. Vectors under
  `vectors/encoding/`: `base64/encode/`, `base64/decode/`,
  `base64/decode-into/`, `base64/lenient/`, `hex/encode/`,
  `hex/decode/`, `percent/encode/`, `percent/form/` and
  `percent/decode/`. The sets `KEPT_UNRESERVED` and `KEPT_FORM` are in
  its `tables.json`.
- The TypeScript package `@nightworksio/lunarlight-encoding` is its
  twin and answers every vector: `base64`, `base64Unpadded`,
  `base64url` and `base64urlPadded` with a `from…` reader for each,
  `fromBase64Into` and `fromBase64urlInto`, `fromLenientBase64`, `hex`,
  `hexUpper`, `fromHex`, `fromLowerHex`, `hexDigit`, `percentEncode`,
  `percentForm`, `percentDecode`, `percentEscape` and `unescaped`. It
  is below every layer, as `shared` is, and needs no package.
  The helpers that count or lend memory (`encode_base64_onto`,
  `encoded_base64_length`, `decoded_base64_room`,
  `decode_hex_lower_into`) are Rust's alone.
- PHP has no class of its own for it: `Crypto\Encoding` and
  `Http\Percent` hand on the spellings the extension carries, and its
  tests answer the vectors of those.

## L0 `lunarlight-unicode` (Rust + TS)

- What Unicode says of a character, from one set of tables, for every
  component that asks: `secret` the classes a word is read by, `codegen`
  whether a character is a letter, a number or a combining mark, `idna`
  what IDNA's rules read of a label's characters, `locale` what a word
  is made of and a capital's small letter, and `prose` whether a text
  holds letters or digits. Every table is at one version of Unicode,
  17.0.0 (`UNICODE`), so two components never read a character by two.
- `is_alphabetic`, `is_lowercase` and `is_white_space` are Unicode's
  Alphabetic, Lowercase and White_Space; `is_numeric` is the general
  categories Nd, Nl and No; `is_alphanumeric` is a letter or a number.
  They are what Rust's `char` answers by the Unicode of its toolchain,
  here at the one version, so a twin in another language answers alike.
- `is_mark` is whether a character's general category is Mn, Mc or Me,
  which Rust's standard library does not say.
- `is_word_character` is whether a character is of a word, where a text
  is looked through for whole words: its general category is L, M, N, Pc
  or Cf, but for the zero width space. `small_letter` is the small letter
  of a capital that has one of a single character, so `İ` has none: a
  word is found in any case by it, and nothing is folded.
- `grapheme` says where each extended grapheme cluster of a text ends,
  by UAX #29's rules GB1 to GB999 at the one version, GB9c's conjuncts
  among them: what a reader takes for one character. `ends` gives each
  end as a number of bytes of the text and `clusters` each cluster;
  `count` is how many there are, and `end_of` where the first so many
  end, `None` where the text holds fewer and 0 for none, which is where
  a text held to a limit is cut.
- A text is read once, a character at a time, with a few words of state
  whatever its length, and nothing is allocated: the character before,
  whether the regional indicators so far are an odd number, and how far
  a sequence of emoji and a conjunct have come. Every text has an
  answer.
- `columns` is how many columns of a terminal a text takes: two for a
  character whose East_Asian_Width is Wide or Fullwidth and for one drawn
  as an emoji by U+FE0F, none for a mark over another, a format character
  but the soft hyphen, which a terminal draws, and the jamo a leading one
  takes into its block, and one for any other.
  Where terminals differ, as on a family of emoji, the larger is counted.
- `idna::Tables::get()` answers what IDNA2008 reads of a character a
  label may hold, under IDNA2008 or once UTS #46 has mapped it:
  `is_pvalid` (RFC 5892's derived property), `is_mark` (a mark such a
  label may hold), `bidi` (a `Bidi`: the classes RFC 5893's rule names,
  and `Other`), `joining` (a `Joining`), `script` (`Greek`, `Hebrew`,
  `Hiragana`, `Katakana` or `Han`), `class` (the canonical combining
  class), and `composed` and `decomposed` (NFC's canonical compositions,
  both ways). Of a character no label holds it answers as of one that
  has none of them.
- `uts46::Mapping::get().status` is what UTS #46's mapping does to a
  character, a `Status`: `Valid`, `Ignored`, `Mapped` to other
  characters, `Deviation` (kept or mapped, by the processing) or
  `Disallowed`. STD3's statuses are left out: the reader of a name
  holds that rule.
- The tables are the files of `data/`: `alphabetic.txt`,
  `lowercase.txt`, `numeric.txt`, `white-space.txt`, `marks.txt`,
  `graphemes.txt`, `width.txt`, `word.txt`, `small-letters.txt`,
  `idna.txt` and `uts46.txt`, each read the
  first time it is asked for. `grapheme-break-test.txt` holds every test Unicode
  publishes of UAX #29's rules, and the crate's tests run each.
- `escaped.txt` holds the characters Rust's `{:?}` writes as their
  escape. The crate reads none of it, since the crates write `{:?}` by
  the Unicode of their toolchain: it is the table the TypeScript
  `debugQuoted` of `@nightworksio/lunarlight-shared` writes it by, whose
  copy `shared` holds itself, since it reads no other package.
- `data/regenerate.py` writes them all from files of the Unicode
  Character Database and UTS #46's mapping table, each held to its
  SHA-256 at the one version, and the copy of a file that a package in
  another language reads. `tables.json` holds `UNICODE`, and
  `.github/scripts/pins.py` holds the version each file names to the
  script's, and says when a newer Unicode is out.
- The TypeScript package `@nightworksio/lunarlight-unicode` is its twin:
  each table once, as an export of its own so a bundle carries those its
  readers ask alone, with `isAlphabetic`, `isLowercase`, `isNumeric`,
  `isAlphanumeric`, `isMark`, `isWordCharacter`, `smallLetter`, the
  clusters (`ends`, `clusters`, `count`, `endOf`, in UTF-16 code units)
  and `columns`, and the readers of a table's sets, `Runs` and `Kinds`.
  It answers `vectors/unicode/`, runs `grapheme-break-test.txt`, and
  holds each copy to its file. Every package that asks what Unicode says
  of a character asks it there, and none the engine's `\p{…}` or
  `Intl.Segmenter`.
- No dependencies. `vectors/unicode/graphemes/` holds where the
  clusters of a text end, in bytes of UTF-8, for an implementation in
  any language, and `columns/` how wide a text is; its other answers are those of the components that read
  through it, `vectors/secret/`, `vectors/codegen/scope/` and
  `vectors/url/wpt/host/` among them. The fuzz target
  `unicode_graphemes` holds the ends of any text to what they promise.

## L0 `lunarlight-textmark`

- A name put around a text so that nothing of it is seen, and the names a
  text holds read back with where each is. `mark` writes it within the
  white space the text begins and ends with, `mark_each` around each part
  of a message that says one of several texts, and `read` finds every one
  in whatever a page came to.
- A marker is U+200C and then tag characters, the invisible twins of ASCII
  from U+E0020 to U+E007E: `(`, the name, its check and `|` before a text;
  `)`, the check and `|` after it. A byte of the name that is no ASCII
  sign, or is a space or one of `()|%`, is `%` and two upper-case
  hexadecimal digits. The check is OpenPGP's CRC-24 of the name, four
  characters of base64url. The joiner keeps the tags from an emoji before
  them, which would take them for its own, and a reader does not ask for
  it.
- An end closes the start nearest before it with the same check that is
  not closed, so names nest, cross and repeat. One whose end is missing is
  a `Mark` that goes on to the text's end and says so. A marker that is
  `cut`, `changed` (its check is another name's, or the name is longer than
  `mark` takes or written otherwise than it writes it) or `unstarted` is a
  `Fault` with its place, and names nothing. The tags of a flag, which a cancel ends, are
  text.
- HTML, XML, JSON, PO and YAML escape and give back both characters. NFC
  and NFKC, a change of case, a trim and the folding of white space leave
  them. A name of `n` ASCII signs adds `2n + 26` units of UTF-16 and one
  grapheme, at the start of a text or a line. A line breaks where it did.
  Both characters are boundary neutrals (`BN`) to the bidirectional
  algorithm, so a text from the right, one with a name from the left in it,
  and `dir="auto"` are as they were.
  `ucfirst` and `::first-letter` find the marker first and do nothing.
- A name is 1 to 4096 bytes. A text is read in one pass, whatever it
  holds.
- It names `said` alone and builds for both wasm32 targets. The TypeScript
  package answers the same vectors with its own code.
- What each refusal says is a message of the crate's catalog, and `said()`
  its id with its arguments.
