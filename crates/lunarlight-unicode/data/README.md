# Unicode's tables

Every table a component reads of Unicode is a file here, each at Unicode
17.0.0, which its first line names. One script writes them all, so they
are never of two versions.

Unicode releases its data files under the
[Unicode License v3](LICENSE.txt), and the tables are written from them in a
form of their own.

`alphabetic.txt`, `lowercase.txt`, `numeric.txt` and `white-space.txt`
hold the classes a word is read by: Unicode's Alphabetic, Lowercase and
White_Space, and the numbers of any kind, whose general category is `Nd`,
`Nl` or `No`. They are what Rust's `char::is_alphabetic`, `is_lowercase`,
`is_whitespace` and `is_numeric` read, at one version in every toolchain.

`marks.txt` holds every combining mark of Unicode: each character whose
general category is `Mn`, `Mc` or `Me`.

`word.txt` holds the characters a word is made of, where a text is looked
through for whole words, and `small-letters.txt` the small letter of each
capital, by which a word is found in any case.

`graphemes.txt` holds what says where a grapheme cluster ends, as
UAX #29 reads a text: the Grapheme_Cluster_Break of each character, told
further apart by its Indic_Conjunct_Break and by whether it is
Extended_Pictographic. `grapheme-break-test.txt` holds every test Unicode
publishes of those rules, which the crate's tests run.

`width.txt` holds how many columns of a terminal a character takes, where
that is not one.

`escaped.txt` holds the characters Rust's `{:?}` writes as their escape in
a text. The crates write `{:?}` by the Unicode of their toolchain; a twin
writes it by this table, at this version.

`idna.txt` holds what IDNA2008 and UTS #46 ask of each character a label
may hold: whether RFC 5892 derives it as PVALID, and the properties of
Unicode's that the rules of RFC 5891, 5892 and 5893 read, for every
character IDNA2008 takes or UTS #46's mapping leaves in a label.
`uts46.txt` holds what UTS #46's mapping does to each character.

Never edit them. [`regenerate.py`](regenerate.py) writes them all from
files of Unicode 17.0.0 alone, so any Python runs it:

- the directory `UCD.zip` of <https://www.unicode.org/Public/17.0.0/ucd/>
  unpacks to, of which it reads the fifteen files below;
- UTS #46's `IdnaMappingTable.txt`, which is no part of that archive:
  <https://www.unicode.org/Public/17.0.0/idna/IdnaMappingTable.txt>.

| File of the database | What is read of it |
|------|---------------|
| `extracted/DerivedGeneralCategory.txt` | The general category. |
| `DerivedCoreProperties.txt` | Alphabetic, Lowercase, Default_Ignorable_Code_Point, Grapheme_Extend and Indic_Conjunct_Break. |
| `PropList.txt` | White_Space, Noncharacter_Code_Point and Join_Control. |
| `EastAsianWidth.txt` | East_Asian_Width. |
| `extracted/DerivedBidiClass.txt` | The bidirectional class. |
| `extracted/DerivedCombiningClass.txt` | The canonical combining class. |
| `extracted/DerivedJoiningType.txt` | The joining type. |
| `Scripts.txt` | The script. |
| `UnicodeData.txt` | What a character is taken apart into, from which NFC and NFKC are made as UAX #15 says, and its small letter. |
| `SpecialCasing.txt` | The characters that are small as others than `UnicodeData.txt` says, whatever is around them. |
| `DerivedNormalizationProps.txt` | Full_Composition_Exclusion, the composites NFC does not make. |
| `CaseFolding.txt` | The full case folding. |
| `auxiliary/GraphemeBreakProperty.txt` | Grapheme_Cluster_Break. |
| `auxiliary/GraphemeBreakTest.txt` | Every test of where a grapheme cluster ends. |
| `emoji/emoji-data.txt` | Extended_Pictographic. |

