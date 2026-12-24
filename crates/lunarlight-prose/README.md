# lunarlight-prose

Layer 2, engines: whether a text is prose or a token.

A tool that reads the texts of a program meets two sorts. Some are
written for a person: a label, a sentence, a message. The others are
written for a machine and only look like text: a URL, a path, the name
of a key, a list of class names, a date pattern.

A review of copy, a check of accessible names and a linter of log
messages each want the first sort and must pass over the second, and
each that writes the rule for itself forgets a different token. It is
written here once:

- `kind` says what one text is, as a `Kind`: `Prose`, `Url`, `Email`,
  `Path`, `Identifier` with its `Style`, `CssClasses`, `Number`,
  `Pattern` with its `PatternKind`, `Mime`, `Regex`, `Symbol`, `Blank`
  or `Other`.
- `Thresholds` says how many letters and words make prose of a text
  that is no token: two letters, one word and half the characters
  letters, unless the caller sets them.

The kinds are asked in one order and the first that fits is the answer,
so a text that fits two has one answer everywhere: `image/logo.png` is
a media type, `/usr/bin/` is a path, `btn-a` is an identifier and
`btn-a btn-b` is class names.

`Kind::Other` is the answer for a text that fits no kind and is too
short to call prose, such as `x`. The reader is not sure, and says so.

Some answers nothing but a dictionary could better. A hyphenated word
is an identifier in kebab case (`well-known`), a brand written in two
cases is one in camel or Pascal case (`JavaScript`), and a lower-case
phrase half of whose words are hyphenated is class names
(`sign-in required`).

Only the first `READ` bytes of a text are read, and each reader
passes over them a fixed number of times, so a hostile text costs no
more than its length. No regular expression engine is used.

A URL is read by `lunarlight-url`, and the words of a name are found by
`lunarlight-named`. Letters, digits and white space are Unicode's, so
a sentence in any script is prose.

The answers are in `vectors/prose/`, for every implementation that
reads them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
