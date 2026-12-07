# The CLDR and Unicode data

`locales.txt` is what this package uses of [CLDR](https://cldr.unicode.org/):
the plural rules of each language, which languages are written from right to
left, and how each writes a percentage. Its first line is CLDR's release. It is
the file of `crates/lunarlight-messageformat/data/`, whose README says what its
lines hold, and a test holds it to that byte for byte. Never edit it here: take
a newer release there, and copy the file.

`nfc.txt` is what the package needs of the Unicode Character Database to put a
name or a key in its one form, NFC, as the Rust engine does: the extension has
it in ICU4X, and PHP only in ext-intl, which the package does not require.
[`regenerate.php`](regenerate.php) writes it from the ICU of ext-intl:

    php data/regenerate.php > data/nfc.txt

Write it with an ICU of the Unicode version ICU4X has, which its first line
names. A line is a kind, then its fields, with a `;` before each, and a
character is its code point in hexadecimal.

| Kind | Its fields |
|------|------------|
| `unicode` | The version of Unicode. |
| `d` | A character, and the characters it decomposes to, with spaces between them. Where they are two, they compose to it. |
| `x` | The same, of a character that is excluded from composition. |
| `c` | The first and the last character of a run, and the combining class each of them has. A character on no such line has class 0. |

The Hangul syllables are put together and taken apart by arithmetic, and are on
no line. Both files are under the
[Unicode License V3](https://www.unicode.org/license.txt).
