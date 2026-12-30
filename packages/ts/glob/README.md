# @nightworksio/lunarlight-glob

Globs over paths, `*`, `?` and `**`, matched in bounded time, what each
wildcard took of a path, and paths kept below their root. It answers
them as the Rust crate `lunarlight-glob` does, and the shared vectors in
`vectors/glob` hold both to that.

```ts
import { type Candidate, Glob, Options } from '@nightworksio/lunarlight-glob';

const rust = Glob.new('src/**/*.rs');
rust.matches('src/glob/tests.rs'); // true
rust.base(); // 'src'

const claim = Glob.with('org/*', new Options().deep(false));
claim.matches('org/repo/fork'); // false

const lang = Glob.with('lang/{locale}/*.php', new Options().slots(true));
const known = ({ text }: Candidate) => ['en', 'nl'].includes(text);
lang.capturesWith('lang/nl/auth.php', known)?.named('locale'); // 'nl'
lang.capturesWith('lang/vendor/auth.php', known); // undefined

const title = Glob.with('* to {to:word}*', new Options().slots(true).segments(false));
title.captures('bump a to 1.2 now')?.named('to'); // '1.2'
```

A configuration names files by globs, an ownership file names the paths
a team owns by them, and a check of a signed token holds a claim such as
`org/repo` to one. Each is handed globs and paths it did not write, so
the matcher answers in time it can bound: it walks a path once, never
backtracking, in time in proportion to the glob's length times the
path's.

- `Glob.new` reads a path glob, and `Glob.with` a glob as its `Options`
  say: whether `**` crosses directories, whether the glob is kept below
  its root, whether it reads classes (`[a-z]`), escapes (`\*`) and named
  slots (`{locale}`), whether `?` is a wildcard, whether a class written
  wrongly, or a slot of a form other than `word`, is refused, and
  whether it is read over a name, in which `/` is a character like any
  other. `Limits` bound how long a glob may be, how long two may be that
  are compared, and how much of a path a slot takes, each in bytes of
  UTF-8.
- `matches` says whether a whole path matches, `base` and `depth` where
  a walk that looks for its paths starts and stops, `isLiteral` and
  `literalCharacters` how narrow a glob is, and `overlaps` whether one
  path matches two globs, worked out exactly up to a bound.
- `couldMatch` says whether some path that begins as a text does could
  match, so that a walk passes over a directory that leads to none:
  `src/**/*.rs` could match past `src/glob/`, and not past `tests/`.
  The package reads no directory itself: a walker asks `couldMatch` of
  each directory before it enters it.
- `captures` says what each wildcard took of a path it matches, each
  taking as little as the rest of the glob lets it, the first first, and
  `capturesWith` holds each named slot to a predicate the caller gives,
  asked with a `Candidate`: the slot's name, the text, where it is and
  what of the path follows it. A slot keeps a place for each place it
  may have started at, so it costs as many times more as the most bytes
  it takes. A word, `{to:word}`, takes the whole run up to white space,
  a `/` over paths, or the end, is never asked, and costs what a `*`
  costs.
  A `Capture`'s `start` and `end` are in UTF-16 code units, as
  `path.slice(start, end)` reads them.
- `fill` writes a path back from what the wildcards took, each slot
  named in its values given a new one: `docs/{locale}/**` over
  `docs/en/a/b.md`, with `{ locale: 'nl' }`, writes `docs/nl/a/b.md`. It
  refuses a text a wildcard would not take, so the path written is one
  the glob matches.
- `staysBelow` says whether a path read from a directory stays in it.
- `keptBelow` answers the segments such a path keeps, its empty and `.`
  segments passed over, and holds what is kept to the same rule: `./C:x`
  is `C:x` without its `.`, a place on a drive, and is refused. What it
  answers, joined by `/`, it answers as itself.

A refusal is a `GlobError`, which says why by its `kind` and holds a
number at most, so it may be printed anywhere.
