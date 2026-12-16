#!/usr/bin/env python3
"""No paragraph of prose in the Markdown runs over the cap:
.github/scripts/paragraphs.py   (`just paragraphs` and the `lines` job)

A long paragraph is skimmed, and what is in its middle is missed. The cap
is six lines of 80 columns: a point and its reason fit in that, and a
paragraph that needs more holds two points, or a list or a table that is
written as prose. A line longer than 80 columns counts as the lines it
would fill, so a paragraph cannot pass by being left unwrapped.

Only prose is read. A table, a list and what is indented under it, a block
of code, a block of HTML, a heading, a link's definition and the front
matter of an agent's file are passed over; a quote is read as the prose
inside it. The set every tool leaves out (test_data.py) is left out, and so
are the to-do lists in .docs/todo, which are lists of work, not prose, and
the licence and the code of conduct, which are other bodies' texts.

It prints each paragraph over the cap as an error and exits 1, or exits 0."""
import math
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]

# The lines of 80 columns a paragraph may fill.
CAP = 6
WIDTH = 80

# The paths left out: the set every tool leaves out, the to-do lists, and
# the licence and the code of conduct, which are other bodies' texts.
LEFT_OUT = re.compile(r"^(vectors/[^/]+/|examples/ci/|\.docs/todo/|LICENSE\.md$|CODE_OF_CONDUCT\.md$)|(^|/)fixtures/")

FENCE = re.compile(r"^\s*(```|~~~)")
LIST = re.compile(r"^\s*([-*+]|\d+[.)])(\s|$)")
DEFINITION = re.compile(r"^\s{0,3}\[[^\]]+\]:\s")


def width(line: str) -> int:
    """The lines of WIDTH columns that `line` fills: one at the least."""
    return max(1, math.ceil(len(line.rstrip()) / WIDTH))


def paragraphs(text: str) -> list[tuple[int, int]]:
    """Each paragraph of prose in `text`, as the number of its first line
    and the lines of WIDTH columns it fills."""
    found: list[tuple[int, int]] = []
    lines = text.splitlines()
    fence = None
    start, filled = 0, 0
    # Whether the block the current line belongs to is no prose.
    other = False
    number = 0

    def close() -> None:
        nonlocal start, filled
        if filled:
            found.append((start, filled))
        start, filled = 0, 0

    if lines and lines[0].strip() == "---":
        ends = [at for at, line in enumerate(lines[1:], 1) if line.strip() == "---"]
        if ends:
            number = ends[0] + 1
    for number, line in enumerate(lines[number:], number + 1):
        if fence:
            if line.strip().startswith(fence):
                fence = None
            continue
        opened = FENCE.match(line)
        if opened:
            close()
            fence, other = opened.group(1), False
            continue
        quoted = re.sub(r"^\s{0,3}>\s?", "", line) if line.lstrip().startswith(">") else line
        if not quoted.strip():
            close()
            other = False
            continue
        if filled == 0 and not other:
            other = bool(LIST.match(quoted) or quoted.startswith(("    ", "\t", "|", "<", "#"))
                         or DEFINITION.match(quoted) or quoted.lstrip().startswith("|"))
            if other:
                continue
            start = number
        if other:
            continue
        if LIST.match(quoted) or quoted.lstrip().startswith("|") or quoted.startswith("#"):
            # A list or a table that starts right under a paragraph ends it.
            close()
            other = True
            continue
        filled += width(quoted)
    close()
    return found


def tracked() -> list[str]:
    """Each Markdown file git tracks that is read."""
    listed = subprocess.run(["git", "ls-files", "-z", "*.md"], cwd=ROOT, capture_output=True, check=True).stdout
    return [path for path in listed.decode().split("\0") if path and not LEFT_OUT.search(path)]


def main() -> int:
    over = 0
    for path in tracked():
        file = ROOT / path
        if not file.is_file():
            continue
        for start, filled in paragraphs(file.read_text()):
            if filled > CAP:
                print(f"::error file={path},line={start}::{path}:{start} has a paragraph of {filled} lines; "
                      f"the cap is {CAP}")
                over = 1
    return over


if __name__ == "__main__":
    sys.exit(main())
