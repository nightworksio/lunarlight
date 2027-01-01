#!/usr/bin/env python3
"""Every relative link in the docs resolves, and every example in them is
code a test runs: .github/scripts/docs.py   (`just scripts`, through
test_docs.py, and the `scripts` job)

A link into the repository that points nowhere sends a reader to a 404, and
an example that was typed into a page drifts from the API it shows. So both
are checked here, without a build and without the network.

The pages read are README.md, every Markdown file under .docs/, and the
README.md of each crate, binding, package and vector set.

A link is relative where it names no scheme: `[text](target)`, an image, a
link's definition, and an HTML `href`, `src` or `srcset`, quoted either way. Its path must be a
file or a directory in the repository, and a `#fragment` on a Markdown page
must be one of its headings as GitHub writes their anchors, or an anchor
the page names with `id` or `name`. Code, fenced or inline, holds no links.

An example is a fenced block of code, at any indentation, whose info
string's first word names a language a test can run (Rust, PHP, TypeScript,
JavaScript, Python, Go, Swift, Java), `rust,ignore` and `rs` among them. A
block follows a marker naming the file it is taken from:

    <!-- from: crates/lunarlight-moth/src/lib.rs -->

and its lines must be a run of that file's lines, compared without their
indentation. In a Rust file a doc comment's `///` or `//!` may be read past
and a line rustdoc hides (`# …`) is left out, so a doctest is quoted as its
page shows it, and a comment in code as it is written. The file is a
doctest, an example or a test that CI runs, so the page shows what is run.
A marker is allowed on any page.

Where an example must be checked, one without a marker is checked another
way, or is found:

- On the pages that teach usage, README.md and those under
  .docs/components/, .docs/moth/ and .docs/start/, it needs a marker.
- In a crate's README, a Rust example is a run of its `src/lib.rs`, as the
  README is the crate doc written as Markdown; any other needs a marker.
- In a TypeScript package's README, each name it imports from a package of
  the repository must be one that package exports from its sources; one
  that imports nothing needs a marker.

An example shown on purpose without being run, a sketch, says so and why
in place of a marker: `<!-- not run: it names types of your own -->`.

With `--types`, it type-checks instead: each TypeScript or JavaScript
example with no marker, on any page, is written as a module of its own in
a directory of its own and checked by the workspace's `tsc` against the
packages' sources, so a method a README calls that is gone fails. A name
the example leaves to its reader, such as `env` or `chunk`, is not asked
for; everything else is held to the packages' types. The `types` script
of packages/ts runs it, in CI's ts job and in `just ts`.

It prints each finding as `path:line: what` and exits 1, or exits 0."""
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import urllib.parse

ROOT = pathlib.Path(__file__).resolve().parents[2]
README = "README.md"

# The pages whose examples must each name the file they are taken from.
TEACHING = (README, ".docs/components/", ".docs/moth/", ".docs/start/")
# The languages an example is checked in: those a test of the repository runs.
CHECKED = {"rust", "php", "ts", "js", "python", "go", "swift", "java"}
# The READMEs read beside the docs, as globs from the root.
READMES = ("crates/*/README.md", "standalone/*/README.md", "bindings/*/README.md",
           "packages/**/README.md", "vectors/**/README.md", "examples/**/README.md")
# What no README is read under: what tools write and what is vendored.
SKIPPED = {"node_modules", "dist", "target", "vendor", ".stryker-tmp"}

# A fence at any indentation, as one in a list item is: an indented block
# of code holds no fence of its own in these pages.
FENCE = re.compile(r"^\s*(`{3,}|~{3,})\s*([^`\s]*)")
MARKER = re.compile(r"^\s*<!--\s*from:\s*(\S+)\s*-->\s*$")
# What opens the marker of an example that is not run, before the reason.
NOT_RUN = "not run:"
# The names a language is written by in an info string.
LANGUAGES = {"rust": "rust", "rs": "rust", "php": "php", "ts": "ts", "typescript": "ts",
             "tsx": "ts", "js": "js", "javascript": "js", "jsx": "js", "mjs": "js",
             "python": "python", "py": "python", "go": "go", "golang": "go", "swift": "swift", "java": "java"}
