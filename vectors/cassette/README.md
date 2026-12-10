# The `cassette` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md), and the format of
a cassette in [`schemas/cassette.schema.json`](../../schemas/cassette.schema.json).

The cassette is in the input in one of two ways:

| Key | What it holds |
|-----|---------------|
| `file` | The path of a file, from the directory of the vector. |
| `cassette` | The cassette itself. A runner writes it to text before it is read. |

Everything in them is invented. The signature in `signed-webhook` is an HMAC
with SHA-256 over `1800000000.` and the body, by the key
`an invented signing secret`, and it verifies only over the exact bytes.

## `read/`

`expect.ok` is what a reader makes of the cassette: each header as its name and
its value, and a body with its pieces joined. What is not in the file is `null`.
An implementation that writes cassettes also writes each `file` again, byte for
byte, from what it read.

The errors are `not_json`, `too_long`, `version` and `invalid`. Where a name
of the format is misspelt, a kind of failure or a reason a body is left out,
`invalid` comes with `meant`, the name it most likely meant: the nearest within
`named`'s standard budget, compared without ASCII's case.

| Key | What it holds |
|-----|---------------|
| `limits` | There where the test sets how much is read: `bytes`, the most bytes of a file. Where it is not, a reader reads within its defaults, which no vector is near. A vector that sets it is held to the cassette's schema and to writing the file again by none. |

## `replay/`

| Key | What it holds |
|-----|---------------|
| `requests` | What is asked, one after another. A header is its name and its value. |
| `repeating` | There, and `true`, where the last exchange that matches answers again. |
| `in_order` | There, and `true`, where only the next exchange answers, or with `repeating` also the one that answered last: a request out of turn is one the cassette holds no answer to. |
| `matching` | There where the test says which requests are the same: `paths` are templates, `query` the keys that are compared, `headers` the headers that are. |

`expect.ok` has the `answers`: a `status` and a `body`, which is `null` where the
cassette does not hold it, or a `failure`, or `null` where nothing matched.
`unmatched` is how many requests that were, and `unused` has the place of each
exchange that had to be asked for and was not.
