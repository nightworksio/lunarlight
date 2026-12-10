# The special-use names

`special-use.txt` holds IANA's
[registry of special-use domain names](https://www.iana.org/assignments/special-use-domain-names),
which IANA releases under CC0 1.0, and two sets beside it that no IANA
registry holds. Its first line names the registry as IANA does, and its date.

Never edit it. Take a newer registry with the command at the top of
[`regenerate.py`](regenerate.py), which reads IANA's CSV and the date from
its XML, and run the vectors.

Every implementation reads the same file. A line is the name of a set, then
its names, with spaces between, each in lower case and without the dot of
the root.

| Line | What it holds |
|------|---------------|
| `special-use-domain-names` | The date IANA last updated the registry, which `.github/scripts/pins.py` compares with IANA's own. |
| `registry` | Every name of the registry, in the order of its bytes. A name it marks deprecated is kept: it is still no name on the internet. |
| `private` | `internal`, which ICANN set aside in 2024 for names a network gives itself. |
| `customary` | `lan` and `localdomain`, which home routers and operating systems answer for their own network, and which no registry sets aside. |

A name is special-use where it is, or is under, a name of `registry` or
`private`; it is customary where it is, or is under, one of `customary`.
