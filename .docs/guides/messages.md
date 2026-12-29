---
section: contribute
---

# A crate's messages

A crate that keeps a catalog has every text it says to a person there: the
directory `messages/` beside its manifest, read by
[`lunarlight-catalog`](../../crates/lunarlight-catalog/README.md). The code
says a message by its id, so a page can say the same in another language.

## The files

- `messages/catalog.toml`: the prefix of every id, the feature a group of
  messages is behind, the code written of them, and the ids that are
  retired.
- `messages/en.toml`: each message in English, with a note for whoever
  translates it, and the kind of each argument.
- `messages/nl.toml` and the others: each message in that language, its
  state, `draft` or `reviewed`, and the English it was made from.
- `src/messages.rs`, and `src/messages.ts` in the crate's TypeScript
  package: a function for each message, written by
  `lunarlight-check messages --write` and never by hand.
- `_messages.py`, `messages.go`, `Messages.swift` and `Messages.java`, in a
  crate's Python, Go, Swift and Java packages, where one of them says a
  message without the engine. Its functions answer the English as a text, as
  none of those languages has `lunarlight-said`.

An architecture test fails where a catalog has a fault, or the code beside it
is not what its messages are written as.

## To say something

1. Write the message in `en.toml`. The note says where it is said and what
   each word that is a name is, for somebody who does not read the code.
2. Declare each argument with its kind and with `shown`. A text a stranger
   sent, a path on the machine and another service's words are `private`;
   a name of the program's own is `public`. A text says what it `holds`: a
   `name`, or the `words` of somebody else, which the message introduces by a
   colon or in quotes.
3. Give a sentence of our own as a message, of the kind `message`. As a text
   it would stay in English in every language, so an argument that says
   neither is refused. Words the application wrote itself, such as a phrase
   of its settings, are of the kind `phrase`: every language writes them as
   they are, and the sentence stays in its reader's language.
4. Where a place cuts a longer text, such as a chat's button, give the
   message `most`, its most characters, and give each of its arguments a
   `most` of its own. `lunarlight-check messages` fails where a language
   is longer, or an argument says no most.
5. Run `cargo run -p lunarlight-check -- messages --write`.
6. Give the error a method `message(&self) -> Message<'_>` that calls the
   functions, and `lunarlight_said::says!(TheError);`, which writes its
   `Display` and its `Says`.
7. Explain it with `Problem::saying`, and give the error itself to
   `detailed`.

A line of a log and a span carry what an error said beside its words: each
of `error.said().fields()` is a field, or an attribute of `lunarlight-trace`,
`message.id` and each public argument. A private one is no field.

In PHP an exception of the extension answers `said()`, the array
`Said::json()` writes: `id`, and `arguments` with each private one `null`.
It answers `null` where its component says it in words alone.

Every other carrier hands the same JSON on beside a failure's kind and
detail. The C ABI's `LunarlightFailure` ends in a `said` buffer. Go's
`*lunarlight.Error` answers `Said()`, the JVM's `LunarlightException`
`said()` and every Swift `Refusal` `said`. Python's `Failure`, its
`Failed` and every package's `Refusal` have `said`, and a module's thrown
`Error` holds it as `said`.

Each failure record of the WIT world has `said`, of the interface of that
name: every message in one list, as WIT holds no type within itself.

A problem's document writes its three texts in English for whoever called,
so their groups are listed under `sentences` in `catalog.toml`. A private
argument in one is refused, and belongs in the error the detail is made of.

Code is written for less than `MessageFormat` says: words, values, and a
choice by a number's plural or by a name. A message the code would say
otherwise than a renderer of the catalog is refused, such as one that chooses
by a text beyond ASCII, or by `-0`. A test of `lunarlight-catalog` holds the
two to the same English.

`--write` writes inside the repository alone, through no link, and over no
file that was not written from a catalog.

## To change one

- Reworded, a message keeps its id. Its translations are stale until
  somebody looks at them, which is a warning.
- One that means something else, or takes other arguments, is another
  message with an id of its own. The old id goes under `[retired]` in
  `catalog.toml`, with its successor, and stays there.
  `lunarlight-check messages --since <tag>` fails where one was forgotten.

## To say what another crate says

One English text is translated one way in every catalog, so a person reads
one sentence for it whichever crate said it. `lunarlight-check messages`
and the architecture tests fail where two catalogs translate it otherwise.

A sentence several crates say is said by `lunarlight-said`'s own catalog,
not copied into each. `lunarlight_said::joined` joins a message to its
reason or its place, such as `{$what}: {$reason}`. `lunarlight_said::refused`
holds a reader's stock refusals, such as a text longer than is read.

Where a language must say the two otherwise, the catalog keeps them apart,
and says why:

```toml
[apart."wanted.value"]
from = "messageformat.expected.value"
because = "It ends \"holds no\", after which Dutch takes no article."
```

## To write dates in a wasm module

A module carries numbers and lists in every language, and dates in those you
name: each costs 2 to 3 kB gzipped, and all of them twice the module.

1. Run `python3 .github/scripts/date_languages.py target/dates en nl >>
   .cargo/config.toml`, which makes the data and says where it is.
2. Write `lunarlight_messageformat::dates_in!("en", "nl");` in the program. It
   fails to build where a language you ask for is not carried.

## To translate

A translation's `source` is what `lunarlight-check messages` prints for the
message. What a machine wrote is a `draft`, and is `reviewed` once somebody
who reads the language has approved it.
