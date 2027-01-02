#!/usr/bin/env python3
"""Writes the lines of locales.txt that say how a locale writes a number and a list, from the data
ICU4X compiles from CLDR, which the crate's `numbers` and `lists` features write with.

    python3 -I crates/lunarlight-messageformat/data/icu.py ~/.cargo/registry/src/index.crates.io-*/

The argument is where cargo unpacks the crates it downloads. The crates of ICU4X's data are read
at the versions Cargo.lock names, so the lines are what the crate is built with. Their CLDR is the
release on the first line of locales.txt, or this stops. regenerate.py writes the other lines, and
keeps these. README.md says what the lines hold.

A locale is found in ICU4X's data as ICU4X looks for it: the locale itself, then the one it falls
back to, and so on to `und`. The lines are written so that the first of a locale's language,
script and region, its language and script, its language and region, and its language alone that
is on a line gives the same answer, for every locale the data names and those around them.

ICU4X's data is under the Unicode License V3, which is in LICENSE.txt.
"""

import re
import struct
import sys
from itertools import product
from pathlib import Path

HERE = Path(__file__).parent
LOCK = HERE.parents[2] / "Cargo.lock"
OWN = ("digits", "number", "and", "or", "unit")
# The length of a list the crate asks for: ICU4X's default, `Wide`.
WIDE = "W"
# What separates a pattern from the condition of another pattern, and that from the other.
OR = "|"
# A region no data names, which stands for every region that has nothing of its own.
ELSEWHERE = "ZZ"


def crate(registry, name):
    """The directory of the crate `name` at the version Cargo.lock names."""
    lock = LOCK.read_text()
    found = re.search(rf'name = "{name}"\nversion = "([^"]+)"', lock)
    return registry / f"{name}-{found.group(1)}"


def literals(text):
    """The bytes of each Rust byte string, `b"…"`, in `text`, in order, with where each ends."""
    escapes = {"n": 10, "t": 9, "r": 13, "0": 0, "\\": 92, '"': 34, "'": 39}
    found = []
    at = text.find('b"')
    while at >= 0:
        bytes_, at = bytearray(), at + 2
        while text[at] != '"':
            if text[at] == "\\":
                if text[at + 1] == "x":
                    bytes_.append(int(text[at + 2 : at + 4], 16))
                    at += 4
                else:
                    bytes_.append(escapes[text[at + 1]])
                    at += 2
            else:
                bytes_ += text[at].encode()
                at += 1
        found.append((bytes(bytes_), at + 1))
        at = text.find('b"', at)
    return found


def bytes_of(text):
    """The bytes of each Rust byte string in `text`, in order."""
    return [packed for packed, _ in literals(text)]


def joined(text):
    """The first pattern ICU4X's data writes in `text`, `from_parts(…, N)`: its bytes, and the
    index where the second item goes."""
    packed, end = literals(text)[0]
    return packed, int(re.match(r" \}, (\d+)u8\)", text[end + 1 :]).group(1))


def varint(lead, rest, bits):
    """A varint of zerotrie, with `bits` bits of its lead byte for its kind, and the rest after it."""
    value = lead & (0x1F if bits == 2 else 0x0F)
    more, add = (0x20, 32) if bits == 2 else (0x10, 16)
    at = 0
    if lead & more:
        while True:
            byte = rest[at]
            at += 1
            value = (value << 7) + (byte & 0x7F) + add
            if not byte & 0x80:
                break
    return value, rest[at:]


def branched(lead, rest, branch):
    """How many branches a node of zerotrie has, and of the one at `branch` its byte and what is
    below it."""
    count, rest = varint(lead, rest, 2)
    count, width = (count & 0xFF, count >> 8) if count >= 256 else (count, 0)
    count = count or 256
    search, rest = rest[:count], rest[count:]
    start = end = 0
    for _ in range(width + 1):
        offsets, rest = rest[: count - 1], rest[count - 1 :]
        start = (start << 8) + (offsets[branch - 1] if branch else 0)
        end = (end << 8) + offsets[branch] if branch < len(offsets) else None
    return count, bytes([search[branch]]), rest[start : len(rest) if end is None else end]


