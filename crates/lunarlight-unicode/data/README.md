# Unicode's tables

Every table a component reads of Unicode is a file here, each at Unicode
17.0.0, which its first line names: `marks.txt`, `idna.txt` and
`uts46.txt`. One script writes them all, so they are never of two
versions.

`marks.txt` holds every combining mark of Unicode: each character whose
general category is `Mn`, `Mc` or `Me`. Rust's standard library says
whether a character is a letter or a number and not whether it is a mark.

`idna.txt` holds what IDNA2008 and UTS #46 ask of each character a label
may hold: whether RFC 5892 derives it as PVALID, and the properties of
Unicode's that the rules of RFC 5891, 5892 and 5893 read, for every
character IDNA2008 takes or UTS #46's mapping leaves in a label.
`uts46.txt` holds what UTS #46's mapping does to each character.

Never edit them. [`regenerate.py`](regenerate.py) writes all three from:

- the tables of Python's `unicodedata` (Python 3.15 holds Unicode 17.0.0);
- two files of the Unicode Character Database 17.0.0,
  <https://www.unicode.org/Public/17.0.0/ucd/>: `ArabicShaping.txt` for
  the joining types and `Scripts.txt` for the scripts;
- UTS #46's `IdnaMappingTable.txt`,
  <https://www.unicode.org/Public/17.0.0/idna/>.

Download the three into a directory and name it: `python3 -I
regenerate.py <directory>`. It refuses a Python or a file of another
version. A newer Unicode is a newer table: set `UNICODE` in the script and
in the crate's `src/lib.rs`, run it with that version's Python and files,
and run the vectors. `.github/scripts/pins.py` compares the version each
file names with the newest.

A package in another language reads a table from a copy of its file,
which the same script writes: `python3 -I regenerate.py --copies` writes
the copies alone. A test of each package holds its copy to the file.

A line is a name, then runs of code points in hexadecimal, `first-last`
or one alone.

| Line of `marks.txt` | What it holds |
|------|---------------|
| `marks` | The version of Unicode the marks were read at. |
| `mark` | Every combining mark. |

| Line of `idna.txt` | What it holds |
|------|---------------|
| `idna` | The version of Unicode the tables were read at. |
| `pvalid` | The characters RFC 5892 (section 3) derives as PVALID. The CONTEXTJ and CONTEXTO ones are each taken by its rule, which the code holds. |
| `mark` | The combining marks (general category `M`) a label may hold, which no label begins with. |
| `bidi` | The characters of one bidirectional class, named after `bidi`: `R`, `AL`, `AN`, `EN`, `ES`, `CS`, `ET`, `ON`, `BN` or `NSM`, which RFC 5893's Bidi rule names, or `B`, `S`, `WS` and any other class a label may hold, which the rule takes in no label. Every other character is `L`. |
| `joining` | The characters of one joining type, named after `joining`: `D`, `L`, `R` or `T`, which the rule of ZERO WIDTH NON-JOINER reads. A character `ArabicShaping.txt` does not list is of type `T` where its general category is `Mn`, `Me` or `Cf`, and of none of these otherwise. |
| `script` | The characters of one script, named after `script`: `Greek`, `Hebrew`, `Hiragana`, `Katakana` or `Han`, which the rules of KERAIA, GERESH, GERSHAYIM and KATAKANA MIDDLE DOT read. |
| `ccc` | The characters of one canonical combining class, named after `ccc`, other than 0. A virama's is 9. |
| `compose` | Each canonical composition NFC makes, `first+second=composite`, whose composite or both of whose parts a label may hold. It is read both ways: a composite is taken apart into its two parts. A Hangul syllable is composed by arithmetic and is not listed. |

| Line of `uts46.txt` | What it holds |
|------|---------------|
| `uts46` | The version of Unicode the mapping was read at. |
| `valid` | The characters the mapping keeps, which a label may hold. |
| `ignored` | The characters the mapping takes out. |
| `deviation` | The four characters IDNA2003 and IDNA2008 read apart, each as `first[-last]=target`: kept where the processing is nontransitional, and mapped to the target, its characters parted by `+` and none where it is empty, where it is transitional. |
| `mapped` | The characters the mapping writes as others, each run `first[-last]=target`, every character of the run mapped to the same target. |

A character no line of `uts46.txt` names is disallowed: no label may hold
it.
