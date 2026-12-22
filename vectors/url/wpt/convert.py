"""Makes the vectors in this directory of the web-platform-tests' URL cases.

The cases are those of https://github.com/web-platform-tests/wpt at commit
db49fbe837e09ba20962e232f6cd5c5085e5cde3, three files of its `url/resources/`. Their licence is
in LICENSE.txt.

    mkdir somewhere
    for file in urltestdata.json toascii.json IdnaTestV2.json; do
      curl -sfo somewhere/$file \\
        https://raw.githubusercontent.com/web-platform-tests/wpt/db49fbe837e09ba20962e232f6cd5c5085e5cde3/url/resources/$file
    done
    python3.15 -I vectors/url/wpt/convert.py somewhere

It refuses a file whose SHA-256 is not the one SOURCES names, so the vectors are of that commit
alone, and a Python whose `unicodedata` is not of Unicode 17.0.0, the version the crate's tables
are read at.

- `parse/`: every case of `urltestdata.json`, as `url-constructor.any.js` and `url-origin.any.js`
  run it: the input read against the base, where there is one, and answered with the parts a
  `URL` shows, or `null` where it is no URL. A case asks for the origin where the file gives one.
  Its `searchParams` and its `relativeTo` are left out: this crate holds no search parameters, and
  the bases `relativeTo` names are the harness's own. The cases are written fifty to a file, in
  the file's order.
- `host/`: every case of `toascii.json` and `IdnaTestV2.json` but the empty input, as
  `toascii.window.js` and `IdnaTestV2.any.js` run them: `https://<input>/x` read, and answered
  with its `href`, or `null` where it is no URL. `IdnaTestV2.json` is written two hundred cases
  to a file.

A text is held as JavaScript's `URL` takes it, a `USVString`: a lone surrogate, which two cases
of `IdnaTestV2.json` write, is the replacement character U+FFFD. A case of `IdnaTestV2.json` is
left out where SKIPPED says why.
"""

import hashlib
import json
import pathlib
import sys
import unicodedata

COMMIT = "db49fbe837e09ba20962e232f6cd5c5085e5cde3"
SOURCES = {
    "urltestdata.json": "3a3b289969b327a7801c62cc05001a441bb4b8acd64ef33c4b8b761f04640af3",
    "toascii.json": "644eba9d5b593df8095cfa307222f3014542ff9cc02d555f8e5660059d80470f",
    "IdnaTestV2.json": "84de621e5239676e59e5a3e68ef3e2b1acde9da5480a633d2ef446ef03238b76",
}
UNICODE = "17.0.0"

# The parts a `URL` shows, in the order a vector writes them.
PARTS = ["href", "protocol", "username", "password", "host", "hostname", "port", "pathname", "search", "hash"]

PARSE_FILE = 50
HOST_FILE = 200

# Why a case of `IdnaTestV2.json` is left out: the file is made from Unicode's IdnaTestV2.txt of a
# version past the one the crate's tables are read at, and a case that writes a character that
# version assigns and Unicode 17.0.0 does not asks what the crate cannot know.
NEWER = f"it writes a character Unicode {UNICODE} does not assign, which the file's newer Unicode does"


def usv(text):
    """`text` as a USVString holds it: each lone surrogate the replacement character."""
    return "".join("�" if 0xD800 <= ord(character) <= 0xDFFF else character for character in text)


def unassigned(text):
    """Whether `text` writes a character Unicode 17.0.0 does not assign, a noncharacter aside."""
    return any(
        unicodedata.category(character) == "Cn" and not noncharacter(ord(character)) for character in text
    )


def noncharacter(point):
    return 0xFDD0 <= point <= 0xFDEF or (point & 0xFFFE) == 0xFFFE


def read(directory, name):
    data = pathlib.Path(directory, name).read_bytes()
    if hashlib.sha256(data).hexdigest() != SOURCES[name]:
        sys.exit(f"{name} is not the file of commit {COMMIT}")
    return [case for case in json.loads(data) if isinstance(case, dict)]


def lines(values):
    """One value on each line."""
    values = [json.dumps(value, ensure_ascii=False) for value in values]
    return "[\n      " + ",\n      ".join(values) + "\n    ]"


def write(here, case, key, asked, answers):
    target = here / f"{case}.json"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(
        f"""{{
  "component": "url",
  "case": "wpt/{case}",
  "input": {{
    "{key}": {lines(asked)}
  }},
  "expect": {{
    "ok": {lines(answers)}
  }}
}}
""",
        "utf-8",
    )


def parse_cases(directory, here):
    cases = read(directory, "urltestdata.json")
    for number, start in enumerate(range(0, len(cases), PARSE_FILE), 1):
        asked, answers = [], []
        for case in cases[start : start + PARSE_FILE]:
            asked.append({"input": usv(case["input"]), "base": case["base"], "origin": "origin" in case})
            if case.get("failure"):
                answers.append(None)
                continue
            answer = {part: case[part] for part in PARTS}
            if "origin" in case:
                answer["origin"] = case["origin"]
            answers.append(answer)
        write(here, f"parse/{number:03}", "cases", asked, answers)
    return len(cases)


def host_cases(directory, here):
    written = 0
    for name, stem, size in (("toascii.json", "toascii", None), ("IdnaTestV2.json", "idna", HOST_FILE)):
        cases = []
        for case in read(directory, name):
            if case["input"] == "":
                continue
            if name == "IdnaTestV2.json" and unassigned(case["input"]):
                SKIPPED.append((case["input"], NEWER))
                continue
            cases.append(case)
        chunks = [cases] if size is None else [cases[at : at + size] for at in range(0, len(cases), size)]
        for number, chunk in enumerate(chunks, 1):
            case = f"host/{stem}" if size is None else f"host/{stem}-{number:03}"
            asked = [usv(each["input"]) for each in chunk]
            answers = [None if each["output"] is None else f"https://{each['output']}/x" for each in chunk]
            write(here, case, "hosts", asked, answers)
        written += len(cases)
    return written


SKIPPED = []


def main():
    if unicodedata.unidata_version != UNICODE:
        sys.exit(f"this Python's unicodedata is of Unicode {unicodedata.unidata_version}, not {UNICODE}")
    here = pathlib.Path(__file__).parent
    for old in [*here.glob("parse/*.json"), *here.glob("host/*.json")]:
        old.unlink()
    parsed = parse_cases(sys.argv[1], here)
    hosts = host_cases(sys.argv[1], here)
    print(f"{parsed} cases of parse/, {hosts} of host/, {len(SKIPPED)} left out: {NEWER}")


main()
