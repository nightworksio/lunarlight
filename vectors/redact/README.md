# The `redact` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

## Seams

These vectors need text with the shape of a credential, and a secret scanner
reads such text as a real one. So a string may have a seam in it, `<>`, where
the scanner would otherwise match. **A runner removes every `<>` from every
string of `input` and of `expect` before it uses them**, the names of fields
included.

Every credential here is invented. Put a seam in its prefix and another in its
body, and check with `gitleaks dir vectors/redact`.

## The input

`rules` is what the redactor is made of. It may be left out, and so may each of
its keys. What is left out is what the component ships.

| Key | What it holds |
|-----|---------------|
| `marker` | What is written in place of a credential. Refused as `marker` where it is not one line, is blank, is shorter than `SHORTEST_MARKER` bytes, or ends the way it or another marker that is written begins. |
| `keys` | An object. `sets` lists sets that ship: `credentials`, `private_content`, `settings`. `named`, `holding` and `ending` list entries of its own, which match a whole key, a part of one, and its end. They are looked for in text as well as in a `value`. |
| `shapes` | A list of `name`, `pattern` and, for some, `proof`, a pattern or a list of them that must all be found in what goes, and `checksum`, which is `iban` or `bsn`; or of `name` and `after`, a prefix, for the segment of a URL's path that follows it. An empty list is no shapes. |
| `known` | A list of `value` and, for some, `name` and `replacement`, the text the value is written as in place of the marker. |
| `shortest_known` | The fewest characters of a known value that is looked for. Left out, one. |
| `named_known` | `true` to write each known value whose name is shown as `[REDACTED:NAME]`, whatever the marker. |
| `marker_key` | The key markers are drawn with, a text whose UTF-8 is its bytes: see below. Left out, no marker is drawn. |
| `references` | An object of keys, as `keys` is, under which a name is left: see below. An empty object reads markers that name a secret and no key. Left out, no reference is read. |
| `handed` | A list of values handed, each left where it stands alone: see below. A runner makes the redactor of the other rules, then hands it these. |

Beside `rules` there is one of these, which says what is redacted:

| Key | What it holds | `expect.ok` |
|-----|---------------|-------------|
| `text` | A text. | `text`, redacted, and the `report`. |
| `taken` | A text. | `text`, redacted, and `taken`: the text each marker that was written stands for, in the order of the markers, as the text was given. A marker that was in the text already is none of them. |
| `scan` | A text. | A list, each secret that was found in the order they stand: `rule`, as a `report` names it, `offset`, the byte of the text's UTF-8 it starts at, and `line`, from 1. |
| `value` | Any JSON value. | `value`, redacted, and the `report`. |
| `nested` | A value too deep to write out, described: see below. | `nested`, the redacted value described the same way, and the `report`. |
| `repeated` | A value too large to write out, described: see below. | `repeated`, the redacted value described the same way, and the `report`. |
| `pieces` | A text in the pieces a stream receives. `longest_line` may stand beside it, in bytes. | `text`, all that the stream answers put together, and the `report`. |
| `lines` | Ordinary lines, each a text of its own. | The lines that came out different: none. |
| `left_out` | `true`. | The name of each known value that is shorter than `shortest_known`, `null` for one without, those with a `replacement` last. A blank value is none. |

A name is shown where it is 1 to 64 bytes of ASCII letters, digits, `-`, `.`
and `_`, which `tables.json` holds as `LONGEST_SHOWN_NAME` and
`SHOWN_NAME_SIGNS`. A known value of any other name, or of none, is written
as the marker.

A `replacement` is a marker as the marker is. Where one marker stands for several
matches, it is written where every known value among them has it, and the
marker where they have different ones, or one has none. A value that is known
with one and without one has it.

It is refused as `replacement` where it could
not be the marker, where it and another marker that is written begin or end as
the other does, or where it holds a known value, escaped or not.

A known value is found as it is written, and in each line as it reads decoded,
three times: with each `%` and two hexadecimal digits, in either case, read as
the byte they write, as a URL has it; the same with `+` as a space, as a form
has it; and with JSON's `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t` and `\u`
and four digits in either case read as what they say, a pair of `\u` for a
character past U+FFFF, as a JSON string has it.

