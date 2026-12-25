# The combining marks

`marks.txt` holds every combining mark of Unicode: each character whose
general category is `Mn`, `Mc` or `Me`. Its first line names the version of
Unicode it was read at.

A scope refuses a text that holds a letter, a number or a combining mark
beyond ASCII. Rust's standard library says the first two of a character and
not the third, so the crate reads the marks here.

Never edit it. Take a newer Unicode with the command at the top of
[`regenerate.py`](regenerate.py), which reads the Unicode Character
Database's `DerivedGeneralCategory.txt`, and run the vectors.

| Line | What it holds |
|------|---------------|
| `marks unicode` | The version of Unicode, which `.github/scripts/pins.py` holds to the `UNICODE` of `regenerate.py`. |
| `mark` | The marks, in order: each a code point in hexadecimal, or a run of them as `first-last`. |

The TypeScript package asks its engine's own tables, `\p{M}`, so the two
are of the versions of Unicode each was built with.
