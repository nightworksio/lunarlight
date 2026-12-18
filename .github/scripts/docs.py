#!/usr/bin/env python3
"""Every relative link in the docs resolves, and every example in them is
code a test runs: .github/scripts/docs.py   (`just scripts`, through
test_docs.py, and the `scripts` job)

A link into the repository that points nowhere sends a reader to a 404, and
an example that was typed into a page drifts from the API it shows. So both
are checked here, without a build and without the network.

The pages read are README.md and every Markdown file under .docs/.

A link is relative where it names no scheme: `[text](target)`, an image, a
link's definition, and an HTML `href`, `src` or `srcset`. Its path must be a
file or a directory in the repository, and a `#fragment` on a Markdown page
must be one of its headings as GitHub writes their anchors, or an anchor
the page names with `id` or `name`. Code, fenced or inline, holds no links.

An example is a fenced block of code in a language a test can run (Rust,
PHP, TypeScript, JavaScript). On the pages that teach usage, README.md and
those under .docs/components/, .docs/moth/ and .docs/start/, each such block
follows a marker naming the file it is taken from:

    <!-- from: crates/lunarlight-moth/src/lib.rs -->

and its lines must be a run of that file's lines, compared without their
indentation. In a Rust file a doc comment's `///` or `//!` may be read past
and a line rustdoc hides (`# …`) is left out, so a doctest is quoted as its
page shows it, and a comment in code as it is written. The file is a
doctest, an example or a test that CI runs, so the page shows what is run.
A marker is allowed on any page.

It prints each finding as `path:line: what` and exits 1, or exits 0."""
import pathlib
import re
import sys
import urllib.parse

ROOT = pathlib.Path(__file__).resolve().parents[2]

# The pages whose examples must each name the file they are taken from.
TEACHING = ("README.md", ".docs/components/", ".docs/moth/", ".docs/start/")
# The languages an example is checked in: those a test of the repository runs.
CHECKED = {"rust", "php", "ts", "typescript", "js", "javascript"}

FENCE = re.compile(r"^\s{0,3}(`{3,}|~{3,})\s*([^`\s]*)")
MARKER = re.compile(r"^\s*<!--\s*from:\s*(\S+)\s*-->\s*$")
HEADING = re.compile(r"^\s{0,3}(#{1,6})\s+(.*?)\s*#*\s*$")
# A code span ends where its paragraph does, so it may cross a line but no
# blank one.
INLINE_CODE = re.compile(r"(`+)((?:(?!\n[ \t]*\n).)+?)\1", re.S)
# `[text](target)` and `![alt](target)`; the target may be in `<…>`, and a
# title may follow it.
LINK = re.compile(r"!?\[(?:[^\[\]]|\[[^\[\]]*\])*\]\(\s*(<[^>]*>|[^)\s]+)(?:\s+(?:\"[^\"]*\"|'[^']*'))?\s*\)")
DEFINITION = re.compile(r"^\s{0,3}\[[^\]]+\]:\s*(<[^>]*>|\S+)")
ATTRIBUTE = re.compile(r"\b(?:href|src)\s*=\s*\"([^\"]*)\"")
SRCSET = re.compile(r"\bsrcset\s*=\s*\"([^\"]*)\"")
ANCHOR = re.compile(r"<a\s[^>]*\b(?:id|name)\s*=\s*\"([^\"]+)\"")
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
TAG = re.compile(r"<[^>]+>")


def pages(root: pathlib.Path = ROOT) -> list[pathlib.Path]:
    """README.md and every Markdown page under .docs/, in order."""
    found = [root / "README.md"] if (root / "README.md").is_file() else []
    return found + sorted((root / ".docs").rglob("*.md"))


def lines_outside_code(text: str, spans: bool = False) -> list[tuple[int, str]]:
    """Each line that is not in a fenced block, numbered from 1, with its
    inline code taken out unless `spans` keeps it."""
    prose, fence = [], None
    for line in text.splitlines():
        opened = FENCE.match(line)
        if fence is None and opened:
            fence = opened.group(1)
            prose.append("")
            continue
        if fence is not None:
            if line.strip().startswith(fence[0] * len(fence)) and not line.strip().strip(fence[0]):
                fence = None
            prose.append("")
            continue
        prose.append(line)
    if spans:
        return [(number, line) for number, line in enumerate(prose, 1) if line]
    # A span is replaced by the line ends it held, so each line keeps its
    # number.
    joined = INLINE_CODE.sub(lambda span: "\n" * span.group(0).count("\n"), "\n".join(prose))
    return [(number, line) for number, line in enumerate(joined.split("\n"), 1) if line]


def slug(heading: str) -> str:
    """The anchor GitHub gives a heading: its text, without markup, in small
    letters, with what is neither a letter, a digit, `-`, `_` nor a space
    dropped and each space a `-`."""
    text = TAG.sub("", heading)
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = text.replace("`", "").strip().lower()
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


def anchors(text: str) -> set[str]:
    """The anchors a page has: one per heading, the second of a name with
    `-1` after it and so on, and each `id` or `name` it gives an `<a>`."""
    found: set[str] = set()
    seen: dict[str, int] = {}
    for _, line in lines_outside_code(text, spans=True):
        found.update(ANCHOR.findall(line))
        heading = HEADING.match(line)
        if not heading:
            continue
        name = slug(heading.group(2))
        count = seen.get(name, 0)
        seen[name] = count + 1
        found.add(name if count == 0 else f"{name}-{count}")
    return found