A value found in a reading takes out the bytes it was read from. What says no
byte or no character, as a `%` without two digits after it or half a pair
alone, is read as it is.

Where matches overlap, their one marker names them only where every known value
among them has the one name that is shown; what a key or a shape takes with
them does not change that. A line left after the last reading is the marker,
and so is a line too long to be read. A named marker already in the text is a
wall, as the marker is, and where a marker of one's own shares text with one,
the two are one wall.

A known value that holds each wall it shares text with whole, and is none of
them, is removed with them, as one marker; one that holds a part of a wall is
left.

An end of a private key with no beginning above it runs back over the lines
of its body however long they are. A stream holds no more than
`MOST_HELD_BYTES` of them for an end still to come, and of a line of a body
above that, writes the marker in place of what the readings leave of its
word.

A private key that goes on past its line is named by the known values that
start on that line alone. What is in the lines after it changes nothing: a
stream has written the marker by then.

With a `marker_key`, each marker is drawn from the value it stands for:
`[REDACTED:~`, eight lower-case hexadecimal digits and `]`, whatever
`marker` is. The digits are the first four bytes of the value's HMAC-SHA256
under a key that is itself the HMAC-SHA256 of `lunarlight-redact marker`
under `marker_key`. `tables.json` holds `DRAWN` and `DRAWN_BYTES`.

The value is the longest text a rule took from where the marker starts, in
its UTF-8, without a scheme of `ONE_WORD` before it, in any case, and the
spaces and tabs after that. A marker that stands for more, where a rule took
text that overlaps, is drawn from that alone, as a stream has seen no more.

Written as `marker` all the same are a private key that goes on past its
line, a line too long to be read or left after the last reading, and in a
`value` what is under a key and is no text. A known value that is shown by
its name is written by its name.

A drawn marker already in the text is a wall, whichever key drew it, and in
a `value` a text that is one is left. Anything but those signs is none. A
`marker_key` of fewer than 32 bytes, held as `SHORTEST_MARKER_KEY`, is
refused as `marker_key`.

The lines of a `scan` end at `\n`, `\r\n` and a lone `\r`. A secret is
where one marker would be, of the rule that marker counts for, and nothing
of it is told, neither a part of it nor how long it is.

A reference is left where `references` is given. It is a name under one
of its keys, in each way a key is read in text (`secret = "NAME"`,
`secret: NAME`, `<secret>NAME</secret>`, `--secret NAME`) and in a
`value`, or a marker `[REDACTED:NAME]` with such a name.

A name is words joined by `_`, beginning with a capital, at most 64 bytes,
which `tables.json` holds as `MOST_BYTES`. Each word is capitals with
digits after them or none, or digits alone, and at most 15 bytes long,
held as `MOST_WORD_BYTES`. A `reference` vector (below) asks whether a text
is such a name.

Only what a key or a shape takes is left: a known value is removed within a
reference too. A marker is left only where it stands alone (below), and with
it a scheme of `ONE_WORD` before it, in any case, with spaces or tabs
between: what a key or a shape takes is left where it lies within those.

In a `value`, a text under a key is left whole where it is a name under one
of `references`, a value handed, or a marker that names a secret, with a
scheme before it or none.

A value handed is found as it is written, and stands alone where the byte
before it is none of the ASCII letters and digits and `GLUED`, and the one
after it none of those and `GLUED_AFTER`. Whatever a known value, a key or a
shape takes that lies within it, or within it and a scheme before it, is
left. A blank value and one that holds `\n` or `\r` is left out.

With a value handed, a stream holds back the line that has not ended, as
with keys or shapes.

What follows a quoted key, `"key":` or `'key' =>`, is read as JSON
writes it. `true`, `false` and `null` there hold no credential and are
left, which `tables.json` holds as `LITERALS`.

A number as JSON writes one, held as `NUMBER`, and a list or an object
whose bracket closes on its line go as the marker between the quote that
closes the key: `"pin":1234` is `"pin":"[REDACTED]"`. That quote is the
last one before the separator, so `{"'pin'":1}` is `{"'pin'":"[REDACTED]"}`.

