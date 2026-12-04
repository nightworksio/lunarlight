# The locale data

`locales.txt` holds what this crate uses of the Unicode
[CLDR](https://cldr.unicode.org), whose release is on its first line. It is
under the [Unicode License V3](LICENSE.txt).

Never edit it. Take a newer release with the commands at the top of
[`regenerate.py`](regenerate.py), which writes the plural vectors too, and run
them.

Every implementation reads the same file. A line is a kind, then its fields,
with a `;` before each. Tags are in lower case, with spaces between them.

| Kind | Its fields |
|------|------------|
| `cardinal`, `ordinal` | The tags that have these plural rules, then the categories. Each is its name, the first number it is for, and its rule, which `other` does not have. |
| `rtl-script` | The scripts that are written from right to left. |
| `rtl` | The tags that are, when they name no script: a language, or a language in a region. |
| `ltr` | The regions in which such a language is not. |
| `percent` | The tags that write a percentage like this, with a 0 for the number. The others write `0%`. |

A language that is on no line has `other` alone. A rule is written as in
[CLDR](https://www.unicode.org/reports/tr35/tr35-numbers.html#Language_Plural_Rules),
with `&` for `and`, `|` for `or`, and no spaces.
