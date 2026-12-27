#!/usr/bin/env python3
"""Writes every table of Unicode's the components read, each at one version of Unicode.

    python3 -I crates/lunarlight-unicode/data/regenerate.py <ucd> <IdnaMappingTable.txt>
    python3 -I crates/lunarlight-unicode/data/regenerate.py --copies

The first writes every file beside it, and then the copies; the second writes the copies alone,
from the files as they are. A second run of either changes nothing.

`alphabetic.txt`, `lowercase.txt`, `numeric.txt` and `white-space.txt` hold the classes a word is
read by: Unicode's Alphabetic, Lowercase and White_Space, and the numbers of any kind, of the
general category Nd, Nl or No. `marks.txt` holds every combining mark: each character whose
general category is Mn, Mc or Me.

`word.txt` holds the characters a word is made of, where a text is looked through for whole
words: each whose general category is a letter, a mark, a number, a connector or a format
character, but for the zero width space. `small-letters.txt` holds the small letter of each
capital that has one of a single character.

`graphemes.txt` holds what says where a grapheme cluster ends, as UAX #29 reads a text: the
Grapheme_Cluster_Break of each character, with its Indic_Conjunct_Break and whether it is
Extended_Pictographic, every character on one line at most. `grapheme-break-test.txt` holds
every test Unicode publishes of those rules, which the crate's tests run.

`width.txt` holds how many columns of a terminal a character takes, where that is not one: none
for a mark over another, and two for an ideograph, as UAX #11's East_Asian_Width says.

`idna.txt` and `uts46.txt` hold what IDNA asks of each character of a label. A host name in
another script is valid where each of its labels is a U-label (RFC 5890, section 2.3.2.1): every
character PVALID, or CONTEXTJ or CONTEXTO with its rule met (RFC 5892), the label in Normalization
Form C, and, in a name with a right-to-left label, each label held to the Bidi rule (RFC 5893).
UTS #46 maps a name before it checks it, and takes a few more characters than IDNA2008 does. Each
of those asks a property of Unicode's of a character, and this writes the ones the checks read,
for the characters a label may hold under either.

Every property is read at Unicode 17.0.0, from files alone, so the Python that runs this is any.
`<ucd>` is the directory `UCD.zip` of https://www.unicode.org/Public/17.0.0/ucd/ unpacks to, of
which this reads:

- `extracted/DerivedGeneralCategory.txt`: the general category, by which a mark and a number are
  told, and which RFC 5892 reads;
- `DerivedCoreProperties.txt`: Alphabetic, Lowercase, Default_Ignorable_Code_Point and
  Indic_Conjunct_Break;
- `PropList.txt`: White_Space, Noncharacter_Code_Point and Join_Control;
- `EastAsianWidth.txt`: East_Asian_Width;
- `extracted/DerivedBidiClass.txt`: the bidirectional class;
- `extracted/DerivedCombiningClass.txt`: the canonical combining class;
- `extracted/DerivedJoiningType.txt`: the joining type;
- `Scripts.txt`: the script;
- `UnicodeData.txt`: what a character is taken apart into, its sixth field, from which the
  normalization forms are made here as UAX #15 says, and its small letter, its fourteenth;
- `SpecialCasing.txt`: the characters that are small as others than `UnicodeData.txt` says,
  whatever is around them;
- `DerivedNormalizationProps.txt`: Full_Composition_Exclusion, the composites NFC does not make;
- `CaseFolding.txt`: the full case folding, its lines of status C and F;
- `auxiliary/GraphemeBreakProperty.txt`: Grapheme_Cluster_Break;
- `auxiliary/GraphemeBreakTest.txt`: the tests of where a grapheme cluster ends;
- `emoji/emoji-data.txt`: Extended_Pictographic.

`<IdnaMappingTable.txt>` is UTS #46's table, which is no part of `UCD.zip`:
https://www.unicode.org/Public/17.0.0/idna/IdnaMappingTable.txt. It says what the mapping does to
each character, and which it takes.

This refuses a file whose bytes are not the ones FILES pins by their SHA-256, so that the tables
are never of two versions, and `UnicodeData.txt`, which names no version, is the right one too.
For a newer Unicode, change UNICODE here and in the crate's `src/lib.rs`, set each digest of FILES
to that version's file's, which the refusal names, run this, and run the vectors. README.md says
what the lines hold.

A package in another language reads a table from a copy of its file, written as a module of that
language. COPIES, PYTHON, GO, SWIFT and JAVA name each, and a test of its package holds it to the
file, or every code point of it to the ranges a crate writes into its `tables.json`.
"""

import hashlib
import sys
from pathlib import Path
from typing import NamedTuple

LAST = 0x10FFFF

# The files named more than once here, each by one name: Unicode's list of
# every character, its derived properties, what says where a grapheme
# cluster ends and the tests of that, and the four tables of a class of
# characters.
UNICODE_DATA = "UnicodeData.txt"
CORE = "DerivedCoreProperties.txt"
BREAKS = "auxiliary/GraphemeBreakProperty.txt"
BREAK_TEST = "auxiliary/GraphemeBreakTest.txt"
ALPHABETIC = "alphabetic.txt"
LOWERCASE = "lowercase.txt"
NUMERIC = "numeric.txt"
WHITE_SPACE = "white-space.txt"
SPECIAL_CASING = "SpecialCasing.txt"

# The version of Unicode every property is read at.
UNICODE = "17.0.0"

DATA = Path(__file__).parent
ROOT = DATA.parents[2]

