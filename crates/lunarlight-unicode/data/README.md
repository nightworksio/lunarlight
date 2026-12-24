# Unicode's tables

Every table a component reads of Unicode is a file here, each at Unicode
17.0.0, which its first line names. One script writes them all, so they
are never of two versions.

`alphabetic.txt`, `lowercase.txt`, `numeric.txt` and `white-space.txt`
hold the classes a word is read by: Unicode's Alphabetic, Lowercase and
White_Space, and the numbers of any kind, whose general category is `Nd`,
`Nl` or `No`. They are what Rust's `char::is_alphabetic`, `is_lowercase`,
`is_whitespace` and `is_numeric` read, at one version in every toolchain.

`marks.txt` holds every combining mark of Unicode: each character whose
general category is `Mn`, `Mc` or `Me`.

`idna.txt` holds what IDNA2008 and UTS #46 ask of each character a label
may hold: whether RFC 5892 derives it as PVALID, and the properties of
Unicode's that the rules of RFC 5891, 5892 and 5893 read, for every
character IDNA2008 takes or UTS #46's mapping leaves in a label.
`uts46.txt` holds what UTS #46's mapping does to each character.

Never edit them. [`regenerate.py`](regenerate.py) writes them all from
files of Unicode 17.0.0 alone, so any Python runs it:

- the directory `UCD.zip` of <https://www.unicode.org/Public/17.0.0/ucd/>
  unpacks to, of which it reads the ten files below;
- UTS #46's `IdnaMappingTable.txt`, which is no part of that archive:
  <https://www.unicode.org/Public/17.0.0/idna/IdnaMappingTable.txt>.

| File of the database | What is read of it |
|------|---------------|
| `extracted/DerivedGeneralCategory.txt` | The general category. |
| `DerivedCoreProperties.txt` | Alphabetic, Lowercase and Default_Ignorable_Code_Point. |
| `PropList.txt` | White_Space, Noncharacter_Code_Point and Join_Control. |
| `extracted/DerivedBidiClass.txt` | The bidirectional class. |
| `extracted/DerivedCombiningClass.txt` | The canonical combining class. |
| `extracted/DerivedJoiningType.txt` | The joining type. |
| `Scripts.txt` | The script. |
| `UnicodeData.txt` | What a character is taken apart into, from which NFC and NFKC are made as UAX #15 says. |
| `DerivedNormalizationProps.txt` | Full_Composition_Exclusion, the composites NFC does not make. |
| `CaseFolding.txt` | The full case folding. |

Name the two: `python3 -I regenerate.py <directory>
<IdnaMappingTable.txt>`. It holds the SHA-256 of each file and refuses
one whose bytes are others, before it writes anything. A second run
changes nothing.

A newer Unicode is a newer table: set `UNICODE` in the script and in the
crate's `src/lib.rs`, set the digests to that version's files', run it,
and run the vectors. `.github/scripts/pins.py` compares the version each
file names with the newest.

A package in another language reads a table from a copy of its file,
which the same script writes: `python3 -I regenerate.py --copies` writes
the copies alone. A test of each package holds its copy to the file, or
every code point of it to the ranges a crate's `tables.json` holds.

A line is a name, then runs of code points in hexadecimal, `first-last`
or one alone.

| File | Its first line | Its second line |
|------|---------------|---------------|
| `alphabetic.txt` | `alphabetic` and the version. | `Alphabetic`: every character of that property. |
| `lowercase.txt` | `lowercase` and the version. | `Lowercase`: every character of that property. |
| `numeric.txt` | `numeric` and the version. | `N`: every character of the general category `Nd`, `Nl` or `No`. |
| `white-space.txt` | `white-space` and the version. | `White_Space`: every character of that property. |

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
| `joining` | The characters of one joining type, named after `joining`: `D`, `L`, `R` or `T`, which the rule of ZERO WIDTH NON-JOINER reads. A character of any other type is on no line. |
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
