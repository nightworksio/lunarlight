"""Makes the vectors in this directory of the CommonMark spec's examples.

The examples are those of the CommonMark spec, version 0.31.2, as its
spec.json holds them, whose SHA-256 is SPEC_SHA256 below. The spec is under
the licence in LICENSE.txt, and so are these vectors.

    mkdir fresh && curl -sSfL -o fresh/spec.json https://spec.commonmark.org/0.31.2/spec.json
    python3 -I vectors/markdown/html/render/spec/convert.py fresh/spec.json

Each section of the spec is one file, named for the section, and holds
every example of it in order, with the number the spec gives it, but those
SKIPPED leaves out, each with why. The Markdown is written as raw HTML is
kept and every target with it, as the spec writes it: `"raw": "kept"`
and `"schemes": "any"`. Each answer is the HTML the spec shows for its
example, as it is written; the runner reads it and the answer as HTML, so a
character written as a reference in one and as itself in the other is one
character.
"""

import hashlib
import json
import pathlib
import re
import sys

SPEC_SHA256 = "d431b29d97b6f73e69d547109cf5081578fac931e72afe95639ebe766c1b2a20"

# The examples left out, by number, each with why.
TAB = (
    "the parser's tree drops the columns of a tab that a container's marker splits, "
    "so an indented code block in it starts as many spaces short"
)
SKIPPED = {
    5: TAB,
    6: TAB,
    7: TAB,
    574: "the parser's tree holds an image's description as text, and leaves out the description of an image in it",
}


def slug(section):
    return re.sub(r"[^a-z0-9]+", "-", section.lower()).strip("-")


def lines(values):
    """One value on each line."""
    values = [json.dumps(value, ensure_ascii=False) for value in values]
    return "[\n      " + ",\n      ".join(values) + "\n    ]"


def main(spec, here):
    data = pathlib.Path(spec).read_bytes()
    if hashlib.sha256(data).hexdigest() != SPEC_SHA256:
        sys.exit("spec.json is not the one this converter is pinned to")
    sections = {}
    used = set()
    for example in json.loads(data.decode("utf-8")):
        if example["example"] in SKIPPED:
            used.add(example["example"])
            continue
        sections.setdefault(example["section"], []).append(example)
    for old in here.glob("*.json"):
        old.unlink()
    for section, examples in sections.items():
        name = slug(section)
        asked = [{"example": each["example"], "text": each["markdown"]} for each in examples]
        (here / f"{name}.json").write_text(
            f"""{{
  "component": "markdown",
  "case": "html/render/spec/{name}",
  "input": {{
    "raw": "kept",
    "schemes": "any",
    "examples": {lines(asked)}
  }},
  "expect": {{
    "ok": {lines(each["html"] for each in examples)}
  }}
}}
""",
            "utf-8",
        )
    if used != set(SKIPPED):
        sys.exit(f"SKIPPED names examples the spec does not hold: {sorted(set(SKIPPED) - used)}")


main(sys.argv[1], pathlib.Path(__file__).parent)
