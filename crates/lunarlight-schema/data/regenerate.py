#!/usr/bin/env python3
"""Writes idna.txt beside it: what IDNA2008 asks of each character of a label.

    python3 -I crates/lunarlight-schema/data/regenerate.py

A host name in another script is valid where each of its labels is a U-label (RFC 5890, section
2.3.2.1): every character PVALID, or CONTEXTJ or CONTEXTO with its rule met (RFC 5892), the label
in Normalization Form C, and, in a name with a right-to-left label, each label held to the Bidi
rule (RFC 5893). Each of those asks a property of Unicode's of a character, and this writes the
ones the checks read, for the characters a U-label may hold, from the tables this machine has:

- Python's `unicodedata`: the general category, the bidirectional class, the canonical combining
  class, the decomposition, NFKC and case folding;
- Perl's `Unicode::UCD`: the joining type, which Python does not have;
- Node's regular expressions: the script, which neither does.

The first line names the version of Unicode each was read at. A newer Python, Perl or Node is a
newer table: run this again and the vectors. README.md says what the lines hold.
"""

import json
import subprocess
import sys
import unicodedata
from pathlib import Path

LAST = 0x10FFFF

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

# The classes of RFC 5893's Bidi rule a U-label may hold besides L, which is every other one's.
BIDI = ["R", "AL", "AN", "EN", "ES", "CS", "ET", "ON", "BN", "NSM"]
# The joining types the rule of ZERO WIDTH NON-JOINER reads (RFC 5892, appendix A.1), by Perl's
# names of them.
JOINING = {"D": "Dual_Joining", "L": "Left_Joining", "R": "Right_Joining", "T": "Transparent"}
# The scripts the rules of appendix A.4, A.5, A.6 and A.7 read.
SCRIPTS = ["Greek", "Hebrew", "Hiragana", "Katakana", "Han"]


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


def perl_joining(name):
    """The code points of a joining type, as Perl's Unicode::UCD lists them."""
    script = f'use Unicode::UCD qw(prop_invlist); print join(" ", prop_invlist("Joining_Type={name}"));'
    bounds = [int(bound) for bound in subprocess.run(["perl", "-e", script], capture_output=True, text=True, check=True).stdout.split()]
    if len(bounds) % 2:
        bounds.append(LAST + 1)
    return {point for start, end in zip(bounds[::2], bounds[1::2]) for point in range(start, end)}


def node_scripts():
    """The code points of each of SCRIPTS, as Node's regular expressions read Script."""
    script = (
        "const names = JSON.parse(process.argv[1]); const out = {};"
        "for (const name of names) { const test = new RegExp(`^\\\\p{Script=${name}}$`, 'u'); const points = [];"
        "for (let point = 0; point <= 0x10ffff; point++) { if (point >= 0xd800 && point <= 0xdfff) continue;"
        " if (test.test(String.fromCodePoint(point))) points.push(point); } out[name] = points; }"
        "process.stdout.write(JSON.stringify({ unicode: process.versions.unicode, scripts: out }));"
    )
    answer = json.loads(subprocess.run(["node", "-e", script, json.dumps(SCRIPTS)], capture_output=True, text=True, check=True).stdout)
    return answer["unicode"], {name: set(points) for name, points in answer["scripts"].items()}


def perl_unicode():
    script = "use Unicode::UCD; print Unicode::UCD::UnicodeVersion();"
    return subprocess.run(["perl", "-e", script], capture_output=True, text=True, check=True).stdout.strip()


def main():
    points = [point for point in range(LAST + 1) if assigned(point)]
    properties = {point: derived(point) for point in points}
    pvalid = {point for point, value in properties.items() if value == "PVALID"}
    context = {point for point, value in properties.items() if value in ("CONTEXTJ", "CONTEXTO")}
    held = pvalid | context

    # Every canonical composition whose composite a U-label may hold, or whose two parts it may:
    # each composite of two characters that NFC writes again as itself.
    compositions = []
    for point in points:
        decomposition = unicodedata.decomposition(character(point))
        if not decomposition or decomposition.startswith("<"):
            continue
        parts = [int(part, 16) for part in decomposition.split()]
        if len(parts) != 2 or unicodedata.normalize("NFC", character(parts[0]) + character(parts[1])) != character(point):
            continue
        if point in held or (parts[0] in held and parts[1] in held):
            compositions.append((parts[0], parts[1], point))
    composed = {point for triple in compositions for point in triple}

    lines = []
    joining_version = perl_unicode()
    scripts_version, scripts = node_scripts()
    lines.append(f"idna unicode {unicodedata.unidata_version} joining {joining_version} scripts {scripts_version}")
    lines.append(f"pvalid {ranges(pvalid)}")
    lines.append(f"mark {ranges(point for point in held if unicodedata.category(character(point)).startswith('M'))}")
    for name in BIDI:
        lines.append(f"bidi {name} {ranges(point for point in held if unicodedata.bidirectional(character(point)) == name)}")
    others = {unicodedata.bidirectional(character(point)) for point in held} - set(BIDI) - {"L"}
    if others:
        sys.exit(f"a U-label may hold a character of the bidirectional class {sorted(others)}")
    for name, perl in JOINING.items():
        lines.append(f"joining {name} {ranges(perl_joining(perl) & held)}")
    for name in SCRIPTS:
        lines.append(f"script {name} {ranges(scripts[name] & held)}")
    classes = {}
    for point in held | composed:
        combining = unicodedata.combining(character(point))
        if combining:
            classes.setdefault(combining, set()).add(point)
    for combining in sorted(classes):
        lines.append(f"ccc {combining} {ranges(classes[combining])}")
    lines.append("compose " + " ".join(f"{first:x}+{second:x}={composite:x}" for first, second, composite in sorted(compositions, key=lambda triple: triple[2])))
    Path(__file__).with_name("idna.txt").write_text("\n".join(lines) + "\n", "utf-8")


main()
