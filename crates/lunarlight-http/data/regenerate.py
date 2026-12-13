#!/usr/bin/env python3
"""Writes special-use.txt beside it from IANA's registry of special-use domain names.

    python3 -I crates/lunarlight-http/data/regenerate.py

It reads the registry as IANA publishes it, as CSV for its names and as XML for the date it was
last updated. The file's first line names the registry, as IANA does, and that date, which is
how .github/scripts/pins.py tells that a newer registry is out. IANA releases its registries into
the public domain (CC0 1.0). README.md says what the lines hold.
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


def main():
    updated = re.search(r"<updated>([0-9-]+)</updated>", fetched(REGISTRY + "-names.xml"))
    registry = sorted(set(names(fetched(REGISTRY + ".csv"))))
    lines = [
        f"{NAME} {updated.group(1)}",
        f"registry {' '.join(registry)}",
        f"private {' '.join(PRIVATE)}",
        f"customary {' '.join(CUSTOMARY)}",
    ]
    Path(__file__).with_name("special-use.txt").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    sys.exit(main())
