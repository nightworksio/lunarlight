# @nightworksio/lunarlight-named

The known name a misspelt one most likely meant, within a budget of
edits, and a name split into its words and written in a case. It answers
as the Rust crate `lunarlight-named` does, and the shared vectors in
`vectors/named` hold both to that.

```ts
import { Budget, edits, nearest, within } from '@nightworksio/lunarlight-named';

const known = ['newCode', 'trees', 'uncovered'];
nearest('newcode', known); // 'newCode'
nearest('tress', known); // 'trees'
nearest('workers', known); // undefined
nearest('abc', ['xyz'], Budget.of(3, 0)); // 'xyz'
edits('kitten', 'sitting'); // 3
within([...'kitten'], [...'sitting'], 2); // undefined
```

A tool that refuses a name it does not know helps most by saying which
known name was meant. A name far from every known one has no
suggestion, since a far guess misleads more than none.

- `nearest` answers the known name fewest edits from the one asked, as
  the list writes it, or `undefined`. Every count is of characters, each
  a code point as Rust counts a `char`, never of UTF-16 units, so a name
  of astral letters drifts no further than one of ASCII. Only ASCII's
  letters are compared without their case: Unicode's full folding
  differs with the version of Unicode each runtime has. Of names equally
  near, one the misspelt name is the start of wins, `KiB` over `kB` for
  `Ki`, and then the first listed, so the order of the list says which
  to rather suggest.
- `Budget.STANDARD` allows one edit, or one for every three characters
  of a longer name; `Budget.of(fewest, lettersPerEdit)` any other;
  `Budget.adding(fewest, lettersPerEdit)` the two together, which `adds`
  tells; and `allows` says how many edits it allows a name.
- `edits` is the Levenshtein distance of two texts, in characters, case
  counting.
- `within` is that distance between two texts already split into
  characters, where it is at most a bound, or `undefined`. It counts only
  the cells of the table near its diagonal, so its work grows with the
  bound and not with the square of the length.

```ts
import { cased, words } from '@nightworksio/lunarlight-named';

words('XMLHttpRequest'); // ['XML', 'Http', 'Request']
cased('HTTPServer', 'snake'); // 'http_server'
cased('user_id', 'pascal'); // 'UserId'
```

- `words` splits a name into words: a run of ASCII letters and digits,
  split again where an upper-case letter follows a lower-case one
  (`userId`) or starts a word after an acronym (`HTTPServer`), a digit
  carrying on its word (`HTTP2`, `2fa`). Every other character parts
  words, beyond ASCII among them.
- `cased` joins them as `snake`, `screaming_snake`, `kebab`, `camel` or
  `pascal` case, the names `CASINGS` lists, with `_` between two runs of
  digits.
- `between` is what a casing puts between two words, for a caller that
  adds a word to a name that is cased.

Half a character, which no UTF-8 can hold, is read as U+FFFD, as the
Rust crate holds every text. A name whose length alone is too far from a
known one is passed over uncounted, so a long name costs no more than
the known names it is near.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
