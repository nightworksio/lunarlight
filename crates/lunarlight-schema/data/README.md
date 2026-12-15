# What IDNA2008 asks of a character

`idna.txt` holds what the `hostname`, `idn-hostname` and `idn-email`
formats ask of each character a U-label may hold: whether RFC 5892 derives
it as PVALID, and the properties of Unicode's that the rules of RFC 5891,
5892 and 5893 read, every one of them at Unicode 16.0.0, which its first
line names.

Never edit it. [`regenerate.py`](regenerate.py) writes it from the tables
of Python's `unicodedata` (Python 3.14 holds Unicode 16.0.0) and two files
of the Unicode Character Database 16.0.0,
<https://www.unicode.org/Public/16.0.0/ucd/>: `ArabicShaping.txt` for the
joining types and `Scripts.txt` for the scripts. Download the two into a
directory and name it: `python3 -I regenerate.py <directory>`. It refuses a
Python or a file of another version. A newer Unicode is a newer table: set
its `VERSION`, run it with that version's Python and files, and run the
vectors.

Every implementation reads the same file. A line is a name, then runs of
code points in hexadecimal, `first-last` or one alone, each holding only
characters a U-label may hold.

| Line | What it holds |
|------|---------------|
| `idna` | The version of Unicode the tables were read at. |
| `pvalid` | The characters RFC 5892 (section 3) derives as PVALID. The CONTEXTJ and CONTEXTO ones are each taken by its rule, which the code holds. |
| `mark` | The combining marks (general category `M`), which no label begins with. |
| `bidi` | The characters of one bidirectional class, named after `bidi`: `R`, `AL`, `AN`, `EN`, `ES`, `CS`, `ET`, `ON`, `BN` or `NSM`. Every other character is `L`. |
| `joining` | The characters of one joining type, named after `joining`: `D`, `L`, `R` or `T`, which the rule of ZERO WIDTH NON-JOINER reads. A character `ArabicShaping.txt` does not list is of type `T` where its general category is `Mn`, `Me` or `Cf`, and of none of these otherwise. |
| `script` | The characters of one script, named after `script`: `Greek`, `Hebrew`, `Hiragana`, `Katakana` or `Han`, which the rules of KERAIA, GERESH, GERSHAYIM and KATAKANA MIDDLE DOT read. |
| `ccc` | The characters of one canonical combining class, named after `ccc`, other than 0. A virama's is 9. |
| `compose` | Each canonical composition NFC makes, `first+second=composite`, whose composite or both of whose parts a U-label may hold. It is read both ways: a composite is taken apart into its two parts. |