def trie(store):
    """Each key of a `ZeroTrieSimpleAscii`, with its value, as zerotrie's iterator walks them."""
    found = {}
    stack = [(store, b"", 0)]
    while stack:
        rest, key, branch = stack.pop()
        while rest:
            node, lead, rest = rest, rest[0], rest[1:]
            kind = lead & 0xE0
            if lead < 0x80:
                key += bytes([lead])
            elif kind == 0x80:
                value, rest = varint(lead, rest, 3)
                found[key.decode()] = value
            elif kind == 0xA0:
                length, rest = varint(lead, rest, 3)
                key, rest = key + rest[:length], rest[length:]
            else:
                count, byte, rest = branched(lead, rest, branch)
                if branch + 1 < count:
                    stack.append((node, key, branch + 1))
                key, branch = key + byte, 0
    return found


def baked(path):
    """The keys of a marker's baked data, each with the index of its value, and the source of the
    values."""
    text = path.read_text()
    values = text[text.index("const VALUES") :]
    return trie(bytes_of(text[text.index("ZeroTrieSimpleAscii {") :])[0]), values


def split_key(key):
    """A key of baked data: its locale, and the attributes after it."""
    locale, _, attributes = key.partition("\x1e")
    return locale, attributes


def strings(packed, count):
    """The `count` strings of a multi-field value of zerovec: the end of each but the last, one
    byte each, then their bytes."""
    ends = list(packed[: count - 1])
    body = packed[count - 1 :]
    assert len(body) < 256 and ends == sorted(ends), packed
    starts = [0, *ends]
    return [body[a:b].decode() for a, b in zip(starts, [*ends, len(body)])]


def symbols(registry):
    """How each locale of the data writes a number: its symbols and the sizes of its groups."""
    keys, source = baked(crate(registry, "icu_decimal_data") / "data/decimal_symbols_v1.rs.data")
    values = []
    for entry in source.split("icu::decimal::provider::DecimalSymbols {")[1:]:
        packed = bytes_of(entry)[0]
        sizes = re.search(r"primary: (\d+)u8, secondary: (\d+)u8, min_grouping: (\d+)u8", entry)
        # A size of 0 is a rule of ICU4X (no groups, or the primary size again) that no locale has,
        # and that the TS package does not write.
        assert "0" not in sizes.groups()[:2], entry
        minus, minus_after, plus, plus_after, decimal, group, system = strings(packed, 7)
        values.append((system, decimal, group, ",".join(sizes.groups()), minus, minus_after, plus, plus_after))
    return {key: values[index] for key, index in keys.items()}


def digits(registry):
    """The digits of each numbering system, from 0 to 9."""
    keys, source = baked(crate(registry, "icu_decimal_data") / "data/decimal_digits_v1.rs.data")
    values = ["".join(found) for found in re.findall(r"\[" + ", ".join(["'(.)'"] * 10) + r"\]", source)]
    found = {}
    for key, index in keys.items():
        locale, system = split_key(key)
        assert locale == "und" and len(values[index]) == 10, key
        found[system] = values[index]
    return found


def joiner(packed, index):
    """A pattern of ICU4X that joins two items, written as CLDR writes it. Its index is where the
    second goes, in bytes: nothing goes before the first, as ICU4X's data never has anything there."""
    written = packed.decode()
    between = packed[:index].decode()
    return "{0}" + between + "{1}" + written[len(between) :]