# An ATX heading: up to three spaces, one to six `#`, and its text, which
# heading_text takes the closing `#`s off.
HEADING = re.compile(r"\s{0,3}(#{1,6})\s(.*)")
# A paragraph ends at a blank line, and a code span with it.
BLANK_LINE = re.compile(r"(\n[ \t]*\n)")
BACKTICKS = re.compile(r"`+")
# Where `[text](` of a link or `![alt](` of an image ends; link_targets
# reads the target, which may be in `<…>`, and a title after it.
LINK_TEXT = re.compile(r"!?\[(?:[^\[\]]|\[[^\[\]]*\])*\]\(")
# A target in `<…>`, or one without a space, each tried as a link is.
LINK_DESTINATIONS = (re.compile(r"\s*(<[^>]*>)"), re.compile(r"\s*([^)\s]+)"))
LINK_TITLE = re.compile(r"\s+(?:\"[^\"]*\"|'[^']*')")
LINK_CLOSE = re.compile(r"\s*\)")
DEFINITION = re.compile(r"^\s{0,3}\[[^\]]+\]:\s*(<[^>]*>|\S+)")
ATTRIBUTE = re.compile(r"\b(?:href|src)\s*=\s*(?:\"([^\"]*)\"|'([^']*)')")
SRCSET = re.compile(r"\bsrcset\s*=\s*(?:\"([^\"]*)\"|'([^']*)')")
ANCHOR = re.compile(r"<a\s[^>]*\b(?:id|name)\s*=\s*(?:\"([^\"]+)\"|'([^']+)')")
# What a TypeScript example imports from a package of the repository.
IMPORT = re.compile(r"import\s+(?:type\s+)?\{([^}]*)\}\s*from\s*['\"](@nightworksio/[^'\"]+)['\"]", re.S)
EXPORT_LIST = re.compile(r"export\s+(?:type\s+)?\{([^}]*)\}", re.S)
EXPORT_STAR = re.compile(r"export\s+\*\s+from\s*['\"]([^'\"]+)['\"]")
EXPORT_SPACE = re.compile(r"export\s+\*\s+as\s+([A-Za-z_$][\w$]*)\s+from")
EXPORT_NAMED = re.compile(
    r"export\s+(?:declare\s+)?(?:default\s+)?(?:abstract\s+)?(?:async\s+)?"
    r"(?:class|function\*?|const|let|var|enum|interface|type|namespace)\s+([A-Za-z_$][\w$]*)")
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
TAG = re.compile(r"<[^>]+>")


def pages(root: pathlib.Path = ROOT) -> list[pathlib.Path]:
    """README.md, every Markdown page under .docs/, and each README of
    READMES that is under nothing SKIPPED, in order."""
    found = [root / README] if (root / README).is_file() else []
    readmes = {path for pattern in READMES for path in root.glob(pattern)
               if not SKIPPED & set(path.relative_to(root).parts)
               and not any(part.startswith(".stryker-tmp") for part in path.relative_to(root).parts)}
    return found + sorted((root / ".docs").rglob("*.md")) + sorted(readmes)


def not_run(line: str) -> str | None:
    """Why a `<!-- not run: why -->` line says the block after it is not
    run, or None where the line is no such marker."""
    text = line.strip()
    if not (text.startswith("<!--") and text.endswith("-->")):
        return None
    inner = text[4:-3].strip()
    return inner.removeprefix(NOT_RUN).strip() if inner.startswith(NOT_RUN) else None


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
    joined = without_code_spans("\n".join(prose))
    return [(number, line) for number, line in enumerate(joined.split("\n"), 1) if line]


def without_code_spans(text: str) -> str:
    """`text` with each code span replaced by the line ends it held. A span
    opens with a run of backticks and closes at the next run as long within
    its paragraph; a run that none closes is text."""
    kept = []
    for part in BLANK_LINE.split(text):
        runs = list(BACKTICKS.finditer(part))
        at, index = 0, 0
        while index < len(runs):
            opened = runs[index]
            closing = next((later for later in range(index + 1, len(runs))
                            if len(runs[later].group(0)) == len(opened.group(0))), None)
            if closing is None:
                index += 1
                continue
            span = part[opened.start():runs[closing].end()]
            kept.append(part[at:opened.start()] + "\n" * span.count("\n"))
            at, index = runs[closing].end(), closing + 1
        kept.append(part[at:])
    return "".join(kept)


def heading_text(line: str) -> str | None:
    """The text of the heading `line` is, without its closing `#`s, or None
    where it is no heading."""
    found = HEADING.match(line)
    return found.group(2).strip().rstrip("#").rstrip() if found else None


