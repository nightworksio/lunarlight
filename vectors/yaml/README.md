# The `yaml` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

`input` is `{ "text", "limits", "tags", "merge_keys", "quoting" }`.

`text` is the YAML. `limits` is `{ "bytes", "depth", "values" }` and may be left out: without it
the default limits hold, which are 1048576 bytes, 64 deep and 100000 values.
`tags` says whether a tagged scalar is read, and is `false` where it is left
out. `merge_keys` says what a plain `<<` key is: `refused`, as `merge_key`,
or `plain`, the key `<<` it is written as, with nothing merged.

It is `refused` where it is left out, and the names are the crate's
`MERGE_KEYS` in its `tables.json`. `quoting`, which an edit reads, says
which readers a text is quoted for: `core`, which it is where it is left
out, or `yaml_1_1`, the crate's `QUOTING`.

A vector's case says what is asked of the text.

| Case | What is asked | `expect` |
|------|---------------|----------|
| `read/…` | The one document of the text. | `{ "ok": <value> }`, or the kind of the error. |
| `stream/…`, `suite/…` | Every document of the text. | `{ "ok": [<value>, …] }`, or the kind of the error. |
| `where/…` | A text that is refused, and where. | `{ "ok": { "error", "at", "line" } }`: the kind, the byte from 0 and the line from 1. |
| `node/…` | Where the value at `path` is written, and how. | `{ "ok": { "at", "text_at", "style", "tag" } }`, or the kind of the error. |
| `edit/set/…` | The text with the scalar at `path` written as `value`. | `{ "ok": <text> }`, or the kind of the error. |
| `edit/put/…` | The same, with the keys on the way that a block mapping does not have added. | `{ "ok": <text> }`, or the kind of the error. |
| `edit/put_at/…` | The same, with the first key added before the member at `index` of its mapping. | `{ "ok": <text> }`, or the kind of the error. |
| `edit/push/…` | The text with `value` added after the last item of the sequence at `path`. | `{ "ok": <text> }`, or the kind of the error. |
| `edit/insert_at/…` | The text with `value` added to the sequence at `path` as its item at `index`. | `{ "ok": <text> }`, or the kind of the error. |
| `edit/remove_at/…` | The text without the item at `index` of the sequence at `path`. | `{ "ok": <text> }`, or the kind of the error. |

A `node/…` case's `input` also has `path`, as an edit's does. `at` is where
the value starts, in bytes from 0: at its anchor where it has one, at its
quote or its block mark, and for a block collection where its first item or
key is marked; a value an alias names is where its anchor is.

`text_at` is where its own text starts: past its anchor, its tag and the
white space and comments between them, and for a text written as nothing
after them, as `a: !t` is, straight after them; any value that is no text is
at `at`. `style` is how a text is written, `plain`, `single`, `double`,
`literal` or `folded`, and `null` for any other value. `tag` is the tag as
it is written, or `null`.

An edit's `input` also has `path`, a list of steps, each a key or, where the
value is a sequence, an index in decimal digits; and `value`, which is
`null`, a boolean, an integer as below, a string, a text with a tag as
below, a sequence as an array of values, or a mapping as
`{ "$mapping": [[<key>, <value>], …] }`, its members in their order.

One of a sequence's items and `put_at` have `index`, from 0, and the one that
takes an item out has no `value`.

The text an edit expects is compared byte for byte: every byte the edit does
not change is in it as it was.

A line ends at `\n`, `\r\n` or `\r`. Only what this reader refuses of YAML is
asked under `where/`. Where a text that is not YAML is refused is the answer
of the parser an implementation reads with, and no vector holds it.

## A value

A null is `null`, a boolean `true` or `false`, text a string, a sequence an
array and a mapping an object. The order of an object's members is not part
of the answer.

An integer is a number where every reader of JSON reads it exactly, from
-(2^53 - 1) to 2^53 - 1. Any other is `{ "$integer": "<decimal>" }`.

A float is always `{ "$float": "<text>" }`, so that it is never taken for an
integer: `nan`, `inf`, `-inf`, or a decimal that reads as that double. An
answer is compared as the double it is, and not as its text: `1000.0` and
`1e3` are the same answer, any two NaNs are, and `0.0` and `-0.0` are not.

A scalar read with its tag, where `tags` is `true`, is
`{ "$tagged": [<tag>, <text>] }`, the tag as it is written: a tagged scalar is
text, whatever its tag says.

No document of a vector has a key that starts with `$`, so the tagged forms
are never taken for a mapping.

## The kinds

`syntax`, `empty`, `documents`, `tag`, `merge_key`, `key`, `duplicate_key`,
`alias`, `overflow`, `too_large`, `too_many`, `too_long` and `too_deep`; and,
for an edit, `no_path`, `mismatch`, `not_scalar`, `shared`,
`flow`, `layout` and `long_key`.
`crates/lunarlight-yaml` says what each refuses, and which is named where a
text has more than one fault.

## `suite/`: the YAML test suite

Every case of the [YAML test suite](https://github.com/yaml/yaml-test-suite),
from its data release of 2022-01-17, by its identifier. `input.text` is the
case's `in.yaml`, byte for byte. The suite is under the MIT licence, whose
text is [beside the cases](suite/LICENSE.txt).

What a case expects is the suite's own answer wherever this reader has one:

- a case the suite marks as an error expects `syntax`;
- a case with an `in.json` expects the documents that file holds, with each
  number as above.

The other cases are YAML this reader refuses by its own rules, or that JSON
cannot say, and expect this reader's answer:

- a case with a tag expects `tag`, a case with a key that is a sequence, a
  mapping or an alias expects `key`, and a case with a key twice expects
  `duplicate_key`, whether the suite reads it or, further on in the text,
  marks an error;
- a case the suite gives no `in.json` for, because a key is empty, expects
  the documents with that key as the empty text.
