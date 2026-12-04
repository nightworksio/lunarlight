# The registry data

`canonical.txt` and `subtags.txt` hold what this crate uses of the
[IANA language subtag registry](https://www.iana.org/assignments/language-subtag-registry).
Their first line is the registry's own date. IANA releases it under CC0 1.0.

Never edit them. Take a newer registry with the command at the top of
[`regenerate.py`](regenerate.py), and run the vectors.

Every implementation reads the same two files. They are in lower case, and a
line is the kind of its words, then the words, with spaces between.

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