def link_target(line: str, at: int) -> tuple[str, int] | None:
    """The target of the link whose `(` ends at `at`, and where the link
    ends, or None where no target and `)` follow."""
    rest = line[at:]
    for form in LINK_DESTINATIONS:
        target = form.match(rest)
        if not target:
            continue
        title = LINK_TITLE.match(rest, target.end())
        for end in ([title.end()] if title else []) + [target.end()]:
            close = LINK_CLOSE.match(rest, end)
            if close:
                return target.group(1), at + close.end()
    return None


def link_targets(line: str) -> list[str]:
    """The target of each link and image of `line`, left to right."""
    found, at = [], 0
    while True:
        opened = LINK_TEXT.search(line, at)
        if not opened:
            return found
        read = link_target(line, opened.end())
        if read:
            found.append(read[0])
            at = read[1]
        else:
            at = opened.start() + 1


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
        found.update(first or second for first, second in ANCHOR.findall(line))
        heading = heading_text(line)
        if heading is None:
            continue
        name = slug(heading)
        count = seen.get(name, 0)
        seen[name] = count + 1
        found.add(name if count == 0 else f"{name}-{count}")
    return found


def targets(text: str) -> list[tuple[int, str]]:
    """Each link's target in a page, with its line."""
    found = []
    for number, line in lines_outside_code(text):
        found.extend((number, target) for target in link_targets(line))
        definition = DEFINITION.match(line)
        if definition:
            found.append((number, definition.group(1)))
        found.extend((number, first or second) for first, second in ATTRIBUTE.findall(line))
        for value in (first or second for first, second in SRCSET.findall(line)):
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
        why = link_finding(page, root, target)
        if why:
            findings.append(f"{shown}:{number}: {target} {why}")
    return findings


def link_finding(page: pathlib.Path, root: pathlib.Path, target: str) -> str | None:
    """Why the relative link `target` of `page` does not resolve, or None."""
    path, _, fragment = target.partition("#")
    path = urllib.parse.unquote(path.split("?")[0])
    if path.startswith("/"):
        resolved = (root / path.lstrip("/")).resolve()
    elif path:
        resolved = (page.parent / path).resolve()
    else:
        resolved = page.resolve()
    if not resolved.is_relative_to(root.resolve()):
        return "leaves the repository"
    if not resolved.exists():
        return "names no file or directory"
    if fragment and resolved.is_file() and resolved.suffix == ".md" and fragment not in anchors(resolved.read_text()):
        return f"names no heading of {resolved.relative_to(root.resolve())}"
    return None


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


def language_of(info: str) -> str:
    """The language a fence's info string names by its first word, as
    LANGUAGES spells it, or the word itself: `rust,ignore` is Rust."""
    word = re.split(r"[,\s{]", info.strip().lower(), maxsplit=1)[0]
    return LANGUAGES.get(word, word)


def blocks(text: str) -> list[tuple[int, str, list[str], str | None]]:
    """Each fenced block of a page: the line it opens on, its language, its
    lines, and the file the marker before it names, if one does, or
    `not run: <why>` where a marker says it is not run."""
    found = []
    lines = text.splitlines()
    index, marker = 0, None
    while index < len(lines):
        line = lines[index]
        named = MARKER.match(line)
        unrun = not_run(line)
        opened = FENCE.match(line)
        if named:
            marker = named.group(1)
        elif unrun is not None:
            marker = f"{NOT_RUN} {unrun}"
        elif opened:
            fence, language = opened.group(1), language_of(opened.group(2))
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


def crate_of(shown: str) -> str | None:
    """The crate directory whose README `shown` is, or None."""
    parts = shown.split("/")
    if len(parts) == 3 and parts[0] in ("crates", "standalone") and parts[2] == README:
        return f"{parts[0]}/{parts[1]}"
    return None


def package_of(shown: str) -> str | None:
    """The TypeScript package directory whose README `shown` is, or None."""
    parts = shown.split("/")
    if len(parts) == 4 and parts[:2] == ["packages", "ts"] and parts[3] == README:
        return f"packages/ts/{parts[2]}"
    return None


def names(listed: str) -> list[str]:
    """The names a `{ … }` of an export gives: each `as` name, without
    `type`."""
    return [words[-1] for words in listings(listed)]


def taken(listed: str) -> list[str]:
    """The names a `{ … }` of an import takes of its module: each as the
    module names it, before its `as`."""
    return [words[0] for words in listings(listed)]


def listings(listed: str) -> list[list[str]]:
    """The words of each name a `{ … }` lists, without `type`."""
    found = []
    for item in listed.split(","):
        words = re.sub(r"//.*|/\*.*?\*/", "", item, flags=re.S).split()
        if words and words[0] == "type":
            words = words[1:]
        if words:
            found.append(words)
    return found


