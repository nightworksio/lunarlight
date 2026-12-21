#!/usr/bin/env python3
"""Writes idna.txt and uts46.txt beside it: what IDNA asks of each character of a label.

    python3 -I crates/lunarlight-idna/data/regenerate.py <ucd>

A host name in another script is valid where each of its labels is a U-label (RFC 5890, section
2.3.2.1): every character PVALID, or CONTEXTJ or CONTEXTO with its rule met (RFC 5892), the label
in Normalization Form C, and, in a name with a right-to-left label, each label held to the Bidi
rule (RFC 5893). UTS #46 maps a name before it checks it, and takes a few more characters than
IDNA2008 does. Each of those asks a property of Unicode's of a character, and this writes the
ones the checks read, for the characters a label may hold under either, every one of them at
Unicode 17.0.0:

- Python's `unicodedata`, which Python 3.15 holds at 17.0.0: the general category, the
  bidirectional class, the canonical combining class, the decomposition, NFKC and case folding;
- `ArabicShaping.txt` of the Unicode Character Database, in the directory `<ucd>`: the joining
  type, which Python does not have;
- `Scripts.txt` of the same: the script, which Python does not have either;
- `IdnaMappingTable.txt` of UTS #46, in the same directory: what the mapping does to each
  character, and which it takes.

The first two are at https://www.unicode.org/Public/17.0.0/ucd/, the third at
https://www.unicode.org/Public/17.0.0/idna/. This refuses a Python or a file of another version,
so that the tables are never of two. For a newer Unicode, change UNICODE, run this with a Python
of that version and that version's three files, and run the vectors. README.md says what the
lines hold.
"""

import sys
import unicodedata
from pathlib import Path

LAST = 0x10FFFF

# The version of Unicode every property is read at.
UNICODE = "17.0.0"

# RFC 5892, section 2.6: the characters whose property is set by hand.
EXCEPTIONS_PVALID = {0x00DF, 0x03C2, 0x06FD, 0x06FE, 0x0F0B, 0x3007}
EXCEPTIONS_CONTEXTO = {0x00B7, 0x0375, 0x05F3, 0x05F4, 0x30FB, *range(0x0660, 0x066A), *range(0x06F0, 0x06FA)}
EXCEPTIONS_DISALLOWED = {0x0640, 0x07FA, 0x302E, 0x302F, *range(0x3031, 0x3036), 0x303B}
JOIN_CONTROLS = {0x200C, 0x200D}
# Section 2.5, LDH: the hyphen, the digits and the small letters of ASCII.
LDH = {0x2D, *range(0x30, 0x3A), *range(0x61, 0x7B)}

# PropList.txt's White_Space, which no version of Unicode since 4.1 has changed.
WHITE_SPACE = {*range(0x09, 0x0E), 0x20, 0x85, 0xA0, 0x1680, *range(0x2000, 0x200B), 0x2028, 0x2029, 0x202F, 0x205F, 0x3000}
# Noncharacter_Code_Point: 32 in the Arabic Presentation Forms-A block, and the last two of each plane.
NONCHARACTERS = {*range(0xFDD0, 0xFDF0), *(plane * 0x10000 + last for plane in range(17) for last in (0xFFFE, 0xFFFF))}
# PropList.txt's Other_Default_Ignorable_Code_Point and Variation_Selector, from which
# DerivedCoreProperties.txt makes Default_Ignorable_Code_Point with the format characters, less the
# white space, the interlinear annotation characters, the Egyptian format controls and the
# prepended concatenation marks.
OTHER_IGNORABLE = {0x034F, 0x115F, 0x1160, 0x17B4, 0x17B5, 0x2065, 0x3164, 0xFFA0, *range(0xFFF0, 0xFFF9), 0xE0000, *range(0xE0002, 0xE0020), *range(0xE0080, 0xE0100), *range(0xE01F0, 0xE1000)}
VARIATION_SELECTORS = {*range(0x180B, 0x180E), 0x180F, *range(0xFE00, 0xFE10), *range(0xE0100, 0xE01F0)}
NOT_IGNORABLE = {*range(0xFFF9, 0xFFFC), *range(0x13430, 0x13441)}
PREPENDED = {*range(0x0600, 0x0606), 0x06DD, 0x070F, 0x0890, 0x0891, 0x08E2, 0x110BD, 0x110CD}
# Section 2.4, IgnorableBlocks: Combining Diacritical Marks for Symbols, Musical Symbols and Ancient
# Greek Musical Notation.
IGNORABLE_BLOCKS = [(0x20D0, 0x20FF), (0x1D100, 0x1D1FF), (0x1D200, 0x1D24F)]
# Section 2.9, OldHangulJamo: the conjoining jamo, of Hangul_Syllable_Type L, V or T.
OLD_HANGUL_JAMO = [(0x1100, 0x11FF), (0xA960, 0xA97F), (0xD7B0, 0xD7FF)]
# Section 2.1, LetterDigits.
LETTER_DIGITS = {"Ll", "Lu", "Lo", "Nd", "Lm", "Mn", "Mc"}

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


