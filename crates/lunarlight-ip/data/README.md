# The registries of special-purpose addresses

`special.txt` holds IANA's
[IPv4](https://www.iana.org/assignments/iana-ipv4-special-registry) and
[IPv6](https://www.iana.org/assignments/iana-ipv6-special-registry)
special-purpose address registries. IANA releases them under CC0 1.0.

Never edit it. Take newer registries with the command at the top of
[`regenerate.py`](regenerate.py), which writes the file and the vectors of
`vectors/ip/special/` from IANA's own CSV and the date of each registry
from its XML, and run the vectors.

Every implementation reads the same file, a line at a time:

| Line | What it holds |
|------|---------------|
| `iana-ipv4-special-registry <date>`, `iana-ipv6-special-registry <date>` | The registry, named as IANA names it, and the date IANA last updated it, the first two lines, which `.github/scripts/pins.py` compares with IANA's own. |
| `<range> <flags> <name>` | A block, as a range is written, its five flags, and its name as IANA writes it. |

The flags are one letter each, in the registry's order: `Source`,
`Destination`, `Forwardable`, `Globally Reachable` and
`Reserved-by-Protocol`. `t` is true, `f` false, and `-` stands for `N/A` or
for nothing, which the registry says of a block it deprecated. A note the
registry adds to a flag, such as `False [1]`, is left out.

A row of several
blocks, such as `192.0.0.170/32, 192.0.0.171/32`, is a line for each. The
blocks are in the order of their family, their first address and their
prefix, so the blocks that hold an address come the widest first.