def exported(source: pathlib.Path, seen: set[pathlib.Path] | None = None) -> set[str]:
    """The names a TypeScript module exports, through each module it
    re-exports whole."""
    seen = set() if seen is None else seen
    if source in seen or not source.is_file():
        return set()
    seen.add(source)
    text = source.read_text()
    found = set(EXPORT_NAMED.findall(text)) | set(EXPORT_SPACE.findall(text))
    for listed in EXPORT_LIST.findall(text):
        found.update(names(listed))
    for module in EXPORT_STAR.findall(text):
        target = (source.parent / module)
        target = target.with_suffix(".ts") if target.suffix in (".js", "") else target
        found |= exported(target, seen)
    return found


def packages(root: pathlib.Path) -> dict[str, pathlib.Path]:
    """Each TypeScript package of the repository by its name, with its
    directory."""
    found = {}
    for manifest in root.glob("packages/ts/*/package.json"):
        name = re.search(r'"name"\s*:\s*"([^"]+)"', manifest.read_text())
        if name:
            found[name.group(1)] = manifest.parent
    return found


def entry(directory: pathlib.Path, subpath: str) -> pathlib.Path:
    """The source a package's entry point is built from: `src/index.ts`,
    or `src/<subpath>.ts` for a subpath export."""
    return directory / "src" / (f"{subpath}.ts" if subpath else "index.ts")


def import_findings(shown: str, number: int, body: list[str], root: pathlib.Path) -> list[str]:
    """Each name an example imports from a package of the repository that
    the package does not export, or why it cannot be checked."""
    imports = IMPORT.findall("\n".join(body))
    if not imports:
        return [f"{shown}:{number}: an example that imports nothing of a package names no file it is taken from"]
    known, findings = packages(root), []
    for listed, module in imports:
        name, _, subpath = module.partition("/")[2].partition("/")
        package = f"@nightworksio/{name}"
        if package not in known:
            findings.append(f"{shown}:{number}: {package} is no package of the repository")
            continue
        source = entry(known[package], subpath)
        if not source.is_file():
            findings.append(f"{shown}:{number}: {module} has no source at {source.relative_to(root)}")
            continue
        missing = [one for one in taken(listed) if one not in exported(source)]
        findings.extend(f"{shown}:{number}: {module} exports no {one}" for one in missing)
    return findings


def unmarked_findings(shown: str, number: int, language: str, body: list[str],
                      root: pathlib.Path) -> list[str]:
    """What an example with no marker must answer to, by the page it is on."""
    if language not in CHECKED:
        return []
    crate = crate_of(shown)
    if crate and language == "rust":
        lib = root / crate / "src" / "lib.rs"
        if lib.is_file() and holds(body, source_lines(lib)):
            return []
        return [f"{shown}:{number}: the example is not a run of the lines of {crate}/src/lib.rs"]
    if package_of(shown) and language in ("ts", "js"):
        return import_findings(shown, number, body, root)
    if teaching(shown) or crate:
        return [f"{shown}:{number}: a {language} example names no file it is taken from"]
    return []


def snippet_findings(page: pathlib.Path, root: pathlib.Path = ROOT) -> list[str]:
    """Each example of `page` that names no file, or is not a run of it."""
    shown = page.relative_to(root).as_posix()
    findings = []
    for number, language, body, marker in blocks(page.read_text()):
        if marker is None:
            findings.extend(unmarked_findings(shown, number, language, body, root))
            continue
        if marker.startswith(NOT_RUN):
            if not marker.removeprefix(NOT_RUN).strip():
                findings.append(f"{shown}:{number}: an example not run says no reason why")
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


# What tsc says of a name an example leaves to its reader: that it cannot
# find it, in words of their own for one of a browser, `document`. Anything
# else is a finding.
LEFT_TO_THE_READER = {"TS2304", "TS2552", "TS2580", "TS2582", "TS2584", "TS18004"}
# The module a release builds with wasm-bindgen, which has no source to
# check against: an example takes it as it is.
BUILT = "declare module '@nightworksio/lunarlight-wasm';\n"
DIAGNOSTIC = re.compile(r"^(?P<file>[^(\s]+)\((?P<line>\d+),(?P<column>\d+)\): error (?P<code>TS\d+): (?P<text>.*)$")


def typescript_examples(root: pathlib.Path = ROOT) -> list[tuple[str, int, list[str]]]:
    """Each TypeScript or JavaScript example with no marker, with its page
    and the line its fence opens on."""
    found = []
    for page in pages(root):
        shown = page.relative_to(root).as_posix()
        for number, language, body, marker in blocks(page.read_text()):
            if marker is None and language in ("ts", "js"):
                found.append((shown, number, body))
    return found


