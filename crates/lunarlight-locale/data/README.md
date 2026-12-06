# The registry and CLDR data

`canonical.txt` and `subtags.txt` hold what this crate uses of the
[IANA language subtag registry](https://www.iana.org/assignments/language-subtag-registry).
Their first line is the registry's own date. IANA releases it under CC0 1.0.

`likely.txt` and `aliases.txt` hold what it uses of
[CLDR](https://cldr.unicode.org/) 49, from the files
`cldr-core/supplemental/likelySubtags.json` (SHA-256 `95447c75a7e54f7f9900f696ca96881aa2f6fab26d3c1f897f5f3c2a21e876fb`)
and `cldr-core/supplemental/aliases.json` (SHA-256 `ee30563c98bb6217adebbdc97b0ca7a0ff834973011a6890cddfd83c6250e729`)
of [`unicode-org/cldr-json`](https://github.com/unicode-org/cldr-json) at
its tag `49.0.0`. Their first line is CLDR's version. Unicode releases CLDR
under the [Unicode License v3](https://www.unicode.org/license.txt).

Never edit them. Take a newer registry with the command at the top of
[`regenerate.py`](regenerate.py), or a newer CLDR with the one at the top of
[`regenerate-cldr.py`](regenerate-cldr.py), and run the vectors.

Every implementation reads the same four files. A line is the kind of its
words, then the words, with spaces between. The registry's files are in
lower case. CLDR's are read where they lie, and nothing in them is taken
apart before it is asked for: a word among sorted `key=value` words is
found by halving, comparing the bytes of the keys.

| Line of `canonical.txt` | What it holds |
|-------------------------|---------------|
| `grandfathered` | The whole tags that were registered before subtags were. |
| `language`, `region`, `variant` | `old=new` for a subtag with a replacement. |
| `tag` | `old=new` for a whole tag with a replacement. |
| `extlang-<language>` | The extended languages that may follow that language. |

| Line of `subtags.txt` | What it holds |
|-----------------------|---------------|
| `language` | The languages of two letters. |
| `script`, `region`, `variant` | The subtags of that kind. |
| `language-3` | The languages of three letters, as a bitmap in hexadecimal. |

The bitmap has one bit for each word of three letters, in alphabetical order,
`aaa` first. A digit holds four of them, the first in its highest bit.

| Line of `likely.txt` | What it holds |
|----------------------|---------------|
| `cldr` | CLDR's version. |
| `languages-3` | A bitmap as `language-3`'s: the languages of three letters that are likely written in a script and a region of two letters, which CLDR gives for the language alone. |
| `languages` | The script and the region of each of those, six letters each, in the order of their bits. |
| `tags` | `key=value` for every other key CLDR has, such as `und-Cyrl=ru-Cyrl-RU` and `zh-TW=zh-Hant-TW`, in the case RFC 5646 recommends. |

| Line of `aliases.txt` | What it holds |
|-----------------------|---------------|
| `cldr` | CLDR's version. |
| `legacy` | `tag=replacement` for each whole tag that is no languageId, such as `i-klingon=tlh`, the tag in lower case. |
| `rules` | `type=replacement` for each rule of the languages, scripts, regions and variants, the type a languageId in lower case such as `und-hepburn-heploc`. A region that was split, such as `und-su`, has several replacements with commas between them. No type has more than two subtags, which the generator holds. |

A rule of a script, region or variant is written as a languageId, as UTS #35
reads it: `und-bu=und-MM`. A territory alias of three letters is no
languageId, and is left out, because no tag has such a region.