# Each file read, as it is named in `<ucd>`, and the SHA-256 of its bytes at UNICODE.
FILES = {
    "CaseFolding.txt": "ff8d8fefbf123574205085d6714c36149eb946d717a0c585c27f0f4ef58c4183",
    CORE: "24c7fed1195c482faaefd5c1e7eb821c5ee1fb6de07ecdbaa64b56a99da22c08",
    "DerivedNormalizationProps.txt": "71fd6a206a2c0cdd41feb6b7f656aa31091db45e9cedc926985d718397f9e488",
    "PropList.txt": "130dcddcaadaf071008bdfce1e7743e04fdfbc910886f017d9f9ac931d8c64dd",
    "Scripts.txt": "9f5e50d3abaee7d6ce09480f325c706f485ae3240912527e651954d2d6b035bf",
    "EastAsianWidth.txt": "ea7ce50f3444a050333448dffef1cadd9325af55cbb764b4a2280faf52170a33",
    SPECIAL_CASING: "efc25faf19de21b92c1194c111c932e03d2a5eaf18194e33f1156e96de4c9588",
    UNICODE_DATA: "2e1efc1dcb59c575eedf5ccae60f95229f706ee6d031835247d843c11d96470c",
    BREAKS: "d6b51d1d2ae5c33b451b7ed994b48f1f4dc62b2272a5831e7fd418514a6bae89",
    BREAK_TEST: "e2d134d2c52919bace503ebb6a551c1855fe1a1faec18478c78fff254a1793ec",
    "emoji/emoji-data.txt": "2cb2bb9455cda83e8481541ecf5b6dfda66a3bb89efa3fa7c5297eccf607b72b",
    "extracted/DerivedBidiClass.txt": "4867b4b7f0731ed1bfcd34cc6251211ff1542541fce0734b6fbda139ee80b3a4",
    "extracted/DerivedCombiningClass.txt": "191463abfbd202703c6fd6776a92a23ac44ec65e0476a7f95aa91ca492cef29b",
    "extracted/DerivedGeneralCategory.txt": "d62e5bab70ca74f099343f71224fa051cb1fdd61a1ab45c0488c44cfc0b6102e",
    "extracted/DerivedJoiningType.txt": "f39ebe974825d6736aee15582250307aa532b2cfab3caf3f86bd23fddc9c5c4d",
    # UTS #46's table, which is named on its own and stands in no directory of the database's.
    "IdnaMappingTable.txt": "87f05505dc026fdb2bff16132bdc68a8014675836882a9a2b1844540ad3be382",
}

# RFC 5892, section 2.6: the characters whose property is set by hand.
EXCEPTIONS_PVALID = {0x00DF, 0x03C2, 0x06FD, 0x06FE, 0x0F0B, 0x3007}
EXCEPTIONS_CONTEXTO = {0x00B7, 0x0375, 0x05F3, 0x05F4, 0x30FB, *range(0x0660, 0x066A), *range(0x06F0, 0x06FA)}
EXCEPTIONS_DISALLOWED = {0x0640, 0x07FA, 0x302E, 0x302F, *range(0x3031, 0x3036), 0x303B}
# Section 2.5, LDH: the hyphen, the digits and the small letters of ASCII.
LDH = {0x2D, *range(0x30, 0x3A), *range(0x61, 0x7B)}
# Section 2.4, IgnorableBlocks: Combining Diacritical Marks for Symbols, Musical Symbols and Ancient
# Greek Musical Notation.
IGNORABLE_BLOCKS = [(0x20D0, 0x20FF), (0x1D100, 0x1D1FF), (0x1D200, 0x1D24F)]
# Section 2.9, OldHangulJamo: the conjoining jamo, of Hangul_Syllable_Type L, V or T.
OLD_HANGUL_JAMO = [(0x1100, 0x11FF), (0xA960, 0xA97F), (0xD7B0, 0xD7FF)]
# Section 2.1, LetterDigits.
LETTER_DIGITS = {"Ll", "Lu", "Lo", "Nd", "Lm", "Mn", "Mc"}
# The general categories of a combining mark, and of a number of any kind.
MARKS = {"Mn", "Mc", "Me"}
NUMBERS = {"Nd", "Nl", "No"}
# The general categories of a character a terminal gives no column: a mark over or around the
# character before it, and a format character. A soft hyphen is shown as a hyphen.
NO_COLUMN = {"Mn", "Me", "Cf"}
SOFT_HYPHEN = 0x00AD
# The values of East_Asian_Width whose characters take two columns: Wide and Fullwidth.
TWO_COLUMNS = {"W", "F"}
# What a word is made of: the first letter of the general category of a letter, a mark and a
# number, and the categories of a connector, as `_`, and of a format character, as a soft hyphen.
WORD_KINDS = "LMN"
WORD_CATEGORIES = {"Pc", "Cf"}
# The zero width space, a format character that is there to part two words, and so is of none.
ZERO_WIDTH_SPACE = 0x200B

# The bidirectional classes a label may hold besides L, which is every other one's: those RFC
# 5893's Bidi rule names, then those it names none of, which it takes in no label.
BIDI = ["R", "AL", "AN", "EN", "ES", "CS", "ET", "ON", "BN", "NSM",
        "B", "S", "WS", "LRE", "LRO", "RLE", "RLO", "PDF", "LRI", "RLI", "FSI", "PDI"]
# The joining types the rule of ZERO WIDTH NON-JOINER reads (RFC 5892, appendix A.1).
JOINING = ["D", "L", "R", "T"]
# The scripts the rules of appendix A.4, A.5, A.6 and A.7 read.
SCRIPTS = ["Greek", "Hebrew", "Hiragana", "Katakana", "Han"]
# What UTS #46's mapping does to a character, as IdnaMappingTable.txt names it. A character of
# any other status is disallowed, which uts46.txt leaves unwritten.
STATUSES = ["valid", "ignored", "mapped", "deviation", "disallowed"]

