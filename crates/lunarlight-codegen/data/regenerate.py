#!/usr/bin/env python3
"""Writes marks.txt beside it: the combining marks of Unicode.

    python3 -I crates/lunarlight-codegen/data/regenerate.py <ucd>

A scope refuses a text that holds a character a name of ASCII would lose the meaning of: a letter,
a number or a combining mark beyond ASCII. Rust's standard library knows the first two of every
character and not the third, so this writes the marks: every character whose general category is
Mn, Mc or Me, as `extracted/DerivedGeneralCategory.txt` of the Unicode Character Database has
them, in the directory `<ucd>`. The file is at https://www.unicode.org/Public/17.0.0/ucd/extracted/.

This refuses a file of another version than UNICODE. For a newer Unicode, change UNICODE, run this
with that version's file, and run the vectors. README.md says what the lines hold.
"""

import re
import sys
from pathlib import Path

# The version of Unicode the marks are read at.
UNICODE = "17.0.0"
NAME = "DerivedGeneralCategory"
# A line of the file: a code point or a run of them, and their general category.
LINE = re.compile(r"([0-9A-F]+)(?:\.\.([0-9A-F]+))? *; (\w+)")
MARKS = {"Mn", "Mc", "Me"}


def runs(text):
    """Each run of marks `text` lists, by its first and last code point."""
    found = []
    for line in text.splitlines():
        match = LINE.match(line)
        if match and match.group(3) in MARKS:
            first = int(match.group(1), 16)
            found.append((first, int(match.group(2), 16) if match.group(2) else first))
    return sorted(found)


def joined(found):
    """`found`, in order, with each run that starts where the one before ends a part of it."""
    whole = []
    for first, last in found:
        if whole and first <= whole[-1][1] + 1:
            whole[-1] = (whole[-1][0], max(whole[-1][1], last))
        else:
            whole.append((first, last))
    return whole


def written(whole):
    """The file: the version it was read at, and the runs in hexadecimal."""
    words = [f"{first:x}" if first == last else f"{first:x}-{last:x}" for first, last in whole]
    return f"marks unicode {UNICODE}\nmark {' '.join(words)}\n"


def main(argv):
    if len(argv) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    text = (Path(argv[0]) / f"{NAME}.txt").read_text(encoding="utf-8")
    if not text.startswith(f"# {NAME}-{UNICODE}.txt\n"):
        print(f"{NAME}.txt is not of Unicode {UNICODE}", file=sys.stderr)
        return 2
    Path(__file__).with_name("marks.txt").write_text(written(joined(runs(text))), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
