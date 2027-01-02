#!/usr/bin/env python3
"""No runner keeps a list of the vectors it passes over:
.github/scripts/vector_lists.py   (`just vector-lists` and the `lines` job)

What a language passes over is marked where the vectors are, by a
`CRATE-ONLY.md` or a `PASSED-OVER-BY-<carrier>.md` that `lunarlight-arch`'s
table names (vectors/README.md). A list in a runner hides a vector it
fails, and a directory added later is answered by nobody. So this reads
the runners of every language and fails on two things.

- A list of its own: PHP's `PASSED_OVER`, a runner that answers a case with
  what it expects, a read whose cases are filtered by what they are not, or
  a provider that leaves cases out but for a provider of the rest.
- A component nobody answers: each language SPEC.md 2.3 says carries a
  component with vectors has a runner that reads them, by the forms each
  language's tools give a read (`vectorsOf`, `partOf`, `Vector::paths`,
  `shared`, `read`, `Shared`, `Vectors.read`, `answer`, and the bridge's
  runners the C ABI's test names), and the wasm module a test of its own.

What a runner leaves out of a component it reads is the markers' to say,
and the readers each language shares pass over what they mark. This reads
the forms a list takes in the runners as they are written, so a new form
is a finding for review before it is one here. It prints each finding as
an error and exits 1, or exits 0."""
import pathlib
import re
import sys
from collections.abc import Iterator

ROOT = pathlib.Path(__file__).resolve().parents[2]

# Where each language's runners are, the files of them read, and how a
# runner names the component it reads: the name is the first group.
RUNNERS = {
    "TypeScript": ("packages/ts", "*/test/**/*.ts", [r"\b(?:vectorsOf|partOf)\(\s*'([a-z0-9-]+)'"]),
    "PHP (`ext-lunarlight`)": (
        "bindings/php/tests",
        "**/*.php",
        [r"\bCOMPONENT\s*=\s*'([a-z0-9-]+)'", r"Vector::paths\(\s*'([a-z0-9-]+)'"],
    ),
    "C ABI": ("bindings/bridge/tests/vectors", "*.rs", [r"/vectors/([a-z0-9-]+)\"\)"]),
    "Python": ("packages/python", "*/tests/**/*.py", [r"\b(?:shared|read|files)\(\s*\"([a-z0-9-]+)\"\s*\)"]),
    "Go": ("packages/go", "**/*_test.go", [r"vectors\.(?:Shared|Read|Files)\(\s*t\s*,\s*\"([a-z0-9-]+)\""]),
    "Swift": ("packages/swift/tests", "**/*.swift", [r"Vectors\.(?:read|files)\(\s*\"([a-z0-9-]+)\""]),
    "JVM": ("packages/jvm/vectors/src", "**/*.java", [r"\banswer\(\s*\"([a-z0-9-]+)\""]),
}

# The column of the wasm module, whose runners are the TypeScript package's
# tests that load it.
WASM = "wasm module"

BY_WHAT_IT_IS_NOT = "a read filtered by what it is not"
BY_KINDS = "a read filtered by a list of kinds"
# A list of its own, in any runner, and the words a finding says of it.
LISTS = [
    (re.compile(r"\bPASSED_OVER\s*(?::[^=\n]*)?=\s*[\[{(]"), "a list of what it passes over"),
    (re.compile(r"\bconst\s+array\s+PASSED_OVER\b"), "a list of what it passes over"),
    (re.compile(r"\bconst\s+(?:OURS|CARRIED|ANSWERED)\b"), "a list of what it answers"),
    (re.compile(r"return\s+expected\s*,\s*expected\b"), "a case answered with what it expects"),
    (re.compile(r"\(\s*vector\.expect\.clone\(\)\s*,\s*vector\.expect\s*\)"), "a case answered with what it expects"),
    (re.compile(r"\.filter\s*\{\s*\$0\.kind\s*!="), BY_WHAT_IT_IS_NOT),
    (re.compile(r"\.filter\(\s*\(\{\s*path\s*\}\)\s*=>\s*!\s*path\.startsWith"), BY_WHAT_IT_IS_NOT),
    (re.compile(r"\bif\s+not\s+case\.startswith\("), BY_WHAT_IT_IS_NOT),
    (re.compile(r"\bif\s+case\.split\(\"/\"\)\[0\]\s+in\b"), BY_KINDS),
    (re.compile(r"slices\.Contains\(\s*\[\]string\{[^}]*\}\s*,\s*kind\s*\)"), BY_KINDS),
    (re.compile(r"\.filter\s*\{\s*[\w.]*kinds\.contains\(\s*\$0\.kind\s*\)"), BY_KINDS),
    (re.compile(r"\.iter\(\)\s*\.any\(\s*\|\w+\|\s*case\.starts_with\("), BY_KINDS),
    (re.compile(r"new\s+String\[\]\s*\{\s*\"[a-z0-9-]+/\""), BY_KINDS),
]

