# @nightworksio/lunarlight-redact

Removes credentials from text, from JSON and from streams: by the key they
are under, by their shape, and by their known value. It answers as the Rust
crate `lunarlight-redact` does, and the shared vectors in `vectors/redact`
hold both to that. It runs in Node, in a browser and in a Cloudflare Worker.

```ts
import { Redactor } from '@nightworksio/lunarlight-redact';

const redactor = new Redactor({ known: [{ name: 'database', value: env.DB_PASSWORD }] });
redactor.text('connecting with password=hunter2'); // 'connecting with password=[REDACTED]'

const report = new Map<string, number>();
redactor.value({ headers: { Authorization: 'Bearer abc' } }, report);

const stream = redactor.stream();
const out = [stream.push(chunk), stream.finish()];
```

Everything that ships is on unless it is replaced: the marker `[REDACTED]`,
the keys of the sets `credentials` and `private_content`, and the shapes in
`shapes`. Text is read as UTF-8, so a length or half a character means what it
means in Rust.

## Values

`value()` takes what is JSON or becomes it, and gives back a new value. What
has a `toJSON` is read as what it returns, and, as `JSON.stringify` does, it
is told the name it is under: the field's name, the item's index, or `''` at
the top. Bytes become the marker, and so does what leads back to itself or is
more than 1 000 deep. A value that `JSON.stringify` would leave out, such as
`undefined`, is left as it is.

## Patterns

A shape's pattern is read by an engine of this package's own, which reads each
byte once however the pattern is written. A pattern is refused, as a
`RuleError` of kind `pattern`, unless it keeps to what the Rust, PCRE and
JavaScript engines read alike:

- characters, which are matched as their UTF-8 bytes;
- `.` for any byte but a line break, and `^` and `$` for the start and the
  end of the text, with no count after them;
- the escapes `\d`, `\w` and `\s` in their ASCII sense, `\t`, `\n`, `\v`, `\f`,
  `\r`, `\xHH`, and a backslash before an ASCII sign to mean the sign;
- classes `[…]` and `[^…]` of ASCII characters, ranges and those escapes, with
  no `[` within and no `&&`, `--` or `~~`;
- groups `(…)` and `(?:…)`, of which the first that captures is what is
  removed, and `|` between alternatives;
- `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}`, each also with `?` after it.

Refused: flags such as `(?i)`, look-around, back-references, named groups,
`\b`, `\D`, `\W`, `\S`, `\x{…}` and other escapes, a count of a count such as
`a**`, `{,n}`, POSIX classes, characters past ASCII within a class, groups more than
100 deep, and a pattern that makes more than 1 800 steps when its counts are
written out, such as `(?:a{900}){3}`. A step is a byte or a class, an anchor, an
alternative, and what a count or a group that captures adds.

## The wasm module

The Rust crate, built as `@nightworksio/lunarlight-wasm`, is the engine
wherever it can be loaded. Hand it over once, started:

```ts
import { useWasm } from '@nightworksio/lunarlight-redact';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used
```

Every `Redactor` made after that hands its work to the module, with the same
options, answers and errors. A module that is missing, not started, built
without the redactor, or of another version than this package (as its
`versions()` says) is refused, and the package's own code answers: `whyNot()`
says which of those it was, in words for a log, so a version that slipped is
seen. The call made last decides, whichever settles first, and a redactor
keeps the engine it was made with.

What JavaScript means beyond JSON is settled here before the module is asked,
the same way the package's own code settles it: a `toJSON`, bytes, what leads
back to itself, what is more than a thousand deep, and what JSON cannot write,
such as `undefined`, `NaN` or a `bigint`, which stays what it is unless it is
under a key. Where the two differ, it is in this:

- a report's rules are in the order of their names, and not in the order they
  fired;
- an object reached twice is redacted, and counted, each time, where the
  package's own code answers the second time with what it answered the first;
- a `toJSON` under a key is still asked, and an object under a key that ends
  in `pass` or `pwd` is judged by what its `toJSON` answers;
- the module refuses known values too many or too long to be looked for at
  once, as a `RuleError` of kind `known`;
- `longestLine` is read as a whole number of bytes.
