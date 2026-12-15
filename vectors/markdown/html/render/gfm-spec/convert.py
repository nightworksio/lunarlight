"""Makes the vectors in this directory of the GFM spec's examples of its extensions.

The examples are those of the GitHub Flavored Markdown spec, version 0.29,
as cmark-gfm's test/spec.txt holds it at tag 0.29.0.gfm.14 (commit
7fe8904ee31fa24b772ae565c4908b1394850de6), whose SHA-256 is SPEC_SHA256
below. The spec is under the licence in LICENSE.txt, and so are these
vectors.

    mkdir fresh && curl -sSfL -o fresh/spec.txt https://raw.githubusercontent.com/github/cmark-gfm/7fe8904ee31fa24b772ae565c4908b1394850de6/test/spec.txt
    python3 -I vectors/markdown/html/render/gfm-spec/convert.py fresh/spec.txt

Only the examples of GFM's extensions are here: tables, task list items,
strikethrough, autolinks and disallowed raw HTML; the spec holds no
example of a footnote. Every other example is CommonMark's, and
`../spec/` holds those of CommonMark's own spec. The examples are read
as cmark-gfm's spec_tests.py reads them, `→` a tab, and numbered as it
numbers them, every example of the spec counted. Each section is one
file, named for the section, with every example of an extension in it but
those SKIPPED leaves out, each with why. The Markdown is read with GFM and
written as raw HTML is kept and every target with it, as the spec writes
it. Each answer is the HTML the spec shows for its example; the runner
reads it and the answer as HTML.
"""

import hashlib
import json
import pathlib
import re
import sys

SPEC_SHA256 = "7d8e5814befec287ac116786d81ff14e0adc9b13295b4494649e995408fd871c"
FENCE = "`" * 32

# The examples left out, by number, each with why.
SKIPPED = {
    628: "the parser reads a bare address as GitHub reads it now, which links one of `http://` "
    "or `https://` and no longer one of `ftp://`, as this version of the spec still does",
}


def slug(section):
    return re.sub(r"[^a-z0-9]+", "-", section.lower()).strip("-")


def lines(values):
    """One value on each line."""
    values = [json.dumps(value, ensure_ascii=False) for value in values]
    return "[\n      " + ",\n      ".join(values) + "\n    ]"


def examples(text):
    """Each example of the spec, as spec_tests.py reads it."""
    number = 0
    section = ""
    state = 0
    for line in text.splitlines(keepends=True):
        stripped = line.strip()
        if state == 0 and stripped.startswith(FENCE + " example"):
            state = 1
            extension = stripped[len(FENCE + " example"):].strip()
            markdown, html = [], []
        elif state == 2 and stripped == FENCE:
            state = 0
            number += 1
            yield {
                "example": number,
                "section": section,
                "extension": extension,
                "markdown": "".join(markdown).replace("→", "\t"),
                "html": "".join(html).replace("→", "\t"),
            }
        elif state == 1 and stripped == ".":
            state = 2
        elif state == 1:
            markdown.append(line)
        elif state == 2:
            html.append(line)
        elif state == 0 and re.match(r"#+ ", line):
            section = re.sub(r"^#+ ", "", line).strip()


def main(spec, here):
    data = pathlib.Path(spec).read_bytes()
    if hashlib.sha256(data).hexdigest() != SPEC_SHA256:
        sys.exit("spec.txt is not the one this converter is pinned to")
    sections = {}
    used = set()
    for example in examples(data.decode("utf-8")):
        if not example["extension"]:
            continue
        if example["example"] in SKIPPED:
            used.add(example["example"])
            continue
        sections.setdefault(example["section"], []).append(example)
    for old in here.glob("*.json"):
        old.unlink()
    for section, taken in sections.items():
        name = slug(section)
        asked = [{"example": each["example"], "text": each["markdown"]} for each in taken]
        (here / f"{name}.json").write_text(
            f"""{{
  "component": "markdown",
  "case": "html/render/gfm-spec/{name}",
  "input": {{
    "syntax": ["gfm"],
    "raw": "kept",
    "schemes": "any",
    "examples": {lines(asked)}
  }},
  "expect": {{
    "ok": {lines(each["html"] for each in taken)}
  }}
}}
""",
            "utf-8",
        )
    if used != set(SKIPPED):
        sys.exit(f"SKIPPED names examples the spec does not hold: {sorted(set(SKIPPED) - used)}")


main(sys.argv[1], pathlib.Path(__file__).parent)