# Each line of graphemes.txt, by what its characters are: their Grapheme_Cluster_Break, their
# Indic_Conjunct_Break and whether they are Extended_Pictographic, each None or False where a
# character has none. UAX #29's rules read all three, and a character is of one line, so that one
# search of the table answers for it. A character that has none of the three is on no line, and
# one whose three no line is for is refused. A syllable of Hangul is LV where it is the first of
# each TRAILING_COUNT and LVT otherwise, which the code counts and this holds the file to.
SYLLABLE = "Syllable"
GRAPHEMES = {
    ("CR", None, False): "CR",
    ("LF", None, False): "LF",
    ("Control", None, False): "Control",
    ("Extend", "Extend", False): "Extend",
    ("Extend", "Linker", False): "Linker",
    ("Extend", None, False): "Extend_Alone",
    ("ZWJ", "Extend", False): "ZWJ",
    ("Regional_Indicator", None, False): "Regional_Indicator",
    ("Prepend", None, False): "Prepend",
    ("SpacingMark", None, False): "SpacingMark",
    ("L", None, False): "L",
    ("V", None, False): "V",
    ("T", None, False): "T",
    ("LV", None, False): SYLLABLE,
    ("LVT", None, False): SYLLABLE,
    (None, "Consonant", False): "Consonant",
    (None, None, True): "Extended_Pictographic",
}
# How GraphemeBreakTest.txt writes that a cluster ends at a place, and that none does.
BREAK = "\u00f7"
JOIN = "\u00d7"

# The syllables of Hangul, which are taken apart and composed by arithmetic (the Unicode
# Standard, section 3.12): the first syllable, the first of each kind of jamo, the place before
# the first trailing one, and how many of each kind there are.
SYLLABLES = 0xAC00
LEADING = 0x1100
VOWELS = 0x1161
TRAILING = 0x11A7
VOWEL_COUNT = 21
TRAILING_COUNT = 28
SYLLABLE_COUNT = 19 * VOWEL_COUNT * TRAILING_COUNT


def assigned(point):
    return 0xD800 > point or point > 0xDFFF


def within(point, blocks):
    return any(first <= point <= last for first, last in blocks)


def ranges(points):
    """`points` as runs, each `first-last` in hexadecimal, or `first` alone."""
    runs = []
    for point in sorted(points):
        if runs and runs[-1][1] == point - 1:
            runs[-1][1] = point
        else:
            runs.append([point, point])
    return " ".join(f"{first:x}" if first == last else f"{first:x}-{last:x}" for first, last in runs)


def lines_of(path, name):
    """The lines of the file at `path`, once its bytes are the ones FILES pins for `name`."""
    try:
        written = Path(path).read_bytes()
    except OSError as error:
        sys.exit(f"{path}, the {name} of Unicode {UNICODE}, cannot be read: {error.strerror}")
    digest = hashlib.sha256(written).hexdigest()
    if digest != FILES[name]:
        sys.exit(f"{path} is not the {name} of Unicode {UNICODE}: the SHA-256 of its bytes is {digest}")
    return written.decode("utf-8").splitlines()


def fields_of(lines):
    """Each line of data of `lines` as its fields, its comment left out."""
    data = (line.partition("#")[0].strip() for line in lines)
    return [[field.strip() for field in line.split(";")] for line in data if line]


def read(ucd, name):
    return fields_of(lines_of(Path(ucd, name), name))


def points_of(written):
    """The code points of `first..last` or of one alone."""
    first, _, last = written.partition("..")
    return range(int(first, 16), int(last or first, 16) + 1)


def values(ucd, name, default):
    """The value `name` gives each code point, its second field, but where that is `default`."""
    found = {}
    for fields in read(ucd, name):
        if fields[1] != default:
            for point in points_of(fields[0]):
                found[point] = fields[1]
    return found


def properties(ucd, name, wanted):
    """The code points of each property of `wanted`, as `name` lists them, a property a line."""
    found = {each: set() for each in wanted}
    for fields in read(ucd, name):
        if len(fields) == 2 and fields[1] in found:
            found[fields[1]].update(points_of(fields[0]))
    missing = sorted(each for each in wanted if not found[each])
    if missing:
        sys.exit(f"{name} lists no character of {missing}")
    return found