# The JVM's runners answer a component's vectors a part at a time, so the
# same component asked for by more than one part named in one file is a
# list of the parts.
PARTS = re.compile(r"\banswer\(\s*\"([a-z0-9-]+)\"\s*,\s*\"[^\"]+\"")

# A provider of PHP's that leaves cases out of its parent's, which only a
# provider of the rest makes a split.
LEFT_OUT = re.compile(r"array_filter\(\s*parent::vectors\(\)")
THE_REST = re.compile(r"array_diff_key\(\s*parent::vectors\(\)\s*,\s*self::vectors\(\)\s*\)")


def carried_by_spec(text: str) -> dict[str, list[str]]:
    """Each component SPEC.md 2.3's table names, with the languages of
    RUNNERS and the wasm module whose cell is anything but `no`."""
    section = text.split("### 2.3 Bindings", 1)[1].split("\n### ", 1)[0]
    rows = [line for line in section.splitlines() if line.startswith("|")]
    head = [cell.strip() for cell in rows[0].strip("|").split("|")]
    carried: dict[str, list[str]] = {}
    for row in rows[2:]:
        cells = [cell.strip() for cell in row.strip("|").split("|")]
        languages = [name for name in [*RUNNERS, WASM] if cells[head.index(name)] != "no"]
        for component in re.findall(r"`([a-z0-9-]+)`", cells[0]):
            carried[component] = languages
    return carried


def holds_vectors(root: pathlib.Path, component: str) -> bool:
    """Whether `vectors/<component>/` holds a vector."""
    return any((root / "vectors" / component).rglob("*.json"))


def runners(root: pathlib.Path, base: str, pattern: str) -> Iterator[tuple[pathlib.Path, str]]:
    """Each runner under `base`, with its text."""
    for path in sorted((root / base).glob(pattern)):
        if "node_modules" not in path.parts and path.is_file():
            yield path, path.read_text("utf-8")


def lists(place: str, text: str) -> list[str]:
    """A finding for each list the runner at `place` keeps."""
    kept = {what for rule, what in LISTS if rule.search(text)}
    named = PARTS.findall(text)
    if len(named) > len(set(named)):
        kept.add("a list of the parts it answers")
    found = [f"{place} keeps {what}; mark the directory it does not answer instead (vectors/README.md)"
             for what in sorted(kept)]
    if LEFT_OUT.search(text) and not THE_REST.search(text):
        found.append(f"{place} leaves cases out of its vectors with no provider of the rest; mark the directory it does not answer instead (vectors/README.md)")
    return found


def unread(root: pathlib.Path, read: dict[str, set[str]]) -> list[str]:
    """A finding for each component a language carries and, by `read`, no
    runner of it answers."""
    return [f"vectors/{component} is read by no runner of {language}, which SPEC.md 2.3 says carries it; answer its vectors there, marking what it does not carry"
            for component, languages in sorted(carried_by_spec((root / "SPEC.md").read_text("utf-8")).items())
            if holds_vectors(root, component)
            for language in languages if component not in read[language]]


def check(root: pathlib.Path) -> list[str]:
    """Every finding over the runners under `root`, one sentence each, led by
    the file or the component it is about."""
    findings: list[str] = []
    read: dict[str, set[str]] = {WASM: {path.parts[-3] for path in (root / "packages/ts").glob("*/test/*.wasm.ts")}}
    bridged = set(re.findall(r"bridge/tests/vectors/([a-z0-9_]+)\.rs", (root / "bindings/c/tests/vectors/main.rs").read_text("utf-8")))
    for language, (base, pattern, names) in RUNNERS.items():
        read[language] = set()
        for path, text in runners(root, base, pattern):
            findings += lists(path.relative_to(root).as_posix(), text)
            if language != "C ABI" or path.stem in bridged:
                read[language].update(name for each in names for name in re.findall(each, text))
    return findings + unread(root, read)


def main() -> int:
    findings = check(ROOT)
    for finding in findings:
        print(f"::error::{finding}")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