A file is named as it lies in the archive: the last three in its
directories `auxiliary` and `emoji`, as
<https://www.unicode.org/Public/17.0.0/ucd/auxiliary/GraphemeBreakTest.txt>
is.

Name the two: `python3 -I regenerate.py <directory>
<IdnaMappingTable.txt>`. It holds the SHA-256 of each file and refuses
one whose bytes are others, before it writes anything. A second run
changes nothing.

A newer Unicode is a newer table: set `UNICODE` in the script and in the
crate's `src/lib.rs`, set the digests to that version's files', run it,
and run the vectors. `.github/scripts/pins.py` holds the version each
file names to the script's `UNICODE`, and says when a newer one is out.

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

| Line of `word.txt` | What it holds |
|------|---------------|
| `word` | The version of Unicode the characters were read at. |
| `part` | Every character of the general category of a letter (`L`), a mark (`M`), a number (`N`), a connector (`Pc`, as `_`) or a format character (`Cf`, as a soft hyphen), but for U+200B, the zero width space, which parts two words. |

| Line of `small-letters.txt` | What it holds |
|------|---------------|
| `small-letters` | The version of Unicode the letters were read at. |
| `small` | Each run of capitals as `first[-last]=small`: the small letter of the first, the others' following it in order. It is the simple lowercase mapping, without a character `SpecialCasing.txt` makes small as others wherever it stands, as `İ`, which is small as two. |

A character is on one line of `graphemes.txt` at most, so one search
answers for it, and a character on none is of no kind the rules name.

| Line of `graphemes.txt` | What it holds |
|------|---------------|
| `graphemes` | The version of Unicode the lines were read at. |
| `CR`, `LF`, `Control` | The characters of that Grapheme_Cluster_Break. The surrogates are of `Control`. |
| `Extend` | Grapheme_Cluster_Break `Extend`, where Indic_Conjunct_Break is `Extend`: a conjunct may hold it. |
| `Linker` | Grapheme_Cluster_Break `Extend`, where Indic_Conjunct_Break is `Linker`: a virama that links two consonants. |
| `Extend_Alone` | Grapheme_Cluster_Break `Extend`, where there is no Indic_Conjunct_Break: U+200C, which ends a conjunct. |
| `ZWJ` | U+200D, whose Indic_Conjunct_Break is `Extend`. |
| `Regional_Indicator`, `Prepend`, `SpacingMark` | The characters of that Grapheme_Cluster_Break. |
| `L`, `V`, `T` | The jamo of Hangul of that Grapheme_Cluster_Break. |
| `Syllable` | The syllables of Hangul. One is `LV` where it is the first of each 28 from U+AC00 and `LVT` otherwise, which the code counts and the script holds Unicode's file to. |
| `Consonant` | The characters whose Indic_Conjunct_Break is `Consonant`. |
| `Extended_Pictographic` | The characters of that property. |

A line of `grapheme-break-test.txt` after its first, which names the
version, is one test: the code points of a text in hexadecimal, and a `/`
where a cluster ends between two. One ends before the first and after
the last of every text, which no line writes.

| Line of `width.txt` | What it holds |
|------|---------------|
| `width` | The version of Unicode the lines were read at. |
| `none` | The characters that take no column: a mark over another (general category `Mn` or `Me`), a format character (`Cf`) but for the soft hyphen, and a vowel or a trailing consonant of Hangul, drawn in the block of its leading one. |
| `wide` | The characters that take two: East_Asian_Width `W` or `F`, but for those of `none`. |

| Line of `escaped.txt` | What it holds |
|------|---------------|
| `escaped` | First the version of Unicode the characters were read at. The second line of that name holds every character that extends the grapheme before it (Grapheme_Extend), and every one of the general category `Cc`, `Cf`, `Co`, `Cn`, `Zl`, `Zp` or `Zs` but U+0020, which `{:?}` does not print. A surrogate is no character of a text, and is on neither. |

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
