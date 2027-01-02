#!/usr/bin/env python3
"""Writes special-use.txt beside it from IANA's registry of special-use domain names, and
public-suffix-list.txt from the Public Suffix List, and the TypeScript package's copy of that list.

    python3 -I crates/lunarlight-http/data/regenerate.py
    python3 -I crates/lunarlight-http/data/regenerate.py copy

It reads the registry as IANA publishes it, as CSV for its names and as XML for the date it was
last updated. The file's first line names the registry, as IANA does, and that date, which is
how .github/scripts/pins.py tells that a newer registry is out. IANA releases its registries into
the public domain (CC0 1.0).

It reads the Public Suffix List from publicsuffix.org, the one place the list asks to be taken
from, and keeps its notice of the MPL 2.0, the day of its `VERSION`, its `COMMIT` and every rule
as the list writes it, Unicode and all. The first line names the list and that day, which pins.py
holds to the day the list's repository last changed it. README.md says what the lines hold.

With `copy` it asks no one, and writes the TypeScript package's copy from the list that is here.
"""

import csv
import io
import re
import sys
import urllib.request
from pathlib import Path

# The registry's name, as IANA's address of it writes it.
NAME = "special-use-domain-names"
REGISTRY = f"https://www.iana.org/assignments/{NAME}/special-use-domain"

# `internal`, which ICANN's board set aside in 2024 for names a network gives itself and will
# never delegate. It is in no IANA registry, and is as sure never to be a name on the internet as
# any that is.
PRIVATE = ["internal"]

# Names a home router or an operating system answers for its own network, which no registry sets
# aside and no top-level domain has taken: `lan`, which routers hand out, and `localdomain`, which
# many systems put after a name of their own. A caller asks for them by name.
CUSTOMARY = ["lan", "localdomain"]


# The Public Suffix List, by the name its file's first line gives it, and where it is taken from.
LIST = "public-suffix-list"
SUFFIXES = "https://publicsuffix.org/list/public_suffix_list.dat"

# The lines of the list's head that say which list it is: the moment it was made, and the commit.
VERSION = re.compile(r"^// VERSION: (\d{4}-\d{2}-\d{2})_", re.M)
COMMIT = re.compile(r"^// COMMIT: [0-9a-f]+$", re.M)


# The TypeScript package's copy of the list, and how many lines of the list each of its lines holds:
# a source file has a most lines, and the list has more.
COPY = Path(__file__).parents[3] / "packages/ts/http/src/suffix-list.ts"
TOGETHER = 300


def fetched(url):
    with urllib.request.urlopen(url, timeout=60) as answer:
        return answer.read().decode("utf-8")


def names(text):
    """Each name of the registry, in lower case, without its root's dot or a mark such as
    `(DEPRECATED)` after it: a name the registry deprecated is still no name on the internet."""
    for row in csv.DictReader(io.StringIO(text)):
        name = row["Name"].strip()
        if name.endswith(")") and "(" in name:
            name = name[: name.index("(")].rstrip()
        yield name.lower().removesuffix(".")


def suffix_list(text):
    """The lines of public-suffix-list.txt, from `text`, the list as publicsuffix.org serves it:
    the list's name and the day of its `VERSION`, the notice of its licence it opens with, its
    `COMMIT`, then each rule, which is a line read up to its first white space; comments and
    blank lines are left out. Unicode is kept as the list writes it: every reader takes a rule to
    ASCII as it reads it."""
    version = VERSION.search(text)
    commit = COMMIT.search(text)
    if not version or not commit:
        raise ValueError("the Public Suffix List names no VERSION or no COMMIT in its head")
    lines = text.splitlines()
    notice = []
    for line in lines:
        if not line.startswith("//"):
            break
        notice.append(line)
    rules = [line.split()[0] for line in lines if line.split() and not line.startswith("//")]
    return [f"{LIST} {version.group(1)}", *notice, commit.group(0), *rules]


def copied(text):
    """The module that holds `text`, the list as its file here holds it. A rule is a name, a `*.` rule
    or a `!` exception, and a comment of the list's head has no quote, so each is written between
    quotes as it is."""
    lines = text.splitlines()
    if any("'" in line or "\\" in line for line in lines):
        raise ValueError("a line of the list cannot be written between quotes as it is")
    parts = ("".join(f"{line}\\n" for line in lines[at : at + TOGETHER]) for at in range(0, len(lines), TOGETHER))
    return (
        "// The Public Suffix List, which Mozilla publishes under the MPL 2.0, a copy of\n"
        "// `crates/lunarlight-http/data/public-suffix-list.txt`, whose README says what its lines hold. The\n"
        "// `regenerate.py` beside that file writes both, and a test holds the copy to it.\n"
        "\n"
        "/**\n"
        " * The file the list is carried in: its first line names the list and the day of its `VERSION`,\n"
        " * and every other line is the list's own, a rule or a comment.\n"
        " */\n"
        "export const PUBLIC_SUFFIX_LIST: string =\n" + " +\n".join(f"    '{part}'" for part in parts) + ";\n"
    )


def copy():
    """Writes the TypeScript package's copy of the list that is here."""
    COPY.write_text(copied(Path(__file__).with_name(f"{LIST}.txt").read_text("utf-8")), encoding="utf-8")


def main():
    if sys.argv[1:] == ["copy"]:
        return copy()
    updated = re.search(r"<updated>([0-9-]+)</updated>", fetched(REGISTRY + "-names.xml"))
    registry = sorted(set(names(fetched(REGISTRY + ".csv"))))
    lines = [
        f"{NAME} {updated.group(1)}",
        f"registry {' '.join(registry)}",
        f"private {' '.join(PRIVATE)}",
        f"customary {' '.join(CUSTOMARY)}",
    ]
    Path(__file__).with_name("special-use.txt").write_text("\n".join(lines) + "\n")
    suffixes = suffix_list(fetched(SUFFIXES))
    Path(__file__).with_name(f"{LIST}.txt").write_text("\n".join(suffixes) + "\n", encoding="utf-8")
    return copy()


if __name__ == "__main__":
    sys.exit(main())
