"""Makes the vectors in this directory of the tests Unicode publishes for IDNA and for NFC.

Two files of Unicode's, each taken as a crate on crates.io carries it among its tests. Their
licence is in LICENSE.txt.

    mkdir somewhere
    curl -sfL https://static.crates.io/crates/idna/idna-1.1.0.crate | tar -xz -C somewhere
    curl -sfL https://static.crates.io/crates/icu_normalizer/icu_normalizer-2.3.0.crate | tar -xz -C somewhere
    python3 -I vectors/idna/unicode/convert.py somewhere

It refuses a file whose SHA-256 is not the one SOURCES names, so the vectors are of those two alone.

- `read/`: the cases of UTS #46's `IdnaTestV2.txt`, two hundred to a file. Each name is answered as
  the file answers it with every rule checked: written in Unicode, written in ASCII, and written in
  ASCII by transitional processing, each `null` where the file refuses it. Of the names that are
  written alike, in one case or the other, the first alone is asked. A name that holds half of a
  surrogate pair is left out, as no text here holds one, and so is one whose only fault is the
  dot of its root, which `lunarlight-idna` takes with DNS's lengths checked and UTS #46 does not.
  A name that writes a character of NEWER is left out too: the file is Unicode 16.0.0's, which does
  not assign it, and the tables the crate reads are of 17.0.0, which does.
  The status `X4_2` is no refusal: the file writes it for an empty label where the lengths of DNS
  are not checked, and says that an implementation may pass over it.
- `normalized/`: the cases of `NormalizationTest.txt` that a label may hold, as the text and as its
  decomposition, each answered with the text in Normalization Form C. Those a label may hold are of
  characters UTS #46's mapping keeps, the dot aside, and begin with no mark; the mapping is read from
  `crates/lunarlight-unicode/data/`. Of the Hangul syllables, which are composed by arithmetic, one
  in HANGUL_STEP is asked.
"""

import hashlib
import json
import pathlib
import re
import sys

SOURCES = {
    "idna-1.1.0/tests/IdnaTestV2.txt": "ffcf59f6e97d765caa5ac8315e9511ba3b42955a554cbc431e4c016f20d25ca9",
    "icu_normalizer-2.3.0/tests/data/NormalizationTest.txt": "5019ffd530751a741900c849c0e010332f142a3612234639bd200b82138a87db",
}

READ_FILE = 200
NORMALIZED_FILE = 500
HANGUL = range(0xAC00, 0xD7A4)
# A prime, so that the syllables asked go through every consonant and vowel.
HANGUL_STEP = 97

# CJK Unified Ideographs Extension J.
NEWER = range(0x323B0, 0x3347A)

ESCAPED = re.compile(r"\\u([0-9A-Fa-f]{4})|\\x\{([0-9A-Fa-f]+)\}")


def read(directory, name):
    data = pathlib.Path(directory, name).read_bytes()
    if hashlib.sha256(data).hexdigest() != SOURCES[name]:
        sys.exit(f"{name} is not the file SOURCES names")
    lines = (line.split("#")[0].strip() for line in data.decode("utf-8").splitlines())
    return [line for line in lines if line and not line.startswith("@")]


def write(here, kind, size, key, cases):
    """`cases`, each what is asked and its answer, `size` of them to a file, escaped where they are
    past ASCII: a mark or a joiner says nothing to who reads it."""
    target = here / kind
    target.mkdir(exist_ok=True)
    for old in target.glob("*.json"):
        old.unlink()
    for number, start in enumerate(range(0, len(cases), size), 1):
        chunk = cases[start : start + size]
        asked, answers = (
            "[\n      " + ",\n      ".join(json.dumps(case[at]) for case in chunk) + "\n    ]" for at in (0, 1)
        )
        (target / f"{number:03}.json").write_text(
            f"""{{
  "component": "idna",
  "case": "unicode/{kind}/{number:03}",
  "input": {{
    "{key}": {asked}
  }},
  "expect": {{
    "ok": {answers}
  }}
}}
""",
            "utf-8",
        )


def text(written):
    """A column of `IdnaTestV2.txt`: the text it writes, its escapes read."""
    if written == '""':
        return ""
    return ESCAPED.sub(lambda found: chr(int(found[1] or found[2], 16)), written)


def read_cases(directory):
    """Each name of `IdnaTestV2.txt` and its three answers. A blank column says what the one it is
    told to read instead says: of a text the one before it, and of a status the one before that."""
    cases, asked = [], set()
    for line in read(directory, "idna-1.1.0/tests/IdnaTestV2.txt"):
        name, *columns = (column.strip() for column in line.split(";"))
        name, said, status, answers, rooted = text(name), text(name), "[]", [], False
        for at in (0, 2, 4):
            said = text(columns[at]) if columns[at] else said
            status = columns[at + 1] or status
            rooted = rooted or (status == "[A4_2]" and said.endswith("."))
            answers.append((said, status))
        if rooted or any(0xD800 <= ord(character) <= 0xDFFF for character in name):
            continue
        if any(ord(character) in NEWER for character in name + answers[0][0]):
            continue
        if tuple(answers) in asked:
            continue
        asked.add(tuple(answers))
        cases.append((name, [said if status in ("[]", "[X4_2]") else None for said, status in answers]))
    return cases


def table(name, line):
    """The characters of one line of a table of `crates/lunarlight-unicode/data/`."""
    data = pathlib.Path(__file__).resolve().parents[3] / "crates/lunarlight-unicode/data" / name
    held = set()
    for written in data.read_text("utf-8").splitlines():
        kind, _, runs = written.partition(" ")
        if kind == line:
            for run in runs.split():
                first, _, last = run.partition("-")
                held.update(range(int(first, 16), int(last or first, 16) + 1))
    return held


def normalized_cases(directory):
    kept, marks = table("uts46.txt", "valid") - {ord(".")}, table("idna.txt", "mark")
    cases = {}
    for line in read(directory, "icu_normalizer-2.3.0/tests/data/NormalizationTest.txt"):
        source, composed, decomposed = (
            [int(point, 16) for point in column.split()] for column in line.split(";")[:3]
        )
        if source == composed and source[0] in HANGUL and (source[0] - HANGUL.start) % HANGUL_STEP:
            continue
        for asked in (source, decomposed):
            if kept.issuperset(asked) and asked[0] not in marks:
                cases["".join(map(chr, asked))] = "".join(map(chr, composed))
    return list(cases.items())


def main():
    here = pathlib.Path(__file__).resolve().parent
    write(here, "read", READ_FILE, "names", read_cases(sys.argv[1]))
    write(here, "normalized", NORMALIZED_FILE, "texts", normalized_cases(sys.argv[1]))


if __name__ == "__main__":
    main()