The quote keeps the backslashes that escape it, 1 within one string, 3
within two, 7 within three: `{\"pin\":1}` is `{\"pin\":\"[REDACTED]\"}`.
Backslashes beyond those belong to the name, so `{"pin\\":1}` is
`{"pin\\":"[REDACTED]"}`. A list that does not close ends before the quote
that ends the string the JSON is written in, as that key quote says.

After a key that no quote closes, as `[pin] =>`, and after one that is
not quoted, as `password: 1234` in a log line, the marker is written as it
is. So is the marker of a list or an object that does not close on its
line.

The marker is quoted only where it stands for the value alone, and in
`taken` it stands for the whole value. A stream holds a line until it ends,
up to `longest_line`, so a cut within a list changes nothing; a longer line
is one marker, as any is.

After `key=` with no space, a value in a query, where a `?` or an `&` is
before the key on its line, ends at a space, `&`, `;`, a quote or an
escape (`\n`, `\"`). Elsewhere it ends at a space, `&`, an escape, or a
quote of a kind that is before the key on its line. A `;` ends it there
only before a space, the line's end or the next `name=`.

Under a key that is not a flag and is spelled as no word is (joined by `_`
or `-`, or with a capital within it, and not `…pass`), or is the `pass` of
an account, that value goes on past a space, to the line's end, `&`, that
quote or the space before the next `name=`.

A key behind an `=` written escaped, one of `ESCAPED_EQUALS` in any case,
has its value read as in a query, and `ESCAPED_AMPERSAND` ends it too.

After a flag named for a key, the next word is a value where a space or a comma
is before it, it is not one of `BETWEEN`, it starts with none of `:`, `=` and
`>`, it is no `name=` of its own, and the line has no word of `PROSE`.

Elsewhere it is one where it reads as random or another flag follows it. A long
flag of `LOGINS` takes any `name:password` where the line has a command of
`LOGIN_COMMANDS`, and one of a single letter where it has `curl`.

A value below its key, as after `token: |`, takes every line that is further
from the margin than the key, however many they are, and each goes as the
key's. A blank line within it is left, and ends nothing. The first line with
something on it that is no further from the margin than the key ends the
value, a nested key at the key's own indent among them.

What opens one is held as `BELOW`: the header of a block in YAML, `|` or `>`
with its indicators, with a tag and an anchor in either order before it or
none, and blanks and a comment after it or none.

`|x` and `|#note` are plain values, and `| note` opens none, and neither does
a header that a marker follows outside a comment, as `|[REDACTED]` stands for
a text that began with the sign. Before the key on its line stand only blanks, quotes and the `-`, `?` and `:` of a list or a
mapping.

A marker already on a line of the value is left, and ends nothing. What is
before it and after it goes, each as a marker of its own, so
`  a [REDACTED] c` is `  [REDACTED] [REDACTED] [REDACTED]`, and a line of a
marker alone stays as it is. A marker stands where it is written: as the
first thing on a line, no further from the margin than the key, it ends the
value as any text there does.

Where a known value or a private key takes the break before a line, that line
is written on the one before it, and is of the value where that one is,
wherever it began. So the same text redacted again is the same.

A tag and an anchor are skipped before any value that YAML may have written,
where a blank parts them from the key. A word of one goes too, without its
sign, where the key is sure or quoted or the word reads as random, unless it
is a tag of `KNOWN_TAG`. One with nothing after it but a comment is a value,
and so is one that ends in `,`, `;`, `)`, `]` or `}`.

Two readers of a text may not agree on it, as a shell, PHP and YAML do not. The
reading that withholds more is taken.

Four more ways of writing a value go on past its line, each line going as the
key's, and a marker ends none of them:

- a plain value, whose key is the first on its line, goes on as a block does,
  after an `=` only where nothing follows it on its line. So does one with
  nothing after its key but a comment or a tag, where the line below is no
  `ENTRY`, an entry of a mapping. There a list goes too as far from the margin
  as its key, each item but its dash;
