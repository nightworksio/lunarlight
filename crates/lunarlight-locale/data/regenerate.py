#!/usr/bin/env python3
"""Writes subtags.txt and canonical.txt beside it from the IANA language subtag registry.

    curl -sS https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry |
        python3 crates/lunarlight-locale/data/regenerate.py

IANA releases the registry into the public domain (CC0 1.0). The first line of each file names
the registry, as IANA does, and its date, which is how .github/scripts/pins.py tells that a newer
registry is out. README.md says what the lines hold.
"""

import string
import sys
from itertools import product
from pathlib import Path


def records(text):
    """Each record as a dictionary. A field that is written twice keeps its first value."""
    for block in text.replace("\n  ", " ").split("\n%%\n"):
        record = {}
        for line in block.strip().splitlines():
            name, _, value = line.partition(": ")
            record.setdefault(name, value)
        yield record


def words(length):
    """Every word of so many letters, in order."""
    return ("".join(letters) for letters in product(string.ascii_lowercase, repeat=length))


def spread(subtag):
    """The subtags a record is about: one, or each of a range such as `qaa..qtz`."""
    first, _, last = subtag.partition("..")
    return [word for word in words(len(first)) if first <= word <= last] if last else [first]


def bitmap(subtags):
    """One bit for every word of three letters, `aaa` first, in hexadecimal."""
    bits = "".join(str(int(word in subtags)) for word in words(3))
    return f"{int(bits, 2):0{len(bits) // 4}x}"


# The two-letter code ISO 639-1 withdrew that the registry keeps as it was, with neither a
# `Deprecated` field nor a replacement: Serbo-Croatian, whose languages each have a code of their
# own. ISO 639-1's list, which the Library of Congress publishes beside ISO 639-2's, does not hold it.
WITHDRAWN = {"sh"}


# The registry's name, as IANA's address of it writes it.
NAME = "language-subtag-registry"


def write(name, date, lines):
    text = "".join(f"{kind} {' '.join(names)}\n" for kind, names in lines.items())
    Path(__file__).with_name(name).write_text(f"{NAME} {date}\n{text}")


def main():
    header, *entries = records(sys.stdin.read())
    subtags, canonical = {}, {"grandfathered": []}
    for entry in entries:
        kind = entry["Type"]
        name = entry.get("Subtag", entry.get("Tag")).lower()
        preferred = entry.get("Preferred-Value", "").lower()
        if kind == "grandfathered":
            canonical["grandfathered"].append(name)
        if kind == "extlang":
            canonical.setdefault(f"extlang-{entry['Prefix']}", []).append(name)
        elif preferred:
            whole = kind in ("grandfathered", "redundant")
            canonical.setdefault("tag" if whole else kind, []).append(f"{name}={preferred}")
        if kind in ("language", "script", "region", "variant"):
            subtags.setdefault(kind, []).extend(spread(name))
        if kind == "language" and len(name) == 2 and "Deprecated" not in entry and name not in WITHDRAWN:
            canonical.setdefault("iso-639-1", []).append(name)
    languages = subtags["language"]
    subtags["language"] = [name for name in languages if len(name) == 2]
    subtags["language-3"] = [bitmap({name for name in languages if len(name) == 3})]
    write("subtags.txt", header["File-Date"], subtags)
    for kind in ("language", "region", "variant", "tag"):
        # By the bytes of what is replaced, which a reader halves the line by.
        canonical[kind].sort(key=lambda word: word.partition("=")[0])
    write("canonical.txt", header["File-Date"], canonical)


if __name__ == "__main__":
    main()
