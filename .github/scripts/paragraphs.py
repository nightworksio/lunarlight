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
inside it. The set every tool leaves out (test_data.py) is left out but
for the Markdown of the vectors, which is prose about hostile data and not
the data. So are the to-do lists in .docs/todo, which are lists of work,
not prose, and the licence and the code of conduct, which are other
bodies' texts.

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

# The paths left out: the set every tool leaves out but the prose of the
# vectors, each component's Markdown beside its cases, the to-do lists, and
# the licence and the code of conduct, which are other bodies' texts.
LEFT_OUT = re.compile(r"^(?:vectors/[^/]+/(?!.*\.md$)|examples/ci/|\.docs/todo/|LICENSE\.md$|CODE_OF_CONDUCT\.md$|(?:.*/)?fixtures/)")

# A fence opens on three or more of one character, and a backtick fence's
# info string holds no backtick, or the line is inline code. It closes on
# the same character, at least as many of it, and nothing after them.
FENCE = re.compile(r"^\s*(`{3,}(?=[^`]*$)|~{3,})")
CLOSE = re.compile(r"^\s*(`+|~+)\s*$")
LIST = re.compile(r"^\s*([-*+]|\d+[.)])(\s|$)")
DEFINITION = re.compile(r"^\s{0,3}\[[^\]]+\]:\s")
# The marks of a quote, and of each quote nested in it.
QUOTE = re.compile(r"^(\s{0,3}>\s?)+")

# CommonMark's blocks of HTML, by how each starts and what ends it: the
# first five end on the line that holds their end, the other two on a
# blank line. A line that only starts with `<`, an autolink such as
# `<https://…>` or an inline tag such as `<kbd>` before text, opens none,
# and is prose.
BLOCKS = ("address|article|aside|base|basefont|blockquote|body|caption|center|col|colgroup|dd|details|"
          "dialog|dir|div|dl|dt|fieldset|figcaption|figure|footer|form|frame|frameset|h1|h2|h3|h4|h5|h6|"
          "head|header|hr|html|iframe|legend|li|link|main|menu|menuitem|nav|noframes|ol|optgroup|option|p|"
          "param|search|section|summary|table|tbody|td|tfoot|th|thead|title|tr|track|ul")
ATTRIBUTE = r"""\s+[A-Za-z_:][\w.:-]*(\s*=\s*([^\s"'=<>`]+|'[^']*'|"[^"]*"))?"""
HTML = [
    (re.compile(r"^\s{0,3}<(pre|script|style|textarea)(\s|>|$)", re.I),
     re.compile(r"</(pre|script|style|textarea)>", re.I)),
    (re.compile(r"^\s{0,3}<!--"), re.compile(r"-->")),
    (re.compile(r"^\s{0,3}<\?"), re.compile(r"\?>")),
    (re.compile(r"^\s{0,3}<![A-Za-z]"), re.compile(r">")),
    (re.compile(r"^\s{0,3}<!\[CDATA\["), re.compile(r"\]\]>")),
    (re.compile(rf"^\s{{0,3}}</?({BLOCKS})(\s|/?>|$)", re.I), None),
]
# The seventh: a whole tag of any other name alone on its line. It cannot
# interrupt a paragraph.
TAG = re.compile(rf"^\s{{0,3}}(<[A-Za-z][A-Za-z0-9-]*({ATTRIBUTE})*\s*/?>|</[A-Za-z][A-Za-z0-9-]*\s*>)\s*$")


def width(line: str) -> int:
    """The lines of WIDTH columns that `line` fills: one at the least."""
    return max(1, math.ceil(len(line.rstrip()) / WIDTH))


def html(line: str, first: bool) -> tuple[bool, re.Pattern | None]:
    """Whether `line` opens a block of HTML, and what ends it where a line
    of its own does rather than a blank line. Where it is not `first` in
    its block it interrupts a paragraph, which the seventh kind cannot."""
    for opens, ends in HTML:
        if opens.match(line):
            return True, ends
    return bool(first and TAG.match(line)), None


