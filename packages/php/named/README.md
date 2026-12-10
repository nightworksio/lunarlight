# nightworksio/lunarlight-named

The known name a misspelt one most likely meant, within a budget of
edits. It answers as the Rust crate `lunarlight-named` does, and the
shared vectors in `vectors/named` hold both to that. PHP 8.4, and no
other package.

```php
use Lunarlight\Named\Budget;
use Lunarlight\Named\Nearest;

$known = ['newCode', 'trees', 'uncovered'];
Nearest::to('newcode', $known);                    // 'newCode'
Nearest::to('tress', $known);                      // 'trees'
Nearest::to('workers', $known);                    // null
Nearest::to('abc', ['xyz'], Budget::of(3, 0));     // 'xyz'
Nearest::edits('kitten', 'sitting');               // 3
```

A tool that refuses a name it does not know helps most by saying which
known name was meant. A name far from every known one has no
suggestion, since a far guess misleads more than none.

- `Nearest::to` answers the known name fewest edits from the one asked,
  as the list writes it, or `null`. Every count is of characters,
  Unicode scalar values, never of bytes, so a name of accented letters
  drifts no further than one of ASCII. Only ASCII's letters are compared
  without their case: Unicode's full folding differs with the version
  of Unicode each language has. Of names equally near, one the misspelt
  name is the start of wins, `KiB` over `kB` for `Ki`, and then the
  first listed, so the order of the list says which to rather suggest.
- `Budget::standard()` allows one edit, or one for every three
  characters of a longer name; `Budget::of($fewest, $lettersPerEdit)`
  any other, and `allows` says how many edits it allows a name.
- `Nearest::edits` is the Levenshtein distance of two texts, in
  characters, case counting.

A text that is not UTF-8 is read with each piece that is none as
U+FFFD, as the Rust crate holds every text. A name whose length alone is
too far from a known one is passed over uncounted, so a long name costs
no more than the known names it is near.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