def character(point):
    return chr(point)


def assigned(point):
    return 0xD800 > point or point > 0xDFFF


def ignorable(point, category):
    return (
        point in OTHER_IGNORABLE or category == "Cf" or point in VARIATION_SELECTORS
    ) and point not in WHITE_SPACE and point not in NOT_IGNORABLE and point not in PREPENDED


def within(point, blocks):
    return any(first <= point <= last for first, last in blocks)


def unstable(point):
    """Section 2.2: whether NFKC, case folding and NFKC again change it."""
    text = character(point)
    nfkc = unicodedata.normalize("NFKC", text)
    return unicodedata.normalize("NFKC", nfkc.casefold()) != text


def derived(point):
    """RFC 5892, section 3: PVALID, CONTEXTJ, CONTEXTO or anything else."""
    if point in EXCEPTIONS_PVALID:
        return "PVALID"
    if point in EXCEPTIONS_CONTEXTO:
        return "CONTEXTO"
    if point in EXCEPTIONS_DISALLOWED:
        return "DISALLOWED"
    category = unicodedata.category(character(point))
    if category == "Cn" and point not in NONCHARACTERS:
        return "UNASSIGNED"
    if point in LDH:
        return "PVALID"
    if point in JOIN_CONTROLS:
        return "CONTEXTJ"
    if unstable(point):
        return "DISALLOWED"
    if ignorable(point, category) or point in WHITE_SPACE or point in NONCHARACTERS:
        return "DISALLOWED"
    if within(point, IGNORABLE_BLOCKS) or within(point, OLD_HANGUL_JAMO):
        return "DISALLOWED"
    if category in LETTER_DIGITS:
        return "PVALID"
    return "DISALLOWED"


def ranges(points):
    """`points` as runs, each `first-last` in hexadecimal, or `first` alone."""
    runs = []
    for point in sorted(points):
        if runs and runs[-1][1] == point - 1:
            runs[-1][1] = point
        else:
            runs.append([point, point])
    return " ".join(f"{first:x}" if first == last else f"{first:x}-{last:x}" for first, last in runs)


def lines_of(ucd, name):
    """The lines of `name` in `ucd`, once its first line names UNICODE."""
    lines = Path(ucd, name).read_text("utf-8").splitlines()
    if not lines or lines[0] != f"# {name.removesuffix('.txt')}-{UNICODE}.txt":
        sys.exit(f"{name} is not of Unicode {UNICODE}")
    return lines


def fields_of(lines):
    """Each line of data of `lines` as its fields, its comment left out."""
    data = (line.partition("#")[0].strip() for line in lines)
    return [[field.strip() for field in line.split(";")] for line in data if line]


def read(ucd, name):
    return fields_of(lines_of(ucd, name))


def points_of(written):
    """The code points of `first..last` or of one alone."""
    first, _, last = written.partition("..")
    return range(int(first, 16), int(last or first, 16) + 1)


def mapping(ucd):
    """What IdnaMappingTable.txt says of each character: its status and what it is mapped to.

    The file names its version on a line of its own, `# Version: 17.0.0`, not on its first.
    """
    lines = Path(ucd, "IdnaMappingTable.txt").read_text("utf-8").splitlines()
    if f"# Version: {UNICODE}" not in lines:
        sys.exit(f"IdnaMappingTable.txt is not of Unicode {UNICODE}")
    status = {}
    for fields in fields_of(lines):
        kind = fields[1]
        if kind not in STATUSES:
            sys.exit(f"IdnaMappingTable.txt has a status this does not know: {kind}")
        target = tuple(int(part, 16) for part in fields[2].split()) if len(fields) > 2 else ()
        for point in points_of(fields[0]):
            status[point] = (kind, target)
    return status