def opened_until(line: str, ends: re.Pattern | None) -> tuple[re.Pattern | None, bool]:
    """What ends the block of HTML that `line` opens, where a later line
    does, and whether the lines after it are still in it: one that ends on
    the line it opens on leaves the next to start afresh."""
    if ends is None:
        return None, True
    if ends.search(line):
        return None, False
    return ends, False


class Reader:
    """The paragraphs of a text, read a line at a time: each kind of line
    is a method of its own, and the state they share is what block the
    line before left open."""

    def __init__(self) -> None:
        self.found: list[tuple[int, int]] = []
        # The open fence's character and length, and whether a quote holds it.
        self.fence: tuple[str, int, bool] | None = None
        # What ends the open block of HTML, where a line of its own does.
        self.until: re.Pattern | None = None
        self.start, self.filled = 0, 0
        # Whether the block the current line belongs to is no prose.
        self.other = False

    def close(self) -> None:
        """Ends the paragraph being read, if one is."""
        if self.filled:
            self.found.append((self.start, self.filled))
        self.start, self.filled = 0, 0

    def fenced(self, quoted: str, inside: bool) -> bool:
        """Whether the line belongs to an open fence, which it may close."""
        if not self.fence:
            return False
        mark, length, held = self.fence
        if held and not inside:
            # The quote ends, and the fence it holds with it.
            self.fence = None
            return False
        shut = CLOSE.match(quoted)
        if shut and shut.group(1)[0] == mark and len(shut.group(1)) >= length:
            self.fence = None
        return True

    def in_html(self, quoted: str) -> bool:
        """Whether the line belongs to an open block of HTML."""
        if not self.until:
            return False
        if self.until.search(quoted):
            # The block ends on this line, and the next starts afresh.
            self.until, self.other = None, False
        return True

    def between(self, quoted: str, inside: bool) -> bool:
        """Whether the line opens a fence or is blank, either of which
        ends the paragraph before it."""
        opened = FENCE.match(quoted)
        if opened:
            self.close()
            self.fence, self.other = (opened.group(1)[0], len(opened.group(1)), inside), False
            return True
        if not quoted.strip():
            self.close()
            self.other = False
            return True
        return False

    def starts(self, quoted: str, number: int) -> bool:
        """Whether the first line of a block opens one that is no prose;
        one that is prose starts a paragraph at `number`."""
        if self.filled or self.other:
            return False
        block, ends = html(quoted, True)
        if block:
            self.until, self.other = opened_until(quoted, ends)
            return True
        self.other = bool(LIST.match(quoted) or quoted.startswith(("    ", "\t", "|", "#"))
                          or DEFINITION.match(quoted) or quoted.lstrip().startswith("|"))
        if not self.other:
            self.start = number
        return self.other

    def continues(self, quoted: str) -> None:
        """A line under a paragraph's first: more of it, or a block that
        interrupts it."""
        block, ends = html(quoted, False)
        if block:
            # A block of HTML that starts right under a paragraph ends it.
            self.close()
            self.until, self.other = opened_until(quoted, ends)
        elif LIST.match(quoted) or quoted.lstrip().startswith("|") or quoted.startswith("#"):
            # A list or a table that starts right under a paragraph ends it.
            self.close()
            self.other = True
        else:
            self.filled += width(quoted)

    def read(self, number: int, line: str) -> None:
        """Reads the line numbered `number`."""
        inside = QUOTE.match(line)
        quoted = line[inside.end():] if inside else line
        if (self.fenced(quoted, bool(inside)) or self.in_html(quoted) or self.between(quoted, bool(inside))
                or self.starts(quoted, number) or self.other):
            return
        self.continues(quoted)


def paragraphs(text: str) -> list[tuple[int, int]]:
    """Each paragraph of prose in `text`, as the number of its first line
    and the lines of WIDTH columns it fills."""
    lines = text.splitlines()
    # The front matter, between a first line of `---` and the next.
    skipped = 0
    if lines and lines[0].strip() == "---":
        ends = [at for at, line in enumerate(lines[1:], 1) if line.strip() == "---"]
        if ends:
            skipped = ends[0] + 1
    reader = Reader()
    for number, line in enumerate(lines[skipped:], skipped + 1):
        reader.read(number, line)
    reader.close()
    return reader.found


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