def targets(text: str) -> list[tuple[int, str]]:
    """Each link's target in a page, with its line."""
    found = []
    for number, line in lines_outside_code(text):
        for match in LINK.finditer(line):
            found.append((number, match.group(1)))
        definition = DEFINITION.match(line)
        if definition:
            found.append((number, definition.group(1)))
        found.extend((number, value) for value in ATTRIBUTE.findall(line))
        for value in SRCSET.findall(line):
            found.extend((number, part.split()[0]) for part in value.split(",") if part.strip())
    return [(number, target.strip("<>")) for number, target in found]


def link_findings(page: pathlib.Path, root: pathlib.Path = ROOT) -> list[str]:
    """Each relative link of `page` that does not resolve."""
    text = page.read_text()
    shown = page.relative_to(root)
    findings = []
    for number, target in targets(text):
        if not target or SCHEME.match(target):
            continue
        path, _, fragment = target.partition("#")
        path = urllib.parse.unquote(path.split("?")[0])
        if path.startswith("/"):
            resolved = (root / path.lstrip("/")).resolve()
        elif path:
            resolved = (page.parent / path).resolve()
        else:
            resolved = page.resolve()
        if not resolved.is_relative_to(root.resolve()):
            findings.append(f"{shown}:{number}: {target} leaves the repository")
            continue
        if not resolved.exists():
            findings.append(f"{shown}:{number}: {target} names no file or directory")
            continue
        if fragment and resolved.is_file() and resolved.suffix == ".md":
            if fragment not in anchors(resolved.read_text()):
                findings.append(f"{shown}:{number}: {target} names no heading of {resolved.relative_to(root.resolve())}")
    return findings


def normal(line: str, rust: bool) -> set[str] | None:
    """The ways a source line may be quoted, each without its indentation:
    as it is, and in Rust also as the doc comment's text, without its
    `///` or `//!`. None where rustdoc hides it."""
    text = line.strip()
    if rust:
        for mark in ("//!", "///"):
            if text.startswith(mark):
                inner = text[len(mark):]
                inner = inner[1:] if inner.startswith(" ") else inner
                if inner == "#" or inner.startswith("# "):
                    return None
                return {text, inner.strip()}
    return {text}


def source_lines(path: pathlib.Path) -> list[set[str]]:
    """The lines of `path`, each as the ways it may be quoted."""
    rust = path.suffix == ".rs"
    read = (normal(line, rust) for line in path.read_text().splitlines())
    return [line for line in read if line is not None]


def holds(block: list[str], source: list[set[str]]) -> bool:
    """Whether the lines of `block` are a run of the lines of `source`."""
    wanted = [line.strip() for line in block]
    while wanted and not wanted[-1]:
        wanted.pop()
    if not wanted:
        return False
    width = len(wanted)
    return any(all(line in source[start + at] for at, line in enumerate(wanted))
               for start in range(len(source) - width + 1))


def blocks(text: str) -> list[tuple[int, str, list[str], str | None]]:
    """Each fenced block of a page: the line it opens on, its language, its
    lines, and the file the marker before it names, if one does."""
    found = []
    lines = text.splitlines()
    index, marker = 0, None
    while index < len(lines):
        line = lines[index]
        named = MARKER.match(line)
        opened = FENCE.match(line)
        if named:
            marker = named.group(1)
        elif opened:
            fence, language = opened.group(1), opened.group(2).lower()
            start, body = index + 1, []
            index += 1
            while index < len(lines):
                closing = lines[index].strip()
                if closing.startswith(fence[0] * len(fence)) and not closing.strip(fence[0]):
                    break
                body.append(lines[index])
                index += 1
            found.append((start, language, body, marker))
            marker = None
        elif line.strip():
            marker = None
        index += 1
    return found


def teaching(shown: str) -> bool:
    """Whether a page, by its path in the repository, teaches usage."""
    return any(shown == prefix or shown.startswith(prefix) for prefix in TEACHING)


def snippet_findings(page: pathlib.Path, root: pathlib.Path = ROOT) -> list[str]:
    """Each example of `page` that names no file, or is not a run of it."""
    shown = page.relative_to(root).as_posix()
    findings = []
    for number, language, body, marker in blocks(page.read_text()):
        if marker is None:
            if language in CHECKED and teaching(shown):
                findings.append(f"{shown}:{number}: a {language} example names no file it is taken from")
            continue
        source = root / marker
        if not source.is_file():
            findings.append(f"{shown}:{number}: {marker} is no file")
        elif not holds(body, source_lines(source)):
            findings.append(f"{shown}:{number}: the example is not a run of the lines of {marker}")
    return findings


def findings(root: pathlib.Path = ROOT) -> list[str]:
    """Every finding over the docs under `root`."""
    found = []
    for page in pages(root):
        found.extend(link_findings(page, root))
        found.extend(snippet_findings(page, root))
    return found


def main() -> int:
    found = findings()
    for finding in found:
        print(f"::error::{finding}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
