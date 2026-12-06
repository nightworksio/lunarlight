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
| `pieces` | A text in the pieces a stream receives. `longest_line` may stand beside it, in bytes. | `text`, all that the stream answers put together, and the `report`. |
| `lines` | Ordinary lines, each a text of its own. | The lines that came out different: none. |

A `report` is an object of the rules that fired and how often. Its rules are
in the order of their names, by their bytes of UTF-8, and a vector writes them
in that order.

The errors are the kinds a redactor is refused with: `marker` and `pattern`.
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
is cut. For a `value`, that redacting the answer again changes nothing and
reports nothing.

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
