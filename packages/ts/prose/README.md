# @nightworksio/lunarlight-prose

Whether a text is prose or a token. It answers as the Rust crate
`lunarlight-prose` does, and the shared vectors in `vectors/prose` hold both
to that. It runs in Node, in a browser and in a Cloudflare Worker.

```ts
import { kind } from '@nightworksio/lunarlight-prose';

kind('Save changes'); // { name: 'prose' }
kind('https://example.com/a'); // { name: 'url' }
kind('user_id'); // { name: 'identifier', style: 'snake' }
kind('yyyy-MM-dd'); // { name: 'pattern', pattern: 'date' }
kind('x'); // { name: 'other' }
kind('Save', { leastWords: 2 }); // { name: 'other' }
```

A tool that reviews what an interface says, checks labels for
accessibility or lints log messages reads every string of a program, and
most of them are not written for a person: addresses, paths, names of
code, class names, formats. `kind` tells the two apart, so the tool asks
its questions of the prose alone.

- A kind is an object with a `name`: `prose`, `url`, `email`, `path`,
  `identifier`, `css_classes`, `number`, `color`, `pattern`, `mime`,
  `regex`, `symbol`, `blank` or `other`. `KINDS` lists them.
- An identifier has a `style` too: `snake`, `screaming`, `kebab`, `camel`,
  `pascal` or `dotted`. A pattern says what it writes as `pattern`: `date`
  or `printf`.
- The first kind that fits is the answer, in the order the documentation
  of `kind` gives. A media type is asked before a path, a path before a
  regular expression, and class names before an identifier.
- A text that fits no token is `prose` where it meets the thresholds, and
  `other` where it does not: the reader is not sure of it.

`THRESHOLDS` is what a reader starts with: two letters, one word, and
half the characters letters. So `Save` is prose and `x` is not. The
second argument sets any of the three, `leastLetters`, `leastWords` and
`leastLetterShare`.

Only the first `MOST_READ` bytes of a text are read, 16 KiB, and each reader
passes over them a fixed number of times. No pattern is run over a text:
one character at a time is asked whether it is a letter.

URLs are read by `@nightworksio/lunarlight-url`, the words of an
identifier are found by `@nightworksio/lunarlight-named`, white space is
that of `@nightworksio/lunarlight-shared`, and a letter or a digit of any
script is asked of `@nightworksio/lunarlight-unicode`'s tables, at the
crate's version of Unicode, never of the runtime's `\p{Alphabetic}`.
