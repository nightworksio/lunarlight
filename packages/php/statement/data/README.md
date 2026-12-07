# The Unicode data

`lower.txt` is what a character past ASCII is in small letters, as Unicode
maps it and Rust's `to_lowercase` does: the package puts the header of a CSV
in small letters to match it, as the Rust engine does, and PHP has Unicode's
case mapping only in ext-mbstring, which the package does not require.
[`regenerate.php`](regenerate.php) writes it from the mbstring of the PHP
that runs it:

    php data/regenerate.php > data/lower.txt

Write it with an mbstring of the Unicode version the Rust engine has, which
its first line names. A line is a kind, then its fields, with a `;` before
each, and a character is its code point in hexadecimal.

| Kind | Its fields |
|------|------------|
| `unicode` | The version of Unicode. |
| `r` | The first and the last character of a run, how far apart in the run each is from the next, and how far each is from its small letter, in decimal. |
| `m` | A character, and the characters its small letter is, with spaces between them. |

A capital sigma at the end of a word is `ς`, and every other `σ`, which is no
line: the code decides it by the characters around it. The file is under the
[Unicode License V3](https://www.unicode.org/license.txt).
