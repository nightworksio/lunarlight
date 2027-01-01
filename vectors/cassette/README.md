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
its value, and a body with its pieces joined. What is not in the file is `null`,
but for `unconnected`, why no connection was made, which is there only where the
file says it: a reader passes over a name it does not know, a value that is no
name, `other`, and the field beside any other answer.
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

`expect.ok` has the `answers`: a `status`, the `headers`, each its name and
its value as the cassette holds it, a cookie and a header no rule knows
among them, and a `body`, which is `null` where the cassette does not hold
it; or a `failure`, or `null` where nothing matched. A vector's headers are
in lower case, in the order of their names and each once, which is how a
`fetch` `Response` answers them.

`unmatched` is how many requests that were, and `unused` has the place of
each exchange that had to be asked for and was not. A path template
`lunarlight-http` does not read is refused before a request is asked, with
the error of its kind in `http`'s `template/check/`, such as `adjacent`.

## `scrub/`

What a scrub makes of the cassette before it is handed over: the redactor's
rules that ship, the headers it keeps and the longest body it keeps, and
`scrub`:

| Key | What it holds |
|-----|---------------|
| `knowing` | There where the test names secrets the scrub is told of, beside those the cassette's headers carry. |
| `shapes` | There where the test adds shapes to those the redactor ships, each as a `redact` vector writes one: `name` and `pattern`, or `name` and `after`, the prefix of a segment of a URL's path. |
| `replacing` | There where the test writes other names: pairs of what is replaced and what is written in its place. |
| `renumbering` | There where the test renumbers ids: `fewest` and `most`, the digits an id has, and `first`, the number the first becomes. |
| `keeping` | There where the test keeps response headers beside those that ship, by their names. |
| `showing` | There where the test keeps the value of a header whose name says it carries a credential, by its name. |
| `at_most` | There where the test sets the longest body kept, in bytes. |

`expect.ok` is the scrubbed cassette as `read/` writes one, or the error
`leak` where a secret is still in it. A URL is scrubbed as a header's value
is, so a secret in its path goes by the shapes that ship, by a segment a
shape of `after` names, and by a secret it knows.

What the redactor takes out of a request's URL, of 8 characters or more
(`SHORTEST_FROM_URL` in the crate's `tables.json`), is a secret the scrub
knows in every exchange of the recording. A string of a body that held a
secret is written again as JSON writes it, so a `\/` in it is a `/`.

A header carries a credential where `http` withholds its value by its name,
so `X-Csrf-Token` is withheld as `Authorization` is. A body is left out as
`secret` where it is compressed: a `Content-Encoding` says so, its
`Content-Type` is one of `COMPRESSED_TYPES`, or it is no text and opens
with one of `COMPRESSED_MAGIC`, in hexadecimal, both in the crate's
`tables.json`.