class Characters:
    """What the files of the Unicode Character Database say of each character."""

    def __init__(self, ucd):
        self.categories = values(ucd, "extracted/DerivedGeneralCategory.txt", "Cn")
        self.bidi = values(ucd, "extracted/DerivedBidiClass.txt", "L")
        self.classes = {
            point: int(value) for point, value in values(ucd, "extracted/DerivedCombiningClass.txt", "0").items()
        }
        self.joinings = values(ucd, "extracted/DerivedJoiningType.txt", "U")
        self.scripts = values(ucd, "Scripts.txt", "Unknown")
        core = properties(ucd, CORE, ["Alphabetic", "Lowercase", "Default_Ignorable_Code_Point"])
        listed = properties(ucd, "PropList.txt", ["White_Space", "Noncharacter_Code_Point", "Join_Control"])
        self.alphabetic = core["Alphabetic"]
        self.lowercase = core["Lowercase"]
        self.ignorable = core["Default_Ignorable_Code_Point"]
        self.white = listed["White_Space"]
        self.noncharacters = listed["Noncharacter_Code_Point"]
        self.join_controls = listed["Join_Control"]
        # What says where a grapheme cluster ends. A line of Indic_Conjunct_Break names the
        # property and then its value.
        self.breaks = values(ucd, BREAKS, "Other")
        self.widths = values(ucd, "EastAsianWidth.txt", "N")
        self.conjuncts = {
            point: fields[2] for fields in read(ucd, CORE) if fields[1] == "InCB" for point in points_of(fields[0])
        }
        self.pictographs = properties(ucd, "emoji/emoji-data.txt", ["Extended_Pictographic"])["Extended_Pictographic"]
        excluded = properties(ucd, "DerivedNormalizationProps.txt", ["Full_Composition_Exclusion"])
        # What each character is taken apart into: whether only a compatibility form takes it
        # apart, which UnicodeData.txt marks with a tag such as `<wide>`, and the parts.
        self.decompositions = {}
        # What each character is small as, where that is not itself: one character by
        # UnicodeData.txt, and whatever SpecialCasing.txt says instead of a character alone.
        small = {}
        # A line of UnicodeData.txt holds no comment, and a name may hold any character.
        for line in lines_of(Path(ucd, UNICODE_DATA), UNICODE_DATA):
            fields = line.split(";")
            if fields[13]:
                small[int(fields[0], 16)] = (int(fields[13], 16),)
            parts = fields[5].split()
            if parts:
                tagged = parts[0].startswith("<")
                self.decompositions[int(fields[0], 16)] = (tagged, tuple(int(part, 16) for part in parts[tagged:]))
        # The two characters NFC makes each composite of.
        self.pairs = {
            parts: point
            for point, (tagged, parts) in self.decompositions.items()
            if not tagged and len(parts) == 2 and point not in excluded["Full_Composition_Exclusion"]
        }
        # A line of SpecialCasing.txt that ends in a condition, a field more, says what a
        # character is among others, and nothing of it alone.
        for fields in read(ucd, SPECIAL_CASING):
            if len(fields) == 5:
                small[int(fields[0], 16)] = tuple(int(part, 16) for part in fields[1].split())
        # The small letter of each capital that has one of a single character. The capital `İ`
        # of Turkish is small as two, an `i` and a dot above, and so has none.
        self.small = {
            point: parts[0] for point, parts in small.items() if len(parts) == 1 and parts[0] != point
        }
        # The full case folding: the lines of status C, common, and F, full.
        self.folds = {
            int(fields[0], 16): tuple(int(part, 16) for part in fields[2].split())
            for fields in read(ucd, "CaseFolding.txt")
            if fields[1] in ("C", "F")
        }

    def category(self, point):
        return self.categories.get(point, "Cn")

    def combining(self, point):
        return self.classes.get(point, 0)

    def apart(self, point, compatible):
        """`point` taken apart as far as it goes, by the compatibility forms too where
        `compatible`."""
        syllable = point - SYLLABLES
        if 0 <= syllable < SYLLABLE_COUNT:
            within_leading = syllable % (VOWEL_COUNT * TRAILING_COUNT)
            parts = [LEADING + syllable // (VOWEL_COUNT * TRAILING_COUNT), VOWELS + within_leading // TRAILING_COUNT]
            if syllable % TRAILING_COUNT:
                parts.append(TRAILING + syllable % TRAILING_COUNT)
            return parts
        tagged, parts = self.decompositions.get(point, (False, ()))
        if not parts or (tagged and not compatible):
            return [point]
        return [each for part in parts for each in self.apart(part, compatible)]

    def composite(self, first, second):
        """The character NFC makes of `first` and `second`, or None."""
        leading = first - LEADING
        vowel = second - VOWELS
        if 0 <= leading < 19 and 0 <= vowel < VOWEL_COUNT:
            return SYLLABLES + (leading * VOWEL_COUNT + vowel) * TRAILING_COUNT
        syllable = first - SYLLABLES
        trailing = second - TRAILING
        if 0 <= syllable < SYLLABLE_COUNT and syllable % TRAILING_COUNT == 0 and 0 < trailing < TRAILING_COUNT:
            return first + trailing
        return self.pairs.get((first, second))

    def normal(self, points, compatible):
        """`points` in Normalization Form C, or KC where `compatible` (UAX #15)."""
        apart = [each for point in points for each in self.apart(point, compatible)]
        # The marks of a run are put in the order of their classes, each kept behind its equals.
        for at in range(1, len(apart)):
            combining = self.combining(apart[at])
            while combining and at and self.combining(apart[at - 1]) > combining:
                apart[at - 1], apart[at] = apart[at], apart[at - 1]
                at -= 1
        # Each character is composed with the last starter, where nothing of its class or a
        # higher one stands between them.
        composed = []
        starter = None
        last = 0
        for point in apart:
            combining = self.combining(point)
            made = None if starter is None else self.composite(composed[starter], point)
            if made is not None and (last < combining or last == 0):
                composed[starter] = made
                continue
            if combining == 0:
                starter = len(composed)
            last = combining
            composed.append(point)
        return composed

    def folded(self, points):
        return [each for point in points for each in self.folds.get(point, (point,))]

    def unstable(self, point):
        """RFC 5892, section 2.2: whether NFKC, case folding and NFKC again change it."""
        return self.normal(self.folded(self.normal([point], True)), True) != [point]

    def derived(self, point):
        """RFC 5892, section 3: PVALID, CONTEXTJ, CONTEXTO or anything else."""
        if point in EXCEPTIONS_PVALID:
            return "PVALID"
        if point in EXCEPTIONS_CONTEXTO:
            return "CONTEXTO"
        if point in EXCEPTIONS_DISALLOWED:
            return "DISALLOWED"
        category = self.category(point)
        if category == "Cn" and point not in self.noncharacters:
            return "UNASSIGNED"
        if point in LDH:
            return "PVALID"
        if point in self.join_controls:
            return "CONTEXTJ"
        if self.unstable(point):
            return "DISALLOWED"
        if point in self.ignorable or point in self.white or point in self.noncharacters:
            return "DISALLOWED"
        if within(point, IGNORABLE_BLOCKS) or within(point, OLD_HANGUL_JAMO):
            return "DISALLOWED"
        if category in LETTER_DIGITS:
            return "PVALID"
        return "DISALLOWED"


def mapping(path):
    """What IdnaMappingTable.txt says of each character: its status and what it is mapped to."""
    status = {}
    for fields in fields_of(lines_of(path, "IdnaMappingTable.txt")):
        kind = fields[1]
        if kind not in STATUSES:
            sys.exit(f"IdnaMappingTable.txt has a status this does not know: {kind}")
        target = tuple(int(part, 16) for part in fields[2].split()) if len(fields) > 2 else ()
        for point in points_of(fields[0]):
            status[point] = (kind, target)
    return status


def mapped_words(status, kind):
    """Each character of `kind` with what it is mapped to, `first[-last]=target`, a run of
    characters in a row mapped to the same text written once, and the text's characters parted by
    `+`. A character mapped to nothing is written `first=`."""
    runs = []
    for point in sorted(point for point, (each, _) in status.items() if each == kind):
        target = status[point][1]
        if runs and runs[-1][1] == point - 1 and runs[-1][2] == target:
            runs[-1][1] = point
        else:
            runs.append([point, point, target])
    words = []
    for first, last, target in runs:
        written = f"{first:x}" if first == last else f"{first:x}-{last:x}"
        words.append(f"{written}=" + "+".join(f"{part:x}" for part in target))
    return " ".join(words)


def compositions_of(unicode, points, held):
    """Every canonical composition whose composite a label may hold, or whose two parts it may:
    each composite of two characters that NFC writes again as itself, as `(first, second, composite)`."""
    found = []
    for point in points:
        tagged, parts = unicode.decompositions.get(point, (False, ()))
        if tagged or len(parts) != 2 or unicode.normal(parts, False) != [point]:
            continue
        if point in held or (parts[0] in held and parts[1] in held):
            found.append((parts[0], parts[1], point))
    return found


def bidi_lines(unicode, held):
    """A line for each class of BIDI, but one no character a label may hold is of."""
    others = {unicode.bidi.get(point, "L") for point in held} - set(BIDI) - {"L"}
    if others:
        sys.exit(f"a label may hold a character of the bidirectional class {sorted(others)}")
    lines = []
    for name in BIDI:
        found = ranges(point for point in held if unicode.bidi.get(point, "L") == name)
        if found:
            lines.append(f"bidi {name} {found}")
    return lines


def class_lines(unicode, points):
    """A line for each canonical combining class but 0, with the characters of `points` of it."""
    classes = {}
    for point in points:
        combining = unicode.combining(point)
        if combining:
            classes.setdefault(combining, set()).add(point)
    return [f"ccc {combining} {ranges(classes[combining])}" for combining in sorted(classes)]


def idna_lines(unicode, points, pvalid, held):
    """The lines of idna.txt."""
    compositions = compositions_of(unicode, points, held)
    composed = {point for triple in compositions for point in triple}
    lines = [f"idna unicode {UNICODE}", f"pvalid {ranges(pvalid)}"]
    lines.append(f"mark {ranges(point for point in held if unicode.category(point) in MARKS)}")
    lines += bidi_lines(unicode, held)
    lines += [f"joining {name} {ranges(point for point in held if unicode.joinings.get(point) == name)}" for name in JOINING]
    lines += [f"script {name} {ranges(point for point in held if unicode.scripts.get(point) == name)}" for name in SCRIPTS]
    lines += class_lines(unicode, held | composed)
    ordered = sorted(compositions, key=lambda triple: triple[2])
    lines.append("compose " + " ".join(f"{first:x}+{second:x}={composite:x}" for first, second, composite in ordered))
    return lines


def set_lines(name, line, points):
    """The lines of a file that holds one set of characters: what it is and its version, then the
    set, named `line`."""
    return [f"{name} unicode {UNICODE}", f"{line} {ranges(points)}"]


def word(unicode, point):
    """Whether `point` is of a word."""
    category = unicode.category(point)
    return (category[0] in WORD_KINDS or category in WORD_CATEGORIES) and point != ZERO_WIDTH_SPACE


def width_lines(categories, breaks, widths):
    """The lines of width.txt: the characters that take no column and those that take two. A vowel
    or a trailing consonant of Hangul is drawn into the block its leading one takes, and a mark
    takes none whatever its East_Asian_Width."""
    none = {point for point, category in categories.items() if category in NO_COLUMN} - {SOFT_HYPHEN}
    none |= {point for point, kind in breaks.items() if kind in ("V", "T") and within(point, OLD_HANGUL_JAMO)}
    wide = {point for point, width in widths.items() if width in TWO_COLUMNS} - none
    return [f"width unicode {UNICODE}", f"none {ranges(none)}", f"wide {ranges(wide)}"]


def small_lines(small):
    """The lines of small-letters.txt: each run of capitals, `first-last` or one alone, and
    after a `=` the small letter of the first, the others' following it in order."""
    runs = []
    for point in sorted(small):
        if runs and runs[-1][1] == point - 1 and small[point] - small[runs[-1][0]] == point - runs[-1][0]:
            runs[-1][1] = point
        else:
            runs.append([point, point])
    words = [
        (f"{first:x}" if first == last else f"{first:x}-{last:x}") + f"={small[first]:x}" for first, last in runs
    ]
    return [f"small-letters unicode {UNICODE}", f"small {' '.join(words)}"]


def grapheme_lines(unicode):
    """The lines of graphemes.txt: a line for each name of GRAPHEMES, in its order."""
    lines = {name: set() for name in GRAPHEMES.values()}
    for point in range(LAST + 1):
        three = (unicode.breaks.get(point), unicode.conjuncts.get(point), point in unicode.pictographs)
        if three == (None, None, False):
            continue
        if three not in GRAPHEMES:
            sys.exit(f"U+{point:04X} is {three}, which no line of graphemes.txt is for")
        lines[GRAPHEMES[three]].add(point)
    syllables = range(SYLLABLES, SYLLABLES + SYLLABLE_COUNT)
    first = {point for point in lines[SYLLABLE] if unicode.breaks[point] == "LV"}
    if lines[SYLLABLE] != set(syllables) or first != set(syllables[::TRAILING_COUNT]):
        sys.exit(f"the syllables of Hangul are not LV at each {TRAILING_COUNT} from U+{SYLLABLES:04X} and LVT between")
    return [f"graphemes unicode {UNICODE}"] + [f"{name} {ranges(found)}" for name, found in lines.items()]


def break_test_line(words):
    """One test of GraphemeBreakTest.txt, whose `words` are a mark, then a code point and a mark
    for each character: the code points in hexadecimal, and a `/` where a cluster ends between
    two."""
    marks = words[::2]
    if len(words) % 2 == 0 or marks[0] != BREAK or marks[-1] != BREAK or set(marks) - {BREAK, JOIN}:
        sys.exit(f"{BREAK_TEST} has a test this cannot read: {' '.join(words)}")
    written = []
    for point, mark in zip(words[1::2], marks[1:]):
        written.append(f"{int(point, 16):x}")
        if mark == BREAK:
            written.append("/")
    return " ".join(written[:-1])


def break_test_lines(ucd):
    """The lines of grapheme-break-test.txt: every test of GraphemeBreakTest.txt, as many as the
    file says it holds."""
    lines = lines_of(Path(ucd, BREAK_TEST), BREAK_TEST)
    tests = [words for words in (line.partition("#")[0].split() for line in lines) if words]
    if [line for line in lines if line.startswith("# Lines: ")] != [f"# Lines: {len(tests)}"]:
        sys.exit(f"{BREAK_TEST} holds {len(tests)} tests, and says it holds another number")
    return [f"grapheme-break-test unicode {UNICODE}"] + [break_test_line(words) for words in tests]


def uts46_lines(status):
    """The lines of uts46.txt."""
    return [
        f"uts46 unicode {UNICODE}",
        f"valid {ranges(point for point, (kind, _) in status.items() if kind == 'valid')}",
        f"ignored {ranges(point for point, (kind, _) in status.items() if kind == 'ignored')}",
        f"deviation {mapped_words(status, 'deviation')}",
        f"mapped {mapped_words(status, 'mapped')}",
    ]


class Copy(NamedTuple):
    """A module of TypeScript that holds copies of files of this directory: where the module is
    from the repository's root, the comment at its head, and each file with the constant the
    module exports it as and the comment on the constant, and then the names of the lines of the
    file the copy leaves out, where it holds a part of it."""
    path: str
    head: str
    tables: list


COPIES = [
    Copy(
        "packages/ts/idna/src/data.ts",
        "// What IDNA asks of each character a label may hold, as the Rust crate `lunarlight-idna` reads it\n"
        "// through `lunarlight-unicode`: the file `idna.txt` of `crates/lunarlight-unicode/data`, and of\n"
        "// its `uts46.txt` every line but `mapped`, which only a name that is mapped reads. Its README\n"
        "// says what their lines hold. Its `regenerate.py` writes the files and these copies of them, and\n"
        "// a test holds each copy to its file.\n",
        [
            (
                "idna.txt",
                "IDNA",
                "/** The tables, a table to a line: its name, then its runs of code points in hexadecimal. */\n",
            ),
            (
                "uts46.txt",
                "UTS46",
                "/**\n"
                " * What UTS #46's mapping keeps, takes out and reads two ways, a table to a line, without the\n"
                " * characters it writes as others.\n"
                " */\n",
                "mapped",
            ),
        ],
    ),
    Copy(
        "packages/ts/codegen/src/data.ts",
        "// What a name cannot leave out, as the Rust crate `lunarlight-codegen` reads it through\n"
        "// `lunarlight-unicode`: the files `marks.txt`, `alphabetic.txt` and `numeric.txt` of\n"
        "// `crates/lunarlight-unicode/data`, whose README says what their lines hold. Its `regenerate.py`\n"
        "// writes the files and these copies of them, and a test holds each copy to its file.\n",
        [
            (
                "marks.txt",
                "MARKS",
                "/** The marks: the version of Unicode they are of, then their runs of code points in hex. */\n",
            ),
            (
                ALPHABETIC,
                "ALPHABETIC",
                "/** Unicode's Alphabetic: the version it is of, then its runs of code points in hexadecimal. */\n",
            ),
            (
                NUMERIC,
                "NUMERIC",
                "/** The numbers of any kind: the version they are of, then their runs of code points. */\n",
            ),
        ],
    ),
    Copy(
        "packages/ts/locale/src/unicode.ts",
        "// What a word is made of and a capital's small letter, as the Rust crate `lunarlight-locale`\n"
        "// reads them through `lunarlight-unicode`: the files `word.txt` and `small-letters.txt` of\n"
        "// `crates/lunarlight-unicode/data`, whose README says what their lines hold. Its `regenerate.py`\n"
        "// writes the files and these copies of them, and a test holds each copy to its file.\n",
        [
            (
                "word.txt",
                "WORD",
                "/** The characters of a word: the version they are of, then their runs of code points in hex. */\n",
            ),
            (
                "small-letters.txt",
                "SMALL_LETTERS",
                "/** The small letters: their version, then each run of capitals and its first small letter. */\n",
            ),
        ],
    ),
    Copy(
        "packages/ts/secret/src/data.ts",
        "// The classes a word is read by, as the Rust crate `lunarlight-secret` reads them through\n"
        "// `lunarlight-unicode`: the files `alphabetic.txt`, `lowercase.txt` and `numeric.txt` of\n"
        "// `crates/lunarlight-unicode/data`, whose README says what their lines hold. Its `regenerate.py`\n"
        "// writes the files and these copies of them, and a test holds each copy to its file.\n",
        [
            (
                ALPHABETIC,
                "ALPHABETIC",
                "/** Unicode's Alphabetic: the version it is of, then its runs of code points in hexadecimal. */\n",
            ),
            (
                LOWERCASE,
                "LOWERCASE",
                "/** Unicode's Lowercase: the version it is of, then its runs of code points in hexadecimal. */\n",
            ),
            (
                NUMERIC,
                "NUMERIC",
                "/** The numbers of any kind: the version they are of, then their runs of code points. */\n",
            ),
        ],
    ),
    Copy(
        "packages/ts/shown/src/data.ts",
        "// How many columns of a terminal a character takes, as the Rust crate `lunarlight-shown` reads it\n"
        "// through `lunarlight-unicode`: the file `width.txt` of `crates/lunarlight-unicode/data`, whose\n"
        "// README says what its lines hold. Its `regenerate.py` writes the file and this copy of it, and a\n"
        "// test holds the copy to its file.\n",
        [
            (
                "width.txt",
                "WIDTH",
                "/** The characters of no column and of two: their version, then the runs of each in hex. */\n",
            ),
        ],
    ),
]


def constant(file, name, doc, text):
    """The constant `name` of a module, which holds `text`, the file, a line of it to a line of
    the module, under its comment `doc`.

    A line of a file here holds letters, digits, spaces and `+`, `-`, `_` and `=`, so each is
    written between quotes as it is.
    """
    lines = text.splitlines()
    if not lines or any("'" in line or "\\" in line for line in lines):
        sys.exit(f"{file} cannot be written as the lines of a module")
    quoted = " +\n".join(f"    '{line}\\n'" for line in lines)
    return f"{doc}export const {name}: string =\n{quoted};\n"


def without(text, left):
    """`text` without each line whose name, its first word, is one of `left`."""
    return "".join(line for line in text.splitlines(keepends=True) if line.split(" ", 1)[0] not in left)


def module(copy, data):
    """The module of `copy`, from the files of `data`."""
    constants = [
        constant(file, name, doc, without(Path(data, file).read_text("utf-8"), left))
        for file, name, doc, *left in copy.tables
    ]
    return f"{copy.head}\n" + "\n".join(constants)


def runs_of(data, file):
    """The runs of the one set `file` of `data` holds, each as its first and last code point."""
    words = Path(data, file).read_text("utf-8").splitlines()[1].split(" ")[1:]
    return [(int(first, 16), int(last or first, 16)) for first, _, last in (word.partition("-") for word in words)]


def filled(items, indent, width):
    """`items` as lines of `indent` and then as many of them as `width` takes, each with a comma
    after it and a space between two."""
    lines = []
    for item in items:
        if lines and len(lines[-1]) + len(item) + 2 <= width:
            lines[-1] += f" {item},"
        else:
            lines.append(f"{indent}{item},")
    return "\n".join(lines) + "\n"


# The module of Python that holds the classes a word is read by, and each table of it: the
# constant, the file and the constant's docstring.
PYTHON = "packages/python/secret/src/lunarlight/secret/_tables.py"
PYTHON_HEAD = '''"""The classes of characters a word is read by, each where Unicode says it holds.

The tables are the crate ``lunarlight-unicode``'s, the files of
``crates/lunarlight-unicode/data``, whose ``regenerate.py`` writes this
module from them. Never edit it: a test holds every code point of each table
to the ranges the crate writes into its ``tables.json``.
"""

from __future__ import annotations

from typing import Final

UNICODE_VERSION: Final = "{unicode}"
"""The version of Unicode the tables are."""

# The tables keep the layout they are written in, several ranges to a line.
# fmt: off
'''
PYTHON_TABLES = [
    (
        "ALPHABETIC",
        ALPHABETIC,
        '"""Where Unicode\'s Alphabetic holds, which ``char::is_alphabetic`` reads: a\n'
        "letter, a letter number, or a mark that is a part of a letter, such as the\n"
        'vowel signs of the scripts of India."""\n',
    ),
    ("LOWERCASE", LOWERCASE, '"""Where Unicode\'s Lowercase holds, which ``char::is_lowercase`` reads."""\n'),
    (
        "NUMERIC",
        NUMERIC,
        '"""Where a character is a number of any kind (``Nd``, ``Nl`` or ``No``),\nwhich ``char::is_numeric`` reads."""\n',
    ),
    (
        "WHITE_SPACE",
        WHITE_SPACE,
        '"""Where Unicode\'s White_Space holds, which ``char::is_whitespace``\nreads."""\n',
    ),
]


def python(data):
    """The module of Python, from the files of `data`."""
    tables = []
    for name, file, doc in PYTHON_TABLES:
        pairs = [f"(0x{first:X}, 0x{last:X})" for first, last in runs_of(data, file)]
        tables.append(f"{name}: Final[tuple[tuple[int, int], ...]] = (\n{filled(pairs, '    ', 99)})\n{doc}")
    return PYTHON_HEAD.format(unicode=UNICODE) + "\n".join(tables) + "# fmt: on\n"


# The file of Go that holds the same classes, and each table of it: the variable, the file and
# the comment on the variable.
GO = "packages/go/secret/tables.go"
GO_HEAD = '''// Code generated by crates/lunarlight-unicode/data/regenerate.py. DO NOT EDIT.

package secret

import "unicode"

// The tables are the crate lunarlight-unicode's, the files of
// crates/lunarlight-unicode/data, and a test holds every code point of each
// to the ranges the crate writes into its tables.json.

// unicodeVersion is the version of Unicode the tables are.
const unicodeVersion = "{unicode}"
'''
GO_TABLES = [
    ("alphabetic", ALPHABETIC, "// alphabetic is where Unicode's Alphabetic holds.\n"),
    ("lowercase", LOWERCASE, "// lowercase is where Unicode's Lowercase holds.\n"),
    ("numeric", NUMERIC, "// numeric is where a character is a number of any kind.\n"),
    ("whiteSpace", WHITE_SPACE, "// whiteSpace is where Unicode's White_Space holds.\n"),
]


def go_ranges(kind, runs):
    """`runs` as the field of a RangeTable of Go that holds ranges of `kind`, four to a line, or
    nothing where there are none."""
    if not runs:
        return ""
    lines = []
    for at in range(0, len(runs), 4):
        row = runs[at:at + 4]
        lines.append("\t\t" + " ".join(f"{{0x{first:04X}, 0x{last:04X}, 1}}," for first, last in row) + "\n")
    return f"\tR{kind}: []unicode.Range{kind}{{\n{''.join(lines)}\t}},\n"


def go(data):
    """The file of Go, from the files of `data`. A RangeTable holds the ranges below U+10000
    apart from the others, and says how many of the first end below U+0100."""
    tables = []
    for name, file, doc in GO_TABLES:
        runs = runs_of(data, file)
        if any(first <= 0xFFFF < last for first, last in runs):
            sys.exit(f"{file} holds a run from below U+10000 to beyond it, which no RangeTable of Go holds")
        small = [run for run in runs if run[1] <= 0xFFFF]
        large = [run for run in runs if run[0] > 0xFFFF]
        latin = sum(1 for _, last in small if last <= 0xFF)
        fields = f"{go_ranges(16, small)}{go_ranges(32, large)}\tLatinOffset: {latin},\n"
        tables.append(f"\n{doc}var {name} = &unicode.RangeTable{{\n{fields}}}\n")
    return GO_HEAD.format(unicode=UNICODE) + "".join(tables)


# The file of Swift that holds the same classes, and each table of it: the constant, the file and
# the comment on the constant.
SWIFT = "packages/swift/secret/Tables.swift"
SWIFT_HEAD = '''// Code generated by crates/lunarlight-unicode/data/regenerate.py. DO NOT EDIT.

// The tables are the crate lunarlight-unicode's, the files of
// crates/lunarlight-unicode/data, and a test holds every code point of each
// to the ranges the crate writes into its tables.json. Each is the first and
// the last code point of every range, one after the other: a list of numbers
// is one the compiler reads at once, where a list of ranges is not.

// swift-format-ignore-file

/// The version of Unicode the tables are.
let unicodeVersion = "{unicode}"
'''
SWIFT_TABLES = [
    ("alphabetic", ALPHABETIC, "/// Where Unicode's Alphabetic holds.\n"),
    ("lowercase", LOWERCASE, "/// Where Unicode's Lowercase holds.\n"),
    ("numeric", NUMERIC, "/// Where a character is a number of any kind.\n"),
    ("whiteSpace", WHITE_SPACE, "/// Where Unicode's White_Space holds.\n"),
]


def swift(data):
    """The file of Swift, from the files of `data`."""
    tables = []
    for name, file, doc in SWIFT_TABLES:
        pairs = [f"0x{first:04X}, 0x{last:04X}" for first, last in runs_of(data, file)]
        tables.append(f"\n{doc}let {name}: [UInt32] = [\n{filled(pairs, '    ', 99)}]\n")
    return SWIFT_HEAD.format(unicode=UNICODE) + "".join(tables)


# The class of Java that holds the same classes, each as the text of its ranges, since a method that
# fills an array of so many would be longer than Java takes.
JAVA = "packages/jvm/secret/src/main/java/io/nightworks/lunarlight/secret/UnicodeTables.java"
JAVA_HEAD = '''// Written by crates/lunarlight-unicode/data/regenerate.py, from the files beside it. Never edit
// it: a test holds every code point of each table to the ranges the crate writes into its
// tables.json.
package io.nightworks.lunarlight.secret;

/** The classes of characters a word is read by, each the ranges where Unicode says it holds. */
final class UnicodeTables {{
    /** The version of Unicode the tables are. */
    static final String VERSION = "{unicode}";
'''
JAVA_TABLES = [
    ("ALPHABETIC", ALPHABETIC, "Where Unicode's Alphabetic holds."),
    ("LOWERCASE", LOWERCASE, "Where Unicode's Lowercase holds."),
    ("NUMERIC", NUMERIC, "Where a character is a number of any kind."),
    ("WHITE_SPACE", WHITE_SPACE, "Where Unicode's White_Space holds."),
]


def java(data):
    """The class of Java, from the files of `data`."""
    tables = []
    for name, file, doc in JAVA_TABLES:
        rows = [""]
        for first, last in runs_of(data, file):
            if len(rows[-1]) > 62:
                rows.append("")
            rows[-1] += f"{first:X}-{last:X} "
        text = '"\n                    + "'.join(rows)
        tables.append(f'\n    /** {doc} */\n    static final String {name} =\n            "{text}";\n')
    return JAVA_HEAD.format(unicode=UNICODE) + "".join(tables) + "\n    private UnicodeTables() {}\n}\n"


def copies(root, data):
    """Writes each module of COPIES under `root`, from its file in `data`, and the modules of
    Python, Go, Swift and Java."""
    for copy in COPIES:
        Path(root, copy.path).write_text(module(copy, data), "utf-8")
    Path(root, PYTHON).write_text(python(data), "utf-8")
    Path(root, GO).write_text(go(data), "utf-8")
    Path(root, SWIFT).write_text(swift(data), "utf-8")
    Path(root, JAVA).write_text(java(data), "utf-8")


def tables(ucd, table, data):
    """Writes every file into `data`, from the files of `ucd` and UTS #46's `table`."""
    unicode = Characters(ucd)
    points = [point for point in range(LAST + 1) if assigned(point)]
    derived = {point: unicode.derived(point) for point in points}
    pvalid = {point for point, value in derived.items() if value == "PVALID"}
    context = {point for point, value in derived.items() if value in ("CONTEXTJ", "CONTEXTO")}
    status = mapping(table)
    taken = {point for point, (kind, _) in status.items() if kind in ("valid", "deviation")}
    # What a label may hold, under IDNA2008 or once UTS #46 has mapped it.
    held = pvalid | context | taken
    written = {
        ALPHABETIC: set_lines("alphabetic", "Alphabetic", unicode.alphabetic),
        LOWERCASE: set_lines("lowercase", "Lowercase", unicode.lowercase),
        NUMERIC: set_lines("numeric", "N", (point for point in points if unicode.category(point) in NUMBERS)),
        WHITE_SPACE: set_lines("white-space", "White_Space", unicode.white),
        "marks.txt": set_lines("marks", "mark", (point for point in points if unicode.category(point) in MARKS)),
        "word.txt": set_lines("word", "part", (point for point in points if word(unicode, point))),
        "small-letters.txt": small_lines(unicode.small),
        "graphemes.txt": grapheme_lines(unicode),
        "width.txt": width_lines(unicode.categories, unicode.breaks, unicode.widths),
        "grapheme-break-test.txt": break_test_lines(ucd),
        "idna.txt": idna_lines(unicode, points, pvalid, held),
        "uts46.txt": uts46_lines(status),
    }
    for name, lines in written.items():
        Path(data, name).write_text("\n".join(lines) + "\n", "utf-8")


def main(argv):
    if argv == ["--copies"]:
        copies(ROOT, DATA)
        return 0
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    tables(argv[0], argv[1], DATA)
    copies(ROOT, DATA)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