- a here-document goes up to the line that is its word. `<<`, `<<-` or `<<~`
  begins one, then the word, in quotes, after a backslash or bare. Nothing is
  before the word on that line but what `<<-` and `<<~` allow: blanks, and
  after a flag, a name with no blank or `$(cat` only tabs for `<<-`. PHP's
  `<<<` begins one after a key and a blank, and where the word ends its line
  after a key alone; on the line that ends it, blanks may be before the word
  and anything that is no letter, digit or `_` after it;
- the word of a here-document is left where it is one of `DELIMITERS`, or
  several joined by `_`. Any other goes, and so does everything after it.
  Elsewhere `<<<` is a here-string: its word goes, and no line after it;
- `$(cat <<EOT` is given a here-document too. What is between `$(` and `<<`
  goes where it is more than a name. So is a flag that ends in `-stdin`, by
  the name before that;
- a string that its line does not close goes up to the quote that does: `"`,
  `'`, three of either, or a backtick. An escaped quote is none, and neither
  are two `'` in a row where no apostrophe before the string is open. One that
  is closed, and holds a marker, goes whole as well;
- a value with no blank in it whose line ends in an odd number of backslashes
  goes on to the first line that does not. Those backslashes are left.

Languages do not agree on four of these: a backslash before a `'` escapes it or
not, `<<<` begins lines or is given a word, a line that ends in a backslash goes
on or is a path, and plain text or an item of a list goes on over an `ENTRY` or
ends before it. Each line is read both ways, each way with what it leaves to the
next, and what either withholds goes. Where a value between single quotes holds
a `'` with a backslash before it, keys are looked for after that as well.