def joining(ucd, points):
    """The characters of each of JOINING, as ArabicShaping.txt gives them.

    A character it does not list is of type T where its general category is Mn, Me or Cf, and of
    type U, which joins nothing, where it is anything else.
    """
    listed = {int(fields[0], 16): fields[2] for fields in read(ucd, "ArabicShaping.txt")}
    found = {name: set() for name in JOINING}
    for point in points:
        kind = listed.get(point, "T" if unicodedata.category(character(point)) in ("Mn", "Me", "Cf") else "U")
        if kind in found:
            found[kind].add(point)
    return found


def scripts(ucd):
    """The characters of each of SCRIPTS, as Scripts.txt gives them, each `first..last` or one."""
    found = {name: set() for name in SCRIPTS}
    for written, script in read(ucd, "Scripts.txt"):
        if script in found:
            found[script].update(points_of(written))
    return found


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


def compositions_of(points, held):
    """Every canonical composition whose composite a label may hold, or whose two parts it may:
    each composite of two characters that NFC writes again as itself, as `(first, second, composite)`."""
    found = []
    for point in points:
        decomposition = unicodedata.decomposition(character(point))
        if not decomposition or decomposition.startswith("<"):
            continue
        parts = [int(part, 16) for part in decomposition.split()]
        if len(parts) != 2 or unicodedata.normalize("NFC", character(parts[0]) + character(parts[1])) != character(point):
            continue
        if point in held or (parts[0] in held and parts[1] in held):
            found.append((parts[0], parts[1], point))
    return found


def bidi_lines(held):
    """A line for each class of BIDI, but one no character a label may hold is of."""
    others = {unicodedata.bidirectional(character(point)) for point in held} - set(BIDI) - {"L"}
    if others:
        sys.exit(f"a label may hold a character of the bidirectional class {sorted(others)}")
    lines = []
    for name in BIDI:
        found = ranges(point for point in held if unicodedata.bidirectional(character(point)) == name)
        if found:
            lines.append(f"bidi {name} {found}")
    return lines


def class_lines(points):
    """A line for each canonical combining class but 0, with the characters of `points` of it."""
    classes = {}
    for point in points:
        combining = unicodedata.combining(character(point))
        if combining:
            classes.setdefault(combining, set()).add(point)
    return [f"ccc {combining} {ranges(classes[combining])}" for combining in sorted(classes)]


def idna_lines(ucd, points, pvalid, held):
    """The lines of idna.txt."""
    compositions = compositions_of(points, held)
    composed = {point for triple in compositions for point in triple}
    joinings = joining(ucd, held)
    written = scripts(ucd)
    lines = [f"idna unicode {UNICODE}", f"pvalid {ranges(pvalid)}"]
    lines.append(f"mark {ranges(point for point in held if unicodedata.category(character(point)).startswith('M'))}")
    lines += bidi_lines(held)
    lines += [f"joining {name} {ranges(joinings[name])}" for name in JOINING]
    lines += [f"script {name} {ranges(written[name] & held)}" for name in SCRIPTS]
    lines += class_lines(held | composed)
    ordered = sorted(compositions, key=lambda triple: triple[2])
    lines.append("compose " + " ".join(f"{first:x}+{second:x}={composite:x}" for first, second, composite in ordered))
    return lines


def uts46_lines(status):
    """The lines of uts46.txt."""
    return [
        f"uts46 unicode {UNICODE}",
        f"valid {ranges(point for point, (kind, _) in status.items() if kind == 'valid')}",
        f"ignored {ranges(point for point, (kind, _) in status.items() if kind == 'ignored')}",
        f"deviation {mapped_words(status, 'deviation')}",
        f"mapped {mapped_words(status, 'mapped')}",
    ]


def main():
    if unicodedata.unidata_version != UNICODE:
        sys.exit(f"this Python's unicodedata is of Unicode {unicodedata.unidata_version}, not {UNICODE}")
    ucd = sys.argv[1]
    points = [point for point in range(LAST + 1) if assigned(point)]
    properties = {point: derived(point) for point in points}
    pvalid = {point for point, value in properties.items() if value == "PVALID"}
    context = {point for point, value in properties.items() if value in ("CONTEXTJ", "CONTEXTO")}
    status = mapping(ucd)
    taken = {point for point, (kind, _) in status.items() if kind in ("valid", "deviation")}
    # What a label may hold, under IDNA2008 or once UTS #46 has mapped it.
    held = pvalid | context | taken
    Path(__file__).with_name("idna.txt").write_text("\n".join(idna_lines(ucd, points, pvalid, held)) + "\n", "utf-8")
    Path(__file__).with_name("uts46.txt").write_text("\n".join(uts46_lines(status)) + "\n", "utf-8")


main()