class Dfa:
    """A sparse DFA of regex-automata, as ICU4X's data holds a condition of a list's pattern. It
    answers whether the start of a text matches, as ICU4X asks it."""

    def __init__(self, data):
        at = data.index(0) + 1
        at += -at % 4
        read = lambda: struct.unpack_from("<I", data, self.at)[0]  # noqa: E731
        self.at = at
        words = []
        for _ in range(6):
            words.append(read())
            self.at += 4
        assert words[:2] == [0xFEFF, 2], words
        self.classes = data[self.at : self.at + 256]
        self.at += 256
        length = read()
        self.at += 4
        self.sparse = data[self.at : self.at + length]
        self.at += length + 4 + 256
        stride, patterns = read(), struct.unpack_from("<I", data, self.at + 4)[0]
        assert stride == 6, stride
        self.at += 16
        starts = 2 * stride + (0 if patterns == 0xFFFFFFFF else stride * patterns)
        table = struct.unpack_from(f"<{starts}I", data, self.at)
        self.at += 4 * starts
        # The anchored start at the start of the text.
        self.start = table[stride + 2]
        special = struct.unpack_from("<8I", data, self.at)
        self.matches_from, self.matches_to = special[2], special[3]

    def next(self, state, unit, end=False):
        count = struct.unpack_from("<H", self.sparse, state)[0] & 0x7FFF
        ranges = self.sparse[state + 2 : state + 2 + 2 * count]
        targets = struct.unpack_from(f"<{count}I", self.sparse, state + 2 + 2 * count)
        if end:
            return targets[count - 1]
        for at in range(count - 1):
            if ranges[2 * at] <= unit <= ranges[2 * at + 1]:
                return targets[at]
        return 0

    def matched(self, state):
        return self.matches_from <= state <= self.matches_to

    def matches(self, text):
        state = self.start
        for byte in text.encode():
            state = self.next(state, self.classes[byte])
            if self.matched(state) or state == 0:
                return self.matched(state)
        return self.matched(self.next(state, 0, end=True))


# The conditions ICU4X's lists have, each by the name a line writes it with, as a regular
# expression that matches the start of the item it is about. The TS package has the same.
CONDITIONS = {
    # Spanish writes `e` for `y` before the sound of i: `i` or `hi`, not `hia` or `hie`.
    "i": re.compile(r"[Ii]|[Hh][Ii](?![AEae])"),
    # And `u` for `o` before the sound of o: `o`, `ho`, `8`, and 11 alone, as in 11 or 11.000.
    "o": re.compile(r"o|ho|8|11(?:\.?\d{3})*(?:,\d*)?(?![.,\d])", re.ASCII | re.IGNORECASE),
    # Hebrew writes a hyphen after its `and` before what is not a Hebrew letter or mark.
    "not-hebrew": re.compile(
        "[^\u0591-\u05c9\u05d0-\u05ea\u05ef-\u05f4\ufb1d-\ufb36\ufb38-\ufb3c\ufb3e\ufb40\ufb41"
        "\ufb43\ufb44\ufb46-\ufb4f]"
    ),
}


def samples():
    """Texts a condition is tried on: every short one of the letters the conditions look at, and
    the first character of every plane's worth of code points."""
    letters = list("oOhHiIaeAE8105.,") + [" ", "\u00a0", "\u0660", "x", "\u00e9", "\u05d0"]
    for length in range(5):
        yield from ("".join(text) for text in product(letters, repeat=length))
    for point in range(0x10000):
        if not 0xD800 <= point <= 0xDFFF:
            yield chr(point)
    yield from ("11.000.000", "11 000", "11,5", "hielo", "hierro", "Isabel", "\U0001f600")


SAMPLES = list(samples())


def condition(data):
    """The name of the condition ICU4X's DFA is, which answers as it does for every sample."""
    dfa = Dfa(data)
    answers = [dfa.matches(text) for text in SAMPLES]
    names = [
        name
        for name, pattern in CONDITIONS.items()
        if answers == [bool(pattern.match(text)) for text in SAMPLES]
    ]
    assert len(names) == 1, names
    return names[0]


def conditional(entry, name, dfas):
    """A pattern that can depend on what follows it: the pattern, and where another goes before
    some items, the condition and that pattern, with `|` between them. Nothing where there is none."""
    found = re.search(
        name + r": (?:Some\()?icu::list::provider::ConditionalListJoinerPattern \{ default: ",
        entry,
    )
    if found is None:
        return None
    rest = entry[found.end() :]
    written = joiner(*joined(rest))
    special = rest[rest.index("special_case: ") :]
    if special.startswith("special_case: Some"):
        data = bytes_of(special)[0]
        if data not in dfas:
            dfas[data] = condition(data)
        written += OR + dfas[data] + OR + joiner(*joined(special[special.index("pattern: ") :]))
    return written


