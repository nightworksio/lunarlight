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

A `report` is an object of the rules that fired and how often.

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
