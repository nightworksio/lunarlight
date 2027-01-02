# catalog

The messages of a crate, in a file for each language: read and checked, held
beside another version of them and beside other crates', and put into a
reader's language. What is asked of each case is its first directory.

## The shapes

- `check/…`: `input` is `{ "files" }`, each file of a catalog by its
  name, its text whole, with `limits` where it is read within others than
  the reader's own: `{ "bytes", "messages" }`, either left out. `expect` is
  `{ "ok": [{ "kind", "file", "id" }, …] }`, everything the check finds, in
  its order; or `{ "error", "file", "line", "path" }` where a file is not
  read: `line` left out where the refusal is about the whole file, and `path`
  the steps of the key it is about with a dot between them, as `a.most`, left
  out where it is about none.
- `dropped/…`: `input` is `{ "before", "now" }`, the files of two versions of
  a catalog. `expect` is as `check/…` has it, each id of the first that the
  second lists nowhere.
- `render/…`: `input` is `{ "catalogs", "said", "language" }`, the files of
  each catalog in the order they are added, with `drafts` and `shown`, each
  `false` where it is left out: whether a translation that is stale or a
  draft is shown, and whether it is for somebody who may not see what is
  private. `said` is `{ "id", "public", "private" }`, a message by its whole
  id, with its arguments by their names, each `{ "text" }`, `{ "whole" }` or
  `{ "said" }`, a message within it. `expect` is `{ "ok": { "text",
  "language" } }`, or `{ "ok": null }` where no catalog says it.
- `lasting/…`: `input` is `{ "seconds", "nanoseconds", "language" }`, a
  length of time, `nanoseconds` left out where there are none, or `{
  "bytes", "language" }`, a size. Each is the one argument of a message
  that says it alone, in English, Dutch and French. `expect` is `{ "ok":
  { "text", "language" } }`, what it is in that language and which
  language that is.
- `agreed/…`: `input` is `{ "catalogs" }`, a list of the files of each
  catalog as `check/…` has them. `expect` is `{ "ok": [{ "kind", "file",
  "id" }, …] }`, everything `agreed` finds of them together, in its order.
- `translation/…`: `input` is `{ "english", "language", "message",
  "state", "source" }`: the text of an `en.toml` of one message, and that
  message as it is put into the language; `source` is left out where it
  was made from that English. `expect` is `{ "ok": [{ "kind", "file",
  "id", "what" }, …] }`, everything the check of the one translation
  finds, in its order, each with its sentence.
- `source/…`: `input` is `{ "message" }`. `expect` is `{ "ok": <text> }`,
  what a translation of it names it by.

The code `lunarlight-catalog` writes of a catalog is no answer another
implementation gives, so a message that cannot be written as code is held by
the crate's own tests.
