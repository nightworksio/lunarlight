#!/usr/bin/env python3
"""Writes special.txt beside it, and the vectors of vectors/ip/special/, from IANA's registries
of special-purpose addresses.

    python3 -I crates/lunarlight-ip/data/regenerate.py

It reads the IPv4 and the IPv6 registry as IANA publishes them, each as CSV for its blocks and as
XML for the date it was last updated. The file's first two lines name each registry, as IANA does,
and that date, which is how .github/scripts/pins.py tells that a newer registry is out. IANA
releases its registries into the public domain (CC0 1.0). README.md says what the lines hold.

The vectors hold the first and the last address of every block, each with every block that holds
it, worked out here with Python's own `ipaddress` and not from the file, so an implementation
that reads the file wrongly fails them.
"""

import csv
import io
import ipaddress
import json
import re
import sys
import urllib.request
from pathlib import Path

# The registries, IPv4's first, by their names, as IANA's address of each writes it.
REGISTRIES = ["iana-ipv4-special-registry", "iana-ipv6-special-registry"]

# The columns of a block's flags, in the order a line writes them.
FLAGS = ["Source", "Destination", "Forwardable", "Globally Reachable", "Reserved-by-Protocol"]

HERE = Path(__file__).resolve().parent
VECTORS = HERE.parent.parent.parent / "vectors" / "ip" / "special"


def fetched(url):
    with urllib.request.urlopen(url, timeout=60) as answer:
        return answer.read().decode("utf-8")


def unmarked(text):
    """`text` without the mark of a footnote at its end, such as ` [1]`, which is the registry's
    reference to its note."""
    head, bracket, mark = text.rpartition("[")
    if bracket and mark.endswith("]") and mark[:-1].isdigit():
        return head.rstrip()
    return text


def flag(cell):
    """`t` or `f`, or `-` where the registry says `N/A` or nothing, as it does for a block it
    deprecated. A footnote's mark after the word, such as `False [1]`, is the registry's reference
    to its note, and is left out."""
    word = unmarked(cell.strip())
    return {"True": "t", "False": "f", "N/A": "-", "": "-"}[word]


def blocks(text):
    """Each block of a registry's CSV as its network, its flags and its name. One row may name
    several blocks, parted by commas, as `192.0.0.170/32, 192.0.0.171/32`."""
    for row in csv.DictReader(io.StringIO(text)):
        flags = "".join(flag(row[name]) for name in FLAGS)
        name = row["Name"].strip()
        for written in row["Address Block"].split(","):
            network = unmarked(written.strip())
            yield ipaddress.ip_network(network, strict=True), flags, name


def answer(network, flags, name):
    """A block as a vector expects it."""
    said = {"t": True, "f": False, "-": None}
    return {
        "range": str(network),
        "name": name,
        "source": said[flags[0]],
        "destination": said[flags[1]],
        "forwardable": said[flags[2]],
        "globally_reachable": said[flags[3]],
        "reserved_by_protocol": said[flags[4]],
    }


def slug(address):
    return str(address).replace(".", "-").replace(":", "-")


def main():
    lines, every = [], []
    for name in REGISTRIES:
        url = f"https://www.iana.org/assignments/{name}/{name}"
        updated = re.search(r"<updated>([0-9-]+)</updated>", fetched(url + ".xml"))
        lines.append(f"{name} {updated.group(1)}\n")
        every.extend(blocks(fetched(url + "-1.csv")))
    every.sort(key=lambda block: (block[0].version, block[0].network_address, block[0].prefixlen))
    for network, flags, name in every:
        lines.append(f"{network} {flags} {name}\n")
    HERE.joinpath("special.txt").write_text("".join(lines))

    for old in [*VECTORS.glob("ipv4/*.json"), *VECTORS.glob("ipv6/*.json")]:
        old.unlink()
    for network, _, _ in every:
        family = f"ipv{network.version}"
        for end, address in (("first", network.network_address), ("last", network.broadcast_address)):
            if end == "last" and network.num_addresses == 1:
                continue
            holding = [answer(*block) for block in every if address in block[0]]
            case = f"{family}/{slug(network.network_address)}-{network.prefixlen}-{end}"
            vector = {
                "component": "ip",
                "case": f"special/{case}",
                "input": {"address": str(address)},
                "expect": {"ok": holding},
            }
            path = VECTORS / f"{case}.json"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(vector, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    sys.exit(main())