What is glued to a value goes with it, where the value or a part of it went: to a
blank, `,`, `;`, `)`, `]`, `}`, `&`, `|`, `<`, `>`, or a backslash before a
quote, `n`, `r`, `t` or a backslash. A quote in it that none of these follows
begins a string, which goes whole where it closes on the line. What it ends with
of `"`, `'`, `` ` ``, `.`, `:`, `!`, `?`, `/` and `\` is left.

A string may have one of `PREFIXES` before its quote: as it is listed, or in
capitals or both where that is in small letters.

What never ends takes the rest of the text. A quote opens a string only where
it starts the value of a key.

A `report` is an object of the rules that fired and how often. Its rules are
in the order of their names, by their bytes of UTF-8, and a vector writes them
in that order.

A `nested` is `{ "levels", "within", "value" }`, and for some `under`. It
stands for `value` with `levels` containers around it: where `within` is
`list` each is a list of one item, `[…]`, and where it is `object` each is
an object of the one field `a`, `{"a": …}`. Where `under` names a key, all
of that is the one field of an object, under that key.

The answer is described the same way: after the object of `under`, `levels`
counts the containers of that kind that hold one another, and `value` is
what the innermost holds. It is described because a JSON reader bounds how
deep it reads, mostly below the depth these vectors are about.

A value is read 256 lists and objects deep. A list or an object with 256
around it is replaced by the marker whole, without being read, and counts
as `overlong`. A text, a number, a boolean or a null is read at any depth
it can then be at. What is under a key goes by the key before its depth is
looked at. The vectors in `depth/` hold the bound and one past it.

A `repeated` is `{ "times", "value" }`. It stands for a list of `times`
items, each of them `value`. Where a language can hold one list or object in
many places, a runner makes the items one and the same `value`, which is how
a value comes to be read more often than it is held.

The answer is described the same way: `times` is how many items the list
has, which are all equal, and `value` is one of them. It is described
because written out it is megabytes of JSON.

No more than 1 000 000 values of one value are read, and one that holds more
is refused as `too_many`. A value counts each time it is read: the value
itself, every item of a list that is read and what is under every field of
an object that is read, a text, a number, a boolean and a null as much as a
list or an object. One list or object held in many places counts in each.

What a key removes is not read and does not count, and neither does what is
in a list or an object 256 deep. The vectors in `size/` hold the bound and
one past it.

A shape with a `checksum` fires only where what its pattern finds starts
with a value that holds to it, and what is removed is that value.

`iban` is an IBAN in capitals, written electronically or in groups of four
with a space between them, as long as `ident`'s table `IBAN_LENGTHS` says
for its country, with two digits for its check digits and 1 left over modulo
97, and followed by a space or by nothing.

Check digits of `00`, `01` and `99`, which no bank gives out and `ident`
refuses, are removed where the sum holds, as `97`, `98` and `02` are. `bsn`
is nine digits, not all of them zero, that pass the 11-test.

A shape of `after` removes the segment that begins right after the prefix:
the run of ASCII letters and digits, `-`, `.`, `_`, `~`, `!`, `$`, `*`, `+`,
`=`, `:`, `@`, and `%` with two hexadecimal digits other than `%2F` and
`%2f`, that follows it. A `/` of the prefix also matches `\/`, as JSON may
write one, and `%2F` and `%2f`, as a URL in a query writes one.

The rest of the prefix matches as it is written, case and all. A prefix that
is empty, holds a space, a control or a character past ASCII, or is too long
to read as a pattern, is refused as `pattern`. The shapes that ship find the
`/` of a URL's path the same three ways.

The errors are the kinds a redactor is refused with, `marker`, `pattern`,
`replacement` and
`marker_key`, and the kind a value is refused with, `too_many`.
A `pattern` is refused unless it keeps to what the Rust, PCRE and JavaScript
engines read alike; the vectors in `pattern/` hold each implementation to the
same subset, which `Shape` documents in each language.

A marker that is not UTF-8 is refused as `marker` wherever a language can be
handed one: a PHP string may hold any bytes, and a JavaScript string half of a
pair of surrogates. No vector holds one, because a vector is JSON, which is
read as UTF-8, and the Rust marker is a `&str`, which cannot be anything else.

## Spellings, references, the gate, matching by shape and learned values

A vector may instead hold one of these, beside `rules` where it says so.

### `spell`

A value. `expect.ok` is `spellings`, the value in every spelling, and
`either_case`, each of those followed by its lower case and its upper case.
Each lists a text once, the first time it comes, in this order: as written,
`base64`, `base64_unpadded`, `base64url`, `base64url_unpadded`. A blank
value has none. What a URL, a form and a JSON string escape is no spelling:
a redactor reads it by itself (above).

- The case is changed for `A` to `Z` and `a` to `z` alone.

### `reference`

A text. `expect.ok` is `is`, whether the text is the name of a secret that
is left as a reference, as `is_reference` answers it in every language. A
text is read as its UTF-8, so a letter past ASCII is never one.

### `holds`

A name, beside `keys`, written as they are in `rules`. `expect.ok` is `is`,
whether one of the keys is that name, as a redactor of them would find it over
a value of a document. The value is not asked: `PWD` is held, though a
redactor leaves the directory that is under it.

### `gate`

A list of secrets, and one of:

| Key | What it holds | `expect` |
|-----|---------------|----------|
| `finds` | A text. | `ok`: whether the gate finds a secret in it. |
| `checked` | A text. | `ok`: `text`, the text, or the error `leak`. |
| `redacted` | A text, redacted by `rules` first. | `ok`: `text`, as redacted, or the error `leak`. |

A blank secret is left out. The gate reads the text as it is, and in each of
these readings, and each reading again, three deep. A reading that is the
text again is not read.

- JSON's escapes: `\u` and four hexadecimal digits, `\n`, `\r`, `\t`, and
  any other sign after `\` as itself.
- `%` and two digits.
- XML's `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;` and a numbered character,
  `&#` and digits or `&#x` and hexadecimal ones, a name of seven signs at most.
- `+` as a space.
- The runs of Base64 in either alphabet, line breaks left out, of at least
  the shortest secret's length, from each of their first four characters.
- The runs of hexadecimal digits of at least that length, from each of their
  first two.

A surrogate is no character, and its escape is read as written. What the
runs of Base64, or of hexadecimal digits, say is read as one text, so a
secret broken by a space or a shorter run between is found.

### `alike`

`held` and `taken`, two values, and for some `fresh`. `expect.ok` is
`difference`: null where they are alike, and otherwise the JSON Pointers of
the first difference, the first into the values and each next into the JSON
document the text at the one before holds. A key that the rules that ship
change, read as a text, is written as the marker `[REDACTED]` in them: a map
may be keyed by the very token it is about.

