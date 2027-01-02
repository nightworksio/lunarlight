# The data

## The special-use names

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

## The Public Suffix List

`public-suffix-list.txt` holds the
[Public Suffix List](https://publicsuffix.org/), which Mozilla publishes
under the [MPL 2.0](https://mozilla.org/MPL/2.0/). The `psl` feature
carries it, and a cookie jar reads it to refuse a `Domain` that is a
public suffix.

Its first line names the list and the day of the list's `VERSION`, which
`.github/scripts/pins.py` holds to the day the list's repository last
changed it. Then come the lines of the list's head that are its licence's
notice and the commit it was made at, as comments. Every other line is a
rule as the list writes it: a name, a `*.` rule or a `!` exception,
Unicode and all, with the list's comments and blank lines left out.

Never edit it. Take a newer list with the same command at the top of
[`regenerate.py`](regenerate.py), which takes the list from
publicsuffix.org, and run the vectors. The script writes the TypeScript
package's copy too, `packages/ts/http/src/suffix-list.ts`, which a test holds
to this file; with `copy` it writes that alone, from the list that is here.