def module_name(shown: str, number: int) -> str:
    """The file an example is written into: its page and its line."""
    return re.sub(r"[^A-Za-z0-9]+", "-", shown).strip("-") + f"-{number}.mts"


def subpaths(root: pathlib.Path) -> dict[str, list[str]]:
    """Each subpath a package exports, such as `/vendors`, by its name, with
    the source it is built from; one with none, its `package.json`, is not
    code."""
    found = {}
    for name, directory in packages(root).items():
        manifest = json.loads((directory / "package.json").read_text())
        exports = manifest.get("exports")
        for key in exports if isinstance(exports, dict) else []:
            source = entry(directory, key[2:])
            if key.startswith("./") and "*" not in key and source.is_file():
                found[f"{name}/{key[2:]}"] = [str(source)]
    return found


def types_config(root: pathlib.Path, modules: list[str]) -> dict:
    """A tsconfig for the examples: the workspace's, with its packages'
    sources by their names, and without what only a package's own source
    is held to."""
    workspace = root / "packages" / "ts"
    return {
        "extends": str(workspace / "tsconfig.json"),
        "compilerOptions": {
            "noUnusedLocals": False,
            "noUnusedParameters": False,
            "declaration": False,
            # A reader's code reads `process.env.NAME` as Node's own docs do.
            "noPropertyAccessFromIndexSignature": False,
            "isolatedDeclarations": False,
            "typeRoots": [str(workspace / "node_modules" / "@types")],
            "paths": {
                **subpaths(root),
                "@nightworksio/lunarlight-forge/family/*": [str(workspace / "forge/src/family/*.ts")],
                "@nightworksio/lunarlight-*": [str(workspace / "*/src/index.ts")],
            },
        },
        "files": modules,
        "include": [],
    }


def type_findings(root: pathlib.Path = ROOT, tsc: pathlib.Path | None = None) -> list[str]:
    """Each thing tsc finds wrong in an example, at its page's line."""
    examples = typescript_examples(root)
    if not examples:
        return []
    tsc = tsc or root / "packages" / "ts" / "node_modules" / ".bin" / "tsc"
    if not tsc.is_file():
        return [f"{tsc.relative_to(root) if tsc.is_relative_to(root) else tsc} is no tsc: install packages/ts first"]
    with tempfile.TemporaryDirectory(prefix="docs-examples-") as directory:
        place = pathlib.Path(directory)
        at: dict[str, tuple[str, int]] = {}
        for shown, number, body in examples:
            name = module_name(shown, number)
            at[name] = (shown, number)
            (place / name).write_text("\n".join(body) + "\nexport {};\n")
        (place / "built.d.ts").write_text(BUILT)
        (place / "tsconfig.json").write_text(json.dumps(types_config(root, [*sorted(at), "built.d.ts"])))
        ran = subprocess.run([str(tsc), "--noEmit", "--pretty", "false", "-p", str(place)],
                             cwd=place, capture_output=True, text=True, check=False)
    return read_tsc(ran.stdout + ran.stderr, ran.returncode, at)


def read_tsc(output: str, code: int, at: dict[str, tuple[str, int]]) -> list[str]:
    """What tsc said, each at the page and line of the example it is of."""
    findings, left, said_any = [], False, False
    for line in output.splitlines():
        said = DIAGNOSTIC.match(line.strip())
        if not said:
            # tsc says why on the lines after, indented: they go with
            # what they explain, unless that was left to the reader.
            if line.startswith(" ") and findings and not left:
                findings[-1] += f" {line.strip()}"
            elif line.strip() and not line.startswith(" "):
                findings.append(f"tsc: {line.strip()}")
            continue
        said_any = True
        left = said["code"] in LEFT_TO_THE_READER
        if left:
            continue
        name = pathlib.Path(said["file"]).name
        if name not in at:
            findings.append(f"{said['file']}:{said['line']}: {said['code']} {said['text']}")
            continue
        shown, number = at[name]
        findings.append(f"{shown}:{number + int(said['line'])}: {said['code']} {said['text']}")
    if code != 0 and not said_any and not findings:
        findings.append(f"tsc ended with {code} and said nothing of an example")
    return findings


def main() -> int:
    found = type_findings() if sys.argv[1:] == ["--types"] else findings()
    for finding in found:
        print(f"::error::{finding}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
