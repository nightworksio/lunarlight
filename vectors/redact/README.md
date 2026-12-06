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
| `marker` | What is written in place of a credential. |
| `keys` | An object. `sets` lists sets that ship: `credentials`, `private_content`, `settings`. `named`, `holding` and `ending` list entries of its own, which match a whole key, a part of one, and its end. They are looked for in text as well as in a `value`. |
| `shapes` | A list of `name`, `pattern` and, for some, `proof`. An empty list is no shapes. |
| `known` | A list of `value` and, for some, `name`. |

Beside `rules` there is one of these, which says what is redacted:

| Key | What it holds | `expect.ok` |
|-----|---------------|-------------|
| `text` | A text. | `text`, redacted, and the `report`. |
| `value` | Any JSON value. | `value`, redacted, and the `report`. |
| `nested` | A value too deep to write out, described: see below. | `nested`, the redacted value described the same way, and the `report`. |
| `repeated` | A value too large to write out, described: see below. | `repeated`, the redacted value described the same way, and the `report`. |
| `pieces` | A text in the pieces a stream receives. `longest_line` may stand beside it, in bytes. | `text`, all that the stream answers put together, and the `report`. |
| `lines` | Ordinary lines, each a text of its own. | The lines that came out different: none. |

A `report` is an object of the rules that fired and how often. Its rules are
in the order of their names, by their bytes of UTF-8, and a vector writes them
in that order.

A `nested` is `{ "levels", "within", "value" }`, and for some `under`. It
stands for `value` with `levels` containers around it: where `within` is
`list` each is a list of one item, `[…]`, and where it is `object` each is an
object of the one field `a`, `{"a": …}`. Where `under` names a key, all of
that is the one field of an object, under that key. The answer is described
the same way: after the object of `under`, `levels` counts the containers of
that kind that hold one another, and `value` is what the innermost holds.
It is described because a JSON reader bounds how deep it reads, mostly
below the depth these vectors are about.

A value is read 256 lists and objects deep. A list or an object with 256
around it is replaced by the marker whole, without being read, and counts
as `overlong`. A text, a number, a boolean or a null is read at any depth
it can then be at. What is under a key goes by the key before its depth is
looked at. The vectors in `depth/` hold the bound and one past it.

A `repeated` is `{ "times", "value" }`. It stands for a list of `times`
items, each of them `value`. Where a language can hold one list or object in
many places, a runner makes the items one and the same `value`, which is how
a value comes to be read more often than it is held. The answer is described
the same way: `times` is how many items the list has, which are all equal,
and `value` is one of them. It is described because written out it is
megabytes of JSON.

No more than 1 000 000 values of one value are read, and one that holds more
is refused as `too_many`. A value counts each time it is read: the value
itself, every item of a list that is read and what is under every field of
an object that is read, a text, a number, a boolean and a null as much as a
list or an object. One list or object held in many places counts in each.
What a key removes is not read and does not count, and neither does what is
in a list or an object 256 deep. The vectors in `size/` hold the bound and
one past it.

The errors are the kinds a redactor is refused with, `marker` and `pattern`,
and the kind a value is refused with, `too_many`.
A `pattern` is refused unless it keeps to what the Rust, PCRE and JavaScript
engines read alike; the vectors in `pattern/` hold each implementation to the
same subset, which `Shape` documents in each language.

A marker that is not UTF-8 is refused as `marker` wherever a language can be
handed one: a PHP string may hold any bytes, and a JavaScript string half of a
pair of surrogates. No vector holds one, because a vector is JSON, which is
read as UTF-8, and the Rust marker is a `&str`, which cannot be anything else.

## What a runner checks beside the answer

For a `text`, that redacting the answer again changes nothing and reports
nothing, and that a stream gives the same answer and report wherever the text
is cut. For a `value`, a `nested` and a `repeated`, that redacting the
answer again changes nothing and reports nothing.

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