def lists(registry, kind, dfas):
    """How each locale of the data writes a list of this kind: the patterns of its start, its
    middle, its end and a pair, each as CLDR writes it."""
    keys, source = baked(crate(registry, "icu_list_data") / f"data/list_{kind}_v1.rs.data")
    values = []
    for entry in source.split("icu::list::provider::ListFormatterPatterns {")[1:]:
        middle = bytes_of(entry[entry.index("middle:") :])[0].decode()
        end = conditional(entry, "end", dfas)
        pair = conditional(entry, "pair", dfas) or end
        values.append((joiner(*joined(entry)), "{0}" + middle + "{1}", end, pair))
    found = {}
    for key, index in keys.items():
        locale, length = split_key(key)
        if length == WIDE:
            found[locale] = values[index]
    return found


class Fallback:
    """How ICU4X falls back from a locale for data that is chosen by language first."""

    def __init__(self, registry):
        directory = crate(registry, "icu_locale_fallback_data") / "data"
        text = (directory / "locale_likely_subtags_language_v1.rs.data").read_text()
        text = text[text.index("pub const SINGLETON") :]
        _, _, region_keys, region_values, language_keys, language_values = bytes_of(text)[:6]
        self.region_script = {
            (tiny(region_keys[at : at + 3]), tiny(region_keys[at + 3 : at + 6])): tiny(
                region_values[at // 6 * 4 : at // 6 * 4 + 4]
            )
            for at in range(0, len(region_keys), 6)
        }
        self.language_script = {
            tiny(language_keys[at : at + 3]): tiny(language_values[at // 3 * 7 : at // 3 * 7 + 4])
            for at in range(0, len(language_keys), 3)
        }
        text = (directory / "locale_parents_v1.rs.data").read_text()
        text = text[text.index("pub const SINGLETON") :]
        keys, values = bytes_of(text)[:2]
        (count,) = struct.unpack_from("<H", keys, 0)
        ends = list(struct.unpack_from(f"<{count - 1}H", keys, 2))
        body = keys[2 + 2 * (count - 1) :]
        names = [body[a:b].decode() for a, b in zip([0, *ends], [*ends, len(body)])]
        self.parents = {}
        for at, name in enumerate(names):
            value = values[12 * at : 12 * at + 12]
            script = tiny(value[4:8]) if value[3] else None
            region = tiny(value[9:12]) if value[8] else None
            self.parents[name] = (tiny(value[:3]), script, region)

    def usual(self, language, region):
        """The script a language is written in, in the region where that has one of its own."""
        found = self.region_script.get((language, region)) if region else None
        return found or self.language_script.get(language)

    def chain(self, language, script, region):
        """The locales ICU4X looks for after the locale itself, from `normalize` and `step` of
        icu_locale_fallback, with priority to the language."""
        default = self.usual(language, region) if script or region else None
        if script == default:
            script = None
        most = script or default
        locale = (language, script, region)
        while True:
            yield locale
            if locale == ("und", None, None):
                return
            language, _, region = locale
            locale = self.parents.get(written(*locale))
            if locale is None and region is not None:
                locale = (language, most if self.language_script.get(language) != most else None, None)
            locale = locale or ("und", None, None)


def tiny(packed):
    """A `TinyAsciiStr`, whose unused bytes are zeros."""
    return packed.rstrip(b"\0").decode()


def parsed(tag):
    """A tag of ICU4X's data: its language, and its script and region where it has them."""
    language, *rest = tag.split("-")
    script = next((part for part in rest if len(part) == 4), None)
    region = next((part for part in rest if len(part) != 4), None)
    return language, script, region


def written(language, script=None, region=None):
    return "-".join(part for part in (language, script, region) if part)


def answer(data, fallback, locale):
    """What ICU4X finds for a locale in `data`: the locale itself, then each it falls back to."""
    found = data.get(written(*locale))
    if found is not None:
        return found
    return next((data[key] for key in (written(*at) for at in fallback.chain(*locale)) if key in data), None)


def candidates(language, script, region):
    """What the TS package looks for a locale as, in order: its language with its script and its
    region, with its script, with its region, and alone; then `und`."""
    script, region = (part.lower() if part else None for part in (script, region))
    found = []
    if script and region:
        found.append(f"{language}-{script}-{region}")
    if script:
        found.append(f"{language}-{script}")
    if region:
        found.append(f"{language}-{region}")
    return [*found, language, "und"]


def looked_up(lines, locale):
    return next((lines[tag] for tag in candidates(*locale) if tag in lines), None)


def locales(data, fallback):
    """Every locale whose answer could differ from what is on a line before it: each language of
    the data with each script and region the data, its parents and its likely subtags name of it,
    and a region none names. Fewer subtags first."""
    scripts, regions = {}, {}

    def named(language, script=None, region=None):
        scripts.setdefault(language, {None}).add(script)
        regions.setdefault(language, {None, ELSEWHERE}).add(region)

    for key in data:
        named(*parsed(key))
    for name, parent in fallback.parents.items():
        named(*parsed(name))
        named(*parent)
    for (language, region), script in fallback.region_script.items():
        named(language, script, region)
    for language, script in fallback.language_script.items():
        if language in scripts:
            named(language, script)
    found = [
        (language, script, region)
        for language in scripts
        for script in scripts[language]
        for region in regions[language]
    ]
    return sorted(found, key=lambda locale: sum(part is not None for part in locale))


def chosen(data, fallback):
    """The lines that answer every locale as ICU4X does: a tag, in lower case, and its answer."""
    lines = {"und": data["und"]}
    every = locales(data, fallback)
    for locale in every:
        wanted, found = answer(data, fallback, locale), looked_up(lines, locale)
        if wanted != found:
            lines[candidates(*locale)[0]] = wanted
    for locale in every:
        assert answer(data, fallback, locale) == looked_up(lines, locale), locale
    return lines


def grouped(kind, lines, suffix=""):
    """A line for each answer, with the tags that have it, as other kinds are written."""
    tags = {}
    for tag, value in lines.items():
        tags.setdefault(value, []).append(tag + suffix)
    written_lines = []
    for value, names in tags.items():
        assert not any(";" in field or "\n" in field for field in value or ()), value
        written_lines.append(";".join([kind, " ".join(sorted(names)), *(value or ())]))
    # In the order of their tags, so that the file is the same however often it is written.
    return sorted(written_lines)


def main():
    registry = Path(sys.argv[1])
    text = (HERE / "locales.txt").read_text()
    data = crate(registry, "icu_decimal_data")
    release = re.search(r'\[package.metadata.sources.cldr\]\ntagged = "(\d+)', (data / "Cargo.toml").read_text())
    assert text.startswith(f"cldr;{release.group(1)}\n"), "ICU4X's data is of another release of CLDR"
    fallback = Fallback(registry)
    found = [f"digits;{system};{written_digits}" for system, written_digits in sorted(digits(registry).items())]
    numbers = symbols(registry)
    plain = {split_key(key)[0]: value for key, value in numbers.items() if not split_key(key)[1]}
    found += grouped("number", chosen(plain, fallback))
    for system in sorted({split_key(key)[1] for key in numbers} - {""}):
        asked = {split_key(key)[0]: value for key, value in numbers.items() if split_key(key)[1] == system}
        asked.setdefault("und", None)
        # A locale on no line of the system is answered as `und` is, which has none: where one
        # has none and the line before it has, a line with its tags alone says so.
        lines = {tag: value for tag, value in chosen(asked, fallback).items() if tag != "und"}
        found += grouped("number", lines, f"-u-nu-{system}")
    dfas = {}
    for kind in ("and", "or", "unit"):
        found += grouped(kind, chosen(lists(registry, kind, dfas), fallback))
    kept = [line for line in text.splitlines() if line.split(";")[0] not in OWN]
    (HERE / "locales.txt").write_text("\n".join([*kept, *found]) + "\n")


if __name__ == "__main__":
    main()