`fresh` says which texts are held to their shape alone: `uuids`, `moments`
(each `true` where left out) and `hex`, a list of the lengths of runs of
hexadecimal digits (`[32]` where left out). Without `fresh` all three are.

A UUID is 8, 4, 4, 4 and 12 hexadecimal digits with `-` between; a moment is
RFC 3339's `date-time`, `T` and `Z` in either case, a day in the calendar
and a second up to 60. Two texts are alike where they are equal, of one
shape, or both hold a JSON list or object, whose documents are alike.
Numbers are alike where they are the same number (`1` and `1.0`).

An object's names are compared in the order of their bytes of UTF-8, both
objects' names together, and a list's items in their order, then the first
one the shorter lacks.

### `learned`

Values learned while the process runs, for a redactor of `rules`. `learned`
holds `shortest`, the fewest characters a value is removed at, and for some
`timed`, the time a clock starts at, `margin` and `retained` in seconds,
`many`, and `spelled`. A `timed` of `system` leaves the values the clock they
are made with, the system's, which every language gives them unless a caller
turns it off; `at` is not used with it.

`steps` is a list, each an object of one key:

| Step | What it does | Its answer |
|------|--------------|------------|
| `keep` | Holds a `value` (and `name`) for good, and each of its lines; where it carries `expires`, as `keep_until` holds it. | null |
| `keep_until` | Holds it, and each of its lines, until `margin` past `expires`. | null |
| `sent` | Holds each `secret` of a list of `plain` and `secret` pieces until `retained` after now; one whose expiry is known, and each of its lines, as `keep_until` holds it. | null |
| `at` | Sets the clock, and where it is null sets it past the last instant a timestamp holds, and has the values read it once. | null |
| `crowded` | How many are held where more than `many` are, said once each time it becomes so. | a number or null |
| `many` | How many values are many: `many`, or 4096 where `learned` leaves it out, which `tables.json` holds as `MANY_VALUES`. | a number |
| `text` | Redacts a text. | `text` and `report` |

A clock past the last instant there is lets no value go. An engine that reads
the host's clock itself takes such a time for none, and one that is told the
time refuses it, which a runner checks at an `at` of null.

A `margin` or a `retained` below 0 is no length of time, and is refused with
`request`, before any step.

What `learned` holds is how the values are held, and is said before the first
step: no step changes it. A surface that sets it on the values themselves
refuses it once a step is taken, which its own tests hold.

A secret's `expires` is when it stops being good, as the secret itself carries
it, which is no secret. `margin` past it is the same `margin` as `keep_until`'s:
ten minutes unless `learned` says otherwise, which `tables.json` holds as
`MARGIN_SECONDS`.

A secret's expiry is known where it carries `expires`, or where its value
was held with one before, by `keep`, `keep_until` or `sent`, and is then the
latest it was held with. A sending does not make a value valid for longer:
one whose expiry is known is held `margin` past it however often it is sent.

Where `learned` leaves `timed` out, the clock is turned off, and every value
is held for good. A value is held through its
time, and let go at each step after it. Of two holds of one value the longer
one is kept, with its name. `expect.ok` is the list of answers, one for
each step, or the error the rules are refused with.

## What a runner checks beside the answer

For a `text`, that redacting the answer again changes nothing and reports
nothing, and that a stream gives the same answer and report wherever the text
is cut, but for the one answer below. For a `value`, a `nested` and a `repeated`, that redacting the
answer again changes nothing and reports nothing.

What still has something in it after eight readings goes with the whole of
its line, and the marker of a known value that spans lines makes one line of
two. A stream may have let go of what is before that marker, so it takes out
the side of it that still has something in it, and no more: a stream's case
of that kind gives the pieces that say which.

Where a language can tell, a runner also checks what JSON has no way to say:

- that a report lists its rules in the order of their names by their bytes,
  whichever fired first (`report/` holds cases whose rules fire in another
  order, and names past ASCII);
- for a `value`, that it is answered the same where its equal lists and
  objects are one object reached more than once, each of them redacted and
  counted each time, and where each part of it is what a `toJSON` answers,
  under a key as anywhere (`value/`);
- for `pieces` with a `longest_line`, that half a byte more is the same
  longest line: it is a whole number of bytes.
