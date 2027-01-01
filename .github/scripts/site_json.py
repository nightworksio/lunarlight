#!/usr/bin/env python3
"""Writes site.json, what Lunarlight says of itself for its site, from the
sources, and checks it: .github/scripts/site_json.py

    site_json.py check                    writes it in memory, holds it to
                                          schemas/site.schema.json and to
                                          its references, and says what
                                          words for readers are missing
    site_json.py write <file> [--tag T] [--files DIR]
                                          the same, written to <file>, in
                                          the repository or a directory for
                                          temporary files: a release names
                                          its tag and the directory of the
                                          files it attaches

.docs/spec/site-json.md says where each field is read from. Nothing is
read from schemas/site.example.json, and no list of modules is kept here:
each comes from the arch table's rows, the crates' manifests, `.docs/`,
the bindings' manifests and the packages, and each example's text from
`git show` at the commit. What only people write, the hosts' offers and the
words of the vocabulary, is in `.github/site/`.

A broken reference, a module the site cannot place or a file no kind names
is a problem, and the command exits 1. A word for readers that nobody has
written yet, a `plain`, a `goal` or a `says`, is listed and fails nothing.
It needs Python 3.11 or later and nothing else: the schema is checked by
the small validator of site_schema.py, which refuses a keyword it does not
know rather than pass it by."""
import hashlib
import json
import os
import pathlib
import posixpath
import re
import subprocess
import sys
import tempfile
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
# The slugs and blocks docs.py reads pages by, and the schema's check, kept
# apart as it is long: both found by the path set just above.
import docs  # noqa: E402
from site_schema import validate  # noqa: E402

PREFIX = "lunarlight-"
SCHEMA = "schemas/site.schema.json"
VOCABULARY = ".github/site/vocabulary.json"
HOSTS = ".github/site/hosts.json"
TABLE = "crates/lunarlight-arch/src/table.rs"
ROWS = "crates/lunarlight-arch/src/table/rows"
TABLES = "crates/lunarlight-arch/tables.json"
AREAS = ".docs/components"
# Moth's area is its README, as each component area is a page of its own.
MOTH_AREA = ".docs/moth/README.md"
# The layer of the programs a project runs, beside the kit's and Moth's.
TOOLS = "Tools"
# The languages docs.py checks an example in, as the site names them.
EXAMPLE_LANGUAGES = {"rust": "rust", "php": "php", "ts": "ts", "js": "ts"}
# What a page's directory makes its section, where its front matter names
# none. A page anywhere else names its own.
SECTIONS = {"start": "start", "guides": "tasks", "moth": "moth", "spec": "contribute",
            "adr": "contribute"}
# What `pages` leaves out on purpose: the plans, and the indexes that list
# pages, which the site's own menus are.
UNLISTED = ("todo",)
INDEXES = (".docs/README.md", ".docs/components/README.md", ".docs/adr/README.md", MOTH_AREA)
# A binding's features that are no component of the module's own.
LAYER_WORDS = {"default", "base", "values", "engines", "edges", "proof"}
# The files a release attaches, by their names, and what each is for.
FILES = [
    (re.compile(r"^php_lunarlight-v[^_]+_php(?P<php>\d+\.\d+)-(?P<rest>[a-z0-9_]+-[a-z]+-[a-z]+(?:-zts)?)\.zip$"),
     "php-ext", lambda m: f"php{m['php']}-{m['rest']}"),
    (re.compile(r"^lunarlight-wasm-v.+\.tar\.gz$"), "wasm", lambda m: "any"),
    (re.compile(r"^CLunarlight\.xcframework\.zip$"), "swift", lambda m: "apple"),
    (re.compile(r"^CLunarlight\.artifactbundle\.zip$"), "swift", lambda m: "linux"),
    (re.compile(r"^lunarlight-v.+\.spdx\.json$"), "sbom", lambda m: "any"),
    (re.compile(r"^lunarlight-proof-v.+\.tar\.gz$"), "proof", lambda m: "any"),
    (re.compile(r"^lunarlight-docs-v.+\.tar\.gz$"), "docs", lambda m: "any"),
]
# What the release attaches that is no file of the site's: the file itself.
NOT_LISTED = {"site.json"}
MANIFEST = "Cargo.toml"


class Problems(list):
    """What is wrong, each a line; and what is only missing, apart."""

    def __init__(self):
        super().__init__()
        self.notes: list[str] = []


# The sources.

def text(root: pathlib.Path, path: str) -> str:
    return (root / path).read_text()


def kebab(name: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "-", name).lower()


def short(crate: str) -> str:
    return crate.removeprefix(PREFIX)


def front_matter(page: str) -> dict[str, str]:
    """The `key: value` lines between a first line of `---` and the next."""
    lines = page.splitlines()
    if not lines or lines[0].strip() != "---":
        return {}
    found = {}
    for line in lines[1:]:
        if line.strip() == "---":
            return found
        key, _, value = line.partition(":")
        found[key.strip()] = value.strip().strip('"')
    return {}


def title(page: str) -> str | None:
    for line in page.splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    return None


def without_comments(source: str) -> str:
    return "\n".join(re.sub(r"//.*$", "", line) for line in source.splitlines())


def items(body: str) -> list[str]:
    """The items of a Rust array, split at its commas of depth 0."""
    depth, start, found = 0, 0, []
    for at, char in enumerate(body):
        if char in "([{":
            depth += 1
        elif char in ")]}":
            depth -= 1
        elif char == "," and depth == 0:
            found.append(body[start:at])
            start = at + 1
    found.append(body[start:])
    return [item for item in found if item.strip()]


ROW = re.compile(r'(core|ambient|adapter|backend|harness|Row::new)\(\s*("lunarlight[a-z0-9-]*"|[A-Z_]+)'
                 r'(?:\s*,\s*Layer::(\w+))?(?:\s*,\s*(Role::\w+|"lunarlight[a-z0-9-]*"))?', re.S)


def constants(source: str) -> dict[str, str]:
    """The table's constants that name a crate, such as `BRIDGE`."""
    return dict(re.findall(r'(?:pub )?const ([A-Z_]+): &str = "(lunarlight[a-z0-9-]*)";', source))


def rows(root: pathlib.Path, names: dict[str, str]) -> list[dict]:
    """Each row of the arch table: its crate, layer, role, what it adapts and its rank."""
    found = []
    for path in sorted((root / ROWS).glob("*.rs")):
        if path.name == "tests.rs":
            continue
        source = without_comments(path.read_text())
        array = re.search(r"&\[Component\]\s*=\s*&\[(.*)\];", source, re.S)
        if array is not None:
            found += [row for row in (table_row(item, names) for item in items(array.group(1))) if row is not None]
    return found


def table_row(item: str, names: dict[str, str]) -> dict | None:
    """One item of a rows file as a row, or None where it is no row."""
    row = ROW.search(item)
    if row is None:
        return None
    role, of = row_role(row, item, names)
    ranked = re.match(r"\s*at\(\s*(\d+)", item) or re.search(r"\brank:\s*(\d+)", item)
    return {"crate": names.get(row.group(2), row.group(2).strip('"')), "layer": row.group(3) or "Harnesses",
            "role": role, "of": of, "rank": int(ranked.group(1)) if ranked else 0}


def row_role(row: re.Match, item: str, names: dict[str, str]) -> tuple[str, str | None]:
    """A row's role and the crate it adapts, by the constructor that wrote
    it. A backend carries out a crate's port as an adapter does, so it is
    one here."""
    kind = row.group(1)
    if kind in ("adapter", "backend"):
        return "adapter", row.group(4).strip('"')
    if kind == "harness":
        return "host", None
    if kind != "Row::new":
        return "core", None
    adapted = re.search(r'Role::(?:Adapter|Backend)\s*\{\s*of:\s*(?:"([^"]+)"|([A-Z_]+))', item)
    if adapted:
        return "adapter", adapted.group(1) or names.get(adapted.group(2))
    return ("tooling" if "Role::Tooling" in item else "host"), None


def table(root: pathlib.Path) -> dict:
    """What `table.rs` says of the layers: their order, labels, groups and the hosts' targets."""
    source = without_comments(text(root, TABLE))
    enum = re.search(r"pub enum Layer \{(.*?)\n\}", source, re.S).group(1)
    order = re.findall(r"^\s{4}(\w+),", enum, re.M)
    kit = re.findall(r"\(Layer::(\w+), \"\w+\"\)", re.search(r"LAYER_FEATURES[^=]*=\s*&\[(.*?)\];", source, re.S).group(1))
    framework = re.findall(r"Layer::(\w+)", re.search(r"pub const FRAMEWORK[^=]*=\s*&\[(.*?)\];", source, re.S).group(1))
    labels = dict(re.findall(r"layer: Layer::(\w+),\s*label: \"([^\"]+)\"", source))
    targets = dict(re.findall(r'\("(lunarlight-[a-z0-9-]+)", "([a-z0-9-]+)"\)', re.search(r"pub const TARGETS[^=]*=\s*&\[(.*?)\];", source, re.S).group(1)))
    return {"order": order, "kit": kit, "framework": framework, "labels": labels,
            "targets": targets, "names": constants(source)}


def manifest_path(root: pathlib.Path, crate: str) -> pathlib.Path | None:
    for base in ("crates", "standalone"):
        path = root / base / crate / MANIFEST
        if path.exists():
            return path
    return None


def feature_comments(manifest: str) -> dict[str, str]:
    """Each feature's comment: the lines of `#` right above it."""
    found, inside, pending = {}, False, []
    for line in manifest.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            inside, pending = stripped == "[features]", []
        elif not inside:
            continue
        elif stripped.startswith("#"):
            pending.append(stripped.lstrip("#").strip())
        elif "=" in stripped and not stripped.startswith('"'):
            key = stripped.split("=", 1)[0].strip()
            if pending:
                found[key] = " ".join(part for part in pending if part)
            pending = []
        elif not stripped:
            pending = []
    return found


def sections(pages_: dict[str, str], path: str) -> list[dict]:
    """The `## ` sections of a page, each with its slug, text and blocks."""
    lines = pages_[path].splitlines()
    heads = [(at, line[3:].strip()) for at, line in enumerate(lines) if line.startswith("## ")]
    found = []
    for k, (at, head) in enumerate(heads):
        end = heads[k + 1][0] if k + 1 < len(heads) else len(lines)
        body = "\n".join(lines[at:end])
        found.append({"page": path, "head": head, "slug": docs.slug(head), "text": body,
                      "blocks": docs.blocks(body)})
    return found


def load(root: pathlib.Path = ROOT, commit: str = "HEAD") -> dict:
    """Everything the file is made from, read once."""
    git = lambda *args: subprocess.run(["git", "-C", str(root), *args], capture_output=True,
                                       text=True, check=True).stdout
    arch = table(root)
    names = {**arch["names"], "UMBRELLA": "lunarlight"}
    manifests = {}
    for row in rows(root, names):
        path = manifest_path(root, row["crate"])
        if path is not None:
            manifests[row["crate"]] = {"text": path.read_text(), "dir": path.parent.relative_to(root).as_posix()}
    areas = sorted(p.relative_to(root).as_posix() for p in (root / AREAS).glob("*.md") if p.name != "README.md")
    pages = {p.relative_to(root).as_posix(): p.read_text() for p in sorted((root / ".docs").rglob("*.md"))}
    features = {}
    for binding in ("bindings/wasm", "bindings/php", "bindings/c", "bindings/python", "bindings/wit", "crates/lunarlight"):
        features[binding] = tomllib.loads(text(root, f"{binding}/{MANIFEST}")).get("features", {})
    swift = {directory: f"Lunarlight{name}" for name, directory in
             re.findall(r'component\("(\w+)", in: "([\w-]+)"', text(root, "packages/swift/Package.swift"))}
    sha = git("rev-parse", commit).strip()
    workspace = tomllib.loads(text(root, MANIFEST))["workspace"]
    return {
        "root": root, "commit": sha, "date": git("log", "-1", "--format=%cI", sha).strip(),
        "version": workspace["package"]["version"], "repository": workspace["package"]["repository"],
        "members": workspace["members"],
        "arch": arch, "rows": rows(root, names), "tables": json.loads(text(root, TABLES)),
        "manifests": manifests, "areas": areas, "pages": pages,
        "area_index": text(root, f"{AREAS}/README.md"), "docs_index": text(root, ".docs/README.md"),
        "features": features, "swift": swift,
        "packages": {language: sorted(p.name for p in (root / "packages" / language).iterdir() if p.is_dir())
                     for language in ("ts", "python", "go", "swift", "jvm")},
        "ts_names": {p.parent.name: json.loads(p.read_text())["name"] for p in (root / "packages/ts").glob("*/package.json")},
        "python_names": {p.parent.name: tomllib.loads(p.read_text())["project"]["name"]
                         for p in (root / "packages/python").glob("*/pyproject.toml")},
        "manifest_files": {language: {p.parent.name for p in (root / "packages" / language).glob(f"*/{name}")}
                           for language, name in (("go", "doc.go"), ("swift", "Component.swift"), ("jvm", "build.gradle"))},
        "vectors": {d.name: sum(1 for _ in d.rglob("*.json")) for d in (root / "vectors").iterdir() if d.is_dir()},
        "vocabulary": json.loads(text(root, VOCABULARY)),
        "hosts": json.loads(text(root, HOSTS))["hosts"],
        "release_registries": release_registries(text(root, ".github/workflows/release.yml")),
        "show": shown(git, sha),
        "git": git,
    }


def shown(git, sha: str):
    """A file's text at the commit, each asked of git once."""
    cache: dict[str, str] = {}

    def show(path: str) -> str:
        if path not in cache:
            cache[path] = git("show", f"{sha}:{path}")
        return cache[path]
    return show


def release_registries(workflow: str) -> set[str]:
    """The registries `release.yml` publishes to, as its `registries` input names them."""
    found = re.search(r"registries:[ \t]*\n[ \t]*description: The registries published to, of ([^;\n]+);", workflow)
    if found is None:
        return set()
    return set(re.findall(r"[a-z]+", found.group(1).replace(" and ", " "))) - {"of", "space", "separated"}


# What the file says of each part.

def layers(src: dict, problems: Problems) -> list[dict]:
    arch, says = src["arch"], src["vocabulary"]["layers"]
    placed = arch["kit"] + arch["framework"] + [TOOLS]
    found = []
    for layer in placed:
        label = arch["labels"].get(layer)
        if label is None:
            problems.append(f"layer {layer}: SPEC's parts give it no label")
            continue
        name = re.sub(r"^L\d+ ", "", label)
        entry = {"id": kebab(layer), "name": name[:1].upper() + name[1:], "rank": arch["order"].index(layer),
                 "group": layer_group(arch, layer)}
        if entry["id"] in says:
            entry["says"] = says[entry["id"]]
        else:
            problems.notes.append(f"layer {entry['id']} has no `says` in {VOCABULARY}")
        found.append(entry)
    return found


def layer_group(arch: dict, layer: str) -> str:
    """Whose a layer is: the kit's, Moth's, or the tools'."""
    if layer in arch["kit"]:
        return "kit"
    if layer in arch["framework"]:
        return "moth"
    return "tools"


def areas(src: dict, problems: Problems) -> list[dict]:
    order = list(dict.fromkeys(re.findall(r"\]\(([a-z-]+)\.md\)", src["area_index"])))
    found = []
    for path in src["areas"] + [MOTH_AREA]:
        page = src["pages"][path]
        matter = front_matter(page)
        area_id = "moth" if path == MOTH_AREA else pathlib.PurePosixPath(path).stem
        name = matter.get("name") or title(page)
        if not name:
            problems.append(f"{path}: an area page with no name and no title")
            continue
        entry = {"id": area_id, "name": name, "docs": path}
        if matter.get("goal"):
            entry["goal"] = matter["goal"]
        else:
            problems.notes.append(f"area {area_id} has no `goal` in the front matter of {path}")
        entry["order"] = order.index(area_id) if area_id in order else len(order)
        found.append(entry)
    return sorted(found, key=lambda area: (area["order"], area["id"]))


def metadata(manifest: dict) -> dict:
    return manifest["data"].get("package", {}).get("metadata", {}).get("lunarlight", {})


def role(row: dict) -> str:
    """The site's word for a row's role: no crate is called a host, as `hosts` says which are."""
    if row["role"] in ("core", "adapter"):
        return row["role"]
    if row["layer"] == TOOLS:
        return "tool"
    if row["layer"] == "MothDerive":
        return "macro"
    return "runtime-glue"


def module_docs(name: str, crate: str, row: dict, declared: str | None,
                all_sections: list[dict]) -> tuple[str, dict | None, bool] | None:
    """Where a module's docs are: the page and anchor, the section, and
    whether the section is its own. A declared page comes first; else the
    section headed by its name; else, for an adapter, the section of its
    component's page that names it, or the component's own."""
    if declared:
        path, _, anchor = declared.partition("#")
        section = next((s for s in all_sections if s["page"] == path and s["slug"] == anchor), None) if anchor else None
        return declared, section, False
    own = next((s for s in all_sections if s["slug"] == name or s["head"].strip("`") == name), None)
    if own is not None:
        return f"{own['page']}#{own['slug']}", own, True
    if row["role"] == "adapter":
        parent = next((s for s in all_sections if s["slug"] == short(row["of"])), None)
        if parent is not None:
            named = [s for s in all_sections if s["page"] == parent["page"]
                     and (f"`{name}`" in s["text"] or crate in s["text"])]
            chosen = named[0] if named else parent
            return f"{chosen['page']}#{chosen['slug']}", chosen, False
    return None


CFG_TEST = re.compile(r"^\s*#\[cfg\(test\)\]\s*$")


def in_test_module(lines: list[str], first: int, last: int) -> bool:
    """Whether lines `first` to `last`, from 1, are inside a `#[cfg(test)]` module."""
    for at, line in enumerate(lines):
        if not CFG_TEST.match(line):
            continue
        opened = next((k for k in range(at + 1, min(at + 4, len(lines))) if re.match(r"^\s*(pub(\([^)]*\))? )?mod \w+ \{", lines[k])), None)
        if opened is None:
            continue
        depth, end = 0, None
        for k in range(opened, len(lines)):
            depth += lines[k].count("{") - lines[k].count("}")
            if depth == 0:
                end = k
                break
        if end is not None and opened + 1 <= first and last <= end + 1:
            return True
    return False


def is_test(path: str, lines: list[str], first: int, last: int) -> bool:
    """Whether an example is cut from a test, by the repository's conventions."""
    parts = path.split("/")
    name = parts[-1]
    if any(part in ("tests", "test", "__tests__") for part in parts[:-1]):
        return True
    if name == "tests.rs" or re.search(r"(_test\.go|Test\.php|\.test\.[cm]?[jt]sx?|_test\.py|Tests\.swift|Test\.java|Test\.kt)$", name):
        return True
    if re.match(r"test_.*\.py$", name):
        return True
    return name.endswith(".rs") and in_test_module(lines, first, last)


def locate(block: list[str], source: list[str], rust: bool) -> tuple[int, int] | None:
    """The 1-based lines of `source` that `block` is a run of, as docs.py reads a run."""
    numbered = [(at, docs.normal(line, rust)) for at, line in enumerate(source, 1)]
    numbered = [(at, ways) for at, ways in numbered if ways is not None]
    wanted = [line.strip() for line in block]
    while wanted and not wanted[-1]:
        wanted.pop()
    if not wanted:
        return None
    for start in range(len(numbered) - len(wanted) + 1):
        if all(line in numbered[start + k][1] for k, line in enumerate(wanted)):
            return numbered[start][0], numbered[start + len(wanted) - 1][0]
    return None


def examples(src: dict, name: str, crate_dir: str, blocks: list, own: bool, problems: Problems) -> dict:
    found: dict[str, list] = {}
    for _, language, body, marker in blocks:
        lang = EXAMPLE_LANGUAGES.get(language)
        if not lang or not marker or marker.startswith("not run"):
            continue
        if not own and not marker.startswith(f"{crate_dir}/"):
            continue
        try:
            source = src["show"](marker).splitlines()
        except subprocess.CalledProcessError:
            problems.append(f"{name}: an example from {marker}, which is not at the commit")
            continue
        at = locate(body, source, marker.endswith(".rs"))
        if at is None:
            problems.notes.append(f"{name}: an example is no run of {marker}, which docs.py says")
            continue
        ref = f"{marker}#L{at[0]}-L{at[1]}"
        if any(example["from"] == ref for example in found.get(lang, [])):
            continue
        code = "".join(line + "\n" for line in source[at[0] - 1:at[1]])
        found.setdefault(lang, []).append({"from": ref, "code": code, "test": is_test(marker, source, *at)})
    return found


def carried(features: dict, name: str, modules: set[str]) -> list[str] | None:
    """Whether a binding carries `name`, and its own features that add to it."""
    if name not in features:
        return None
    return sorted(feature for feature, on in features.items()
                  if feature not in LAYER_WORDS and feature not in modules and feature != name and name in on)


def languages(src: dict, name: str, crate: str, crate_dir: str, own_publish: bool, modules: set[str]) -> dict:
    feats = src["features"]
    rust = {"carrier": "crate", "package": crate}
    member = crate_dir.startswith("crates/")
    if member and own_publish:
        rust["registry"] = "crates"
    found = {"rust": [rust]}
    if name in feats["crates/lunarlight"]:
        found["rust"].append({"carrier": "umbrella", "package": "lunarlight", "registry": "crates"})
    ts = sorted(directory for directory in src["ts_names"]
                if directory == name or (directory.startswith(f"{name}-") and directory not in modules))
    if ts:
        found["ts"] = [{"carrier": "package", "package": src["ts_names"][d], "registry": "npm"} for d in ts]

    def add(language, binding, entry):
        adds = carried(feats[binding], name, modules)
        if adds is not None:
            if adds:
                entry["with"] = adds
            found.setdefault(language, []).append(entry)

    add("wasm", "bindings/wasm", {"carrier": "module", "package": "@nightworksio/lunarlight-wasm", "registry": "npm"})
    add("php", "bindings/php", {"carrier": "ext", "package": "nightworksio/ext-lunarlight", "registry": "packagist"})
    packaged = own_packages(src, name)
    if "python" in packaged:
        found["python"] = packaged.pop("python")
    add("python", "bindings/python", {"carrier": "native", "package": "lunarlight-native", "registry": "pypi"})
    found.update(packaged)
    add("c", "bindings/c", {"carrier": "abi", "package": "lunarlight-c"})
    add("wit", "bindings/wit", {"carrier": "component", "package": "lunarlight-wit"})
    return found


def own_packages(src: dict, name: str) -> dict:
    """The packages of a language of its own that carry a module: Python's, Go's, Swift's and the JVM's."""
    found = {}
    if name in src["python_names"]:
        found["python"] = [{"carrier": "package", "package": src["python_names"][name], "registry": "pypi"}]
    if name in src["manifest_files"]["go"]:
        found["go"] = [{"carrier": "package", "package": f"github.com/nightworksio/lunarlight-go/{name}", "registry": "go"}]
    if name in src["manifest_files"]["swift"] and name in src["swift"]:
        found["swift"] = [{"carrier": "package", "package": src["swift"][name], "registry": "swift"}]
    if name in src["manifest_files"]["jvm"]:
        found["jvm"] = [{"carrier": "package", "package": f"lunarlight-{name}", "registry": "maven"}]
    return found


def modules(src: dict, problems: Problems) -> list[dict]:
    arch = src["arch"]
    placed = set(arch["kit"] + arch["framework"] + [TOOLS])
    chosen = [row for row in src["rows"] if row["layer"] in placed]
    names = {short(row["crate"]) for row in chosen}
    all_sections = [s for path in src["areas"] for s in sections(src["pages"], path)]
    moth_sections: dict[str, list[dict]] = {}
    found = []
    for row in chosen:
        entry = module(src, row, names, (all_sections, moth_sections), problems)
        if entry is not None:
            found.append(entry)
    for entry in found:
        if entry["examples"] and all(e["test"] for exs in entry["examples"].values() for e in exs):
            problems.notes.append(f"module {entry['name']}: every example of it is cut from a test")
    # A page shows Rust or Go code first; a module with neither has a page
    # with no code on it, so the list says which to write an example for.
    codeless = [entry["name"] for entry in found
                if not (entry["examples"].get("rust") or entry["examples"].get("go"))]
    if codeless:
        problems.notes.append(f"{len(codeless)} modules have no example in Rust or Go: {' '.join(codeless)}")
    return found


def module(src: dict, row: dict, names: set[str], known: tuple[list[dict], dict], problems: Problems) -> dict | None:
    """What the file says of one row's module, or None where it cannot say it, which is a problem."""
    crate, name = row["crate"], short(row["crate"])
    manifest = src["manifests"].get(crate)
    if manifest is None:
        problems.append(f"{name}: the arch table places {crate}, which has no manifest")
        return None
    manifest.setdefault("data", tomllib.loads(manifest["text"]))
    package = manifest["data"]["package"]
    description = package.get("description")
    if not description:
        problems.append(f"{name}: its manifest has no description")
        return None
    meta = metadata(manifest)
    placed = module_place(src, row, meta.get("docs"), known, problems)
    if placed is None:
        return None
    doc, area, blocks, own = placed
    entry = {"name": name, "crate": crate, "layer": kebab(row["layer"]), "rank": row["rank"],
             "area": area, "role": role(row)}
    if row["role"] == "adapter":
        entry["adapterOf"] = short(row["of"])
    entry["description"] = description
    if meta.get("plain"):
        entry["plain"] = meta["plain"]
    else:
        problems.notes.append(f"module {name} has no `plain` in its manifest's [package.metadata.lunarlight]")
    own_publish = package.get("publish", True) is not False
    entry.update({"needs": needs(manifest["data"]), "features": module_features(manifest),
                  "languages": languages(src, name, crate, manifest["dir"], own_publish, names),
                  "docs": doc, "examples": examples(src, name, manifest["dir"], blocks, own, problems),
                  "vectors": src["vectors"].get(name, 0)})
    return entry


def module_place(src: dict, row: dict, declared: str | None, known: tuple[list[dict], dict],
                 problems: Problems) -> tuple[str, str, list, bool] | None:
    """Where a module's docs are, its area, the blocks its examples are read
    from and whether the section is its own; or None, which is a problem.
    `known` is the areas' sections, and those of each page a manifest
    names, kept as each is read."""
    areas_, moth_sections = known
    crate, name = row["crate"], short(row["crate"])
    if declared and not declared_docs(src, name, declared, moth_sections, problems):
        return None
    located = module_docs(name, crate, row, declared,
                          moth_sections[declared.partition("#")[0]] if declared else areas_)
    if located is None:
        problems.append(f"{name}: no area page has a section of its own, and its manifest names no `docs`")
        return None
    doc, section, own = located
    page = doc.partition("#")[0]
    area = page_area(page)
    if area is None:
        problems.append(f"{name}: its docs {doc} are on no area's page")
        return None
    blocks = section["blocks"] if section is not None else docs.blocks(src["pages"][page])
    return doc, area, blocks, own


def declared_docs(src: dict, name: str, declared: str, moth_sections: dict, problems: Problems) -> bool:
    """Whether the docs a manifest names are a page, and a section of it
    where it names one; the page's sections are read once."""
    path, _, anchor = declared.partition("#")
    if path not in src["pages"]:
        problems.append(f"{name}: its docs {declared} are no page")
        return False
    if path not in moth_sections:
        moth_sections[path] = sections(src["pages"], path)
    if anchor and anchor not in docs.anchors(src["pages"][path]):
        problems.append(f"{name}: {path} has no section #{anchor}")
        return False
    return True


def page_area(page: str) -> str | None:
    """The area a page of docs is the page of: Moth's, a component area's, or none."""
    if page.startswith(".docs/moth/"):
        return "moth"
    if page.startswith(f"{AREAS}/"):
        return pathlib.PurePosixPath(page).stem
    return None


def dependencies(data: dict) -> dict:
    """A manifest's dependencies, those of each target's table with them."""
    found = dict(data.get("dependencies", {}))
    for target in data.get("target", {}).values():
        found.update(target.get("dependencies", {}))
    return found


def needs(data: dict) -> list[str]:
    """The modules a manifest always depends on: none it takes as optional."""
    return sorted({short(d) for d, v in dependencies(data).items()
                   if d.startswith(PREFIX) and not (isinstance(v, dict) and v.get("optional"))})


def module_features(manifest: dict) -> list[dict]:
    """A manifest's features, but `default`, each saying whether it is on by default and what its comment says."""
    comments = feature_comments(manifest["text"])
    declared = manifest["data"].get("features", {})
    default = set(declared.get("default", []))
    found = []
    for feature in declared:
        if feature == "default":
            continue
        entry = {"name": feature, "default": feature in default}
        if feature in comments:
            entry["description"] = comments[feature]
        found.append(entry)
    return found


def linked_pages(index: str) -> list[str]:
    """The pages the index of the docs links to, in its order, each once."""
    linked = []
    for target in re.findall(r"\]\(([^)#\s]+\.md)", index):
        path = posixpath.normpath(f".docs/{target}")
        if path not in linked:
            linked.append(path)
    return linked


def page_section(path: str, page: str) -> str | None:
    """The section a page names in its front matter, or the one its directory makes it."""
    parts = path.split("/")
    return front_matter(page).get("section") or (SECTIONS.get(parts[1]) if len(parts) > 2 else None)


def pages(src: dict, problems: Problems) -> list[dict]:
    linked = linked_pages(src["docs_index"])
    found = []
    for path, page in src["pages"].items():
        if path in INDEXES or path.split("/")[1] in UNLISTED or path.startswith(f"{AREAS}/"):
            continue
        section = page_section(path, page)
        if section is None:
            problems.append(f"{path}: no `section` in its front matter, and its directory gives none")
            continue
        heading = front_matter(page).get("title") or title(page)
        if not heading:
            problems.append(f"{path}: a page with no title")
            continue
        found.append({"path": path, "title": heading, "section": section,
                      "place": linked.index(path) if path in linked else len(linked)})
    ordered = []
    for section in ("start", "tasks", "moth", "how", "reference", "contribute"):
        within = sorted((p for p in found if p["section"] == section), key=lambda p: (p["place"], p["path"]))
        ordered += [{"path": p["path"], "title": p["title"], "section": section, "order": n}
                    for n, p in enumerate(within)]
    return ordered


def hosts(src: dict, problems: Problems) -> list[dict]:
    targets = src["arch"]["targets"]
    by_crate = {h["crate"]: h for h in src["hosts"]}
    wanted = [row["crate"] for row in src["rows"] if row["layer"] == "MothHosts" and row["role"] == "host"]
    problems += [f"{crate}: a host of the arch table with no offers in {HOSTS}" for crate in wanted if crate not in by_crate]
    found = []
    for host in src["hosts"]:
        crate = host["crate"]
        if crate not in wanted:
            problems.append(f"{crate}: offers in {HOSTS} for a crate that is no host")
            continue
        if crate not in targets:
            problems.append(f"{crate}: the arch table's TARGETS name no target for it")
            continue
        data = src["manifests"][crate].setdefault("data", tomllib.loads(src["manifests"][crate]["text"]))
        deps = dependencies(data)
        problems += [f"{crate}/{capability}: offers {name}, which it does not depend on"
                     for capability, offer in host["offers"].items() for name in offer.get("modules", [])
                     if PREFIX + name not in deps]
        found.append({"crate": crate, "module": short(crate), "name": host["name"], "runtime": host["runtime"],
                      "target": targets[crate], "docs": host["docs"], "offers": host["offers"]})
    return found


def release_files(directory: pathlib.Path | None, problems: Problems) -> list[dict]:
    if directory is None:
        return []
    found = []
    for path in sorted(directory.iterdir()):
        if not path.is_file() or path.name in NOT_LISTED:
            continue
        for pattern, kind, where in FILES:
            matched = pattern.match(path.name)
            if matched:
                found.append({"name": path.name, "kind": kind, "for": where(matched),
                              "sha256": hashlib.sha256(path.read_bytes()).hexdigest()})
                break
        else:
            problems.append(f"{path.name}: a file the release attaches that no kind names")
    return found


BREAKING_SUBJECT = re.compile(r"^\w+\((?P<scope>[a-z0-9-]+)\)!: (?P<text>.+)$")
BREAKING_FOOTER = re.compile(r"^BREAKING[ -]CHANGE: (?P<text>.+)$", re.M)


def breaking(log: str, names: set[str]) -> list[dict]:
    """The changes of a log of `%s%n%b%x00` that break a module's callers."""
    found = []
    for entry in log.split("\0"):
        lines = entry.strip("\n").split("\n")
        if not lines or not lines[0]:
            continue
        scope = re.match(r"^\w+\((?P<scope>[a-z0-9-]+)\)", lines[0])
        if scope is None or scope["scope"] not in names:
            continue
        subject = BREAKING_SUBJECT.match(lines[0])
        footers = BREAKING_FOOTER.findall("\n".join(lines[1:]))
        for said in footers or ([subject["text"]] if subject else []):
            found.append({"module": scope["scope"], "text": said})
    return found


def agree(src: dict, problems: Problems) -> None:
    """The rows as read here against `tables.json`, which the arch tests
    write from the same table: a row this reading gets wrong fails here, and
    so does one it does not see. An adapter of a lower layer's crate is
    written there by its layer, as a core crate is."""
    tables = src["tables"]
    layers = {row["crate"]: row["layer"] for row in src["rows"]}
    seen = {short(crate) for crate in layers}
    problems.extend(f"{name}: tables.json ranks it, and no row is read for it"
                    for name in sorted(tables["RANKS"]) if name not in seen)
    for row in src["rows"]:
        name = short(row["crate"])
        if row["layer"] not in src["arch"]["kit"] or row["role"] not in ("core", "adapter"):
            continue
        said = (tables["COMPONENTS"].get(name), tables["ADAPTERS"].get(name), tables["RANKS"].get(name))
        beside = row["role"] == "adapter" and layers.get(row["of"]) == row["layer"]
        read = (None if beside else row["layer"], short(row["of"]) if beside else None, row["rank"])
        if said != read:
            problems.append(f"{name}: the rows read as {read}, and tables.json says {said}")


def build(src: dict, tag: str | None = None, files: pathlib.Path | None = None) -> tuple[dict, Problems]:
    """The file, and what is wrong with it or missing from it."""
    problems = Problems()
    release = {"channel": "release" if tag else "preview", "version": src["version"]}
    if tag:
        release["tag"] = tag
        if tag != f"v{src['version']}":
            problems.append(f"release: the tag {tag} is not v{src['version']}, the workspace's version")
    release.update({"commit": src["commit"], "date": src["date"]})
    agree(src, problems)
    found_modules = modules(src, problems)
    names = {m["name"] for m in found_modules}
    release["files"] = release_files(files, problems)
    release["breaking"] = []
    if tag:
        before = subprocess.run(["git", "-C", str(src["root"]), "describe", "--tags", "--abbrev=0", f"{src['commit']}^"],
                                capture_output=True, text=True)
        span = f"{before.stdout.strip()}..{src['commit']}" if before.returncode == 0 else src["commit"]
        release["breaking"] = breaking(src["git"]("log", "--format=%s%n%b%x00", span), names)
    vocabulary = src["vocabulary"]
    for registry in vocabulary["registries"]:
        if registry["id"] != "github" and registry["id"] not in src["release_registries"]:
            said = f"registry {registry['id']}: release.yml does not publish to it"
            (problems if tag else problems.notes).append(said)
    site = {
        "schema": 1, "release": release, "repository": src["repository"],
        "layers": layers(src, problems), "areas": areas(src, problems), "modules": found_modules,
        "pages": pages(src, problems), "hosts": hosts(src, problems),
        "capabilities": vocabulary["capabilities"], "platforms": vocabulary["platforms"],
        "hostNotes": vocabulary["hostNotes"], "languages": vocabulary["languages"],
        "registries": vocabulary["registries"],
    }
    return site, problems


# The references the schema cannot check.

def references(site: dict) -> list[str]:
    found = []
    ids = {}
    for key, field in (("layers", "id"), ("areas", "id"), ("modules", "name"), ("pages", "path"),
                       ("hostNotes", "id"), ("capabilities", "id"), ("platforms", "id"),
                       ("languages", "id"), ("registries", "id")):
        seen = [row[field] for row in site[key]]
        ids[key] = set(seen)
        found += [f"{key}: {one} is listed twice" for one in sorted({x for x in seen if seen.count(x) > 1})]
    ids["pages"] |= {a["docs"] for a in site["areas"]}
    for language in site["languages"]:
        found += [f"{language['id']}/{carrier['id']}: no registry {carrier['registry']}"
                  for carrier in language["carriers"]
                  if "registry" in carrier and carrier["registry"] not in ids["registries"]]
    found += [f"area {area['id']} holds no module" for area in site["areas"]
              if not any(m["area"] == area["id"] for m in site["modules"])]
    rank = {l["id"]: l["rank"] for l in site["layers"]}
    place = {m["name"]: (rank.get(m["layer"], -1), m["rank"]) for m in site["modules"]}
    carriers = {l["id"]: {c["id"]: c for c in l["carriers"]} for l in site["languages"]}
    for m in site["modules"]:
        found += module_references(m, ids, place) + carried_references(m, carriers)
    for host in site["hosts"]:
        found += host_references(host, ids)
    found += [f"a breaking change: no module {change['module']}" for change in site["release"]["breaking"]
              if change["module"] not in ids["modules"]]
    return found


def module_references(m: dict, ids: dict[str, set], place: dict[str, tuple[int, int]]) -> list[str]:
    """What a module names that the file does not hold, and what it needs that does not stand below it.
    `ids["pages"]` holds the areas' pages as well as the pages."""
    name = m["name"]
    found = []
    if m["layer"] not in ids["layers"]:
        found.append(f"{name}: no layer {m['layer']}")
    if m["area"] not in ids["areas"]:
        found.append(f"{name}: no area {m['area']}")
    if "adapterOf" in m and m["adapterOf"] not in ids["modules"]:
        found.append(f"{name}: no module {m['adapterOf']}")
    if m["docs"].partition("#")[0] not in ids["pages"]:
        found.append(f"{name}: no page {m['docs']}")
    for need in m["needs"]:
        if need not in ids["modules"]:
            found.append(f"{name}: no module {need}")
        elif place[need] >= place[name]:
            found.append(f"{name} needs {need}, which does not stand below it")
    return found


def carried_references(m: dict, carriers: dict[str, dict]) -> list[str]:
    """Each carrier of a module that its language does not have, or that is published elsewhere,
    and each example in a language that does not carry it."""
    name = m["name"]
    found = []
    for language, carried_ in m["languages"].items():
        for by in carried_:
            carrier = carriers.get(language, {}).get(by["carrier"])
            if carrier is None:
                found.append(f"{name}: {language} has no carrier {by['carrier']}")
            elif "registry" in by and by["registry"] != carrier.get("registry"):
                found.append(f"{name}: {language}/{by['carrier']} is published to {carrier.get('registry')}, not {by['registry']}")
    found += [f"{name}: an example in {language}, which does not carry it" for language in m["examples"]
              if language not in m["languages"]]
    return found


def host_references(host: dict, ids: dict[str, set]) -> list[str]:
    """What a host names that the file does not hold, and each capability it says nothing of."""
    crate = host["crate"]
    found = []
    if host["docs"].partition("#")[0] not in ids["pages"]:
        found.append(f"{crate}: no page {host['docs']}")
    if short(crate) not in ids["modules"]:
        found.append(f"{crate}: a host that is no module")
    found += [f"{crate} says nothing of {capability}" for capability in ids["capabilities"] - set(host["offers"])]
    for capability, offer in host["offers"].items():
        if capability not in ids["capabilities"]:
            found.append(f"{crate}: no capability {capability}")
        if "note" in offer and offer["note"] not in ids["hostNotes"]:
            found.append(f"{crate}/{capability}: no note {offer['note']}")
        found += [f"{crate}/{capability}: no module {n}" for n in offer.get("modules", []) if n not in ids["modules"]]
        found += [f"{crate}/{capability}: no platform {p}" for p in offer.get("platform", []) if p not in ids["platforms"]]
    return found


def check(site: dict, root: pathlib.Path = ROOT) -> list[str]:
    schema = json.loads(text(root, SCHEMA))
    return validate(site, schema) + references(site)


def dump(site: dict) -> str:
    """One record to a line, so that a change to a module is a change to its line."""
    one = lambda value: json.dumps(value, ensure_ascii=False, separators=(", ", ": "))
    lines, keys = ["{"], list(site)
    for k, key in enumerate(keys):
        end = "," if k + 1 < len(keys) else ""
        value = site[key]
        if isinstance(value, list):
            lines.append(f"  {one(key)}: [")
            lines += [f"    {one(item)}" + ("," if i + 1 < len(value) else "") for i, item in enumerate(value)]
            lines.append("  ]" + end)
        else:
            lines.append(f"  {one(key)}: {one(value)}" + end)
    return "\n".join(lines + ["}"]) + "\n"


def written_to(path: str) -> pathlib.Path | None:
    """Where `write` may write the file: inside the repository, the run's
    own RUNNER_TEMP or the directory for temporary files Python finds by
    TMPDIR, as every caller writes it, and nowhere else, so that an argument
    cannot have the script overwrite a file of the machine's."""
    target = os.path.realpath(path)
    bases = [ROOT, os.environ.get("RUNNER_TEMP"), tempfile.gettempdir()]
    for base in (os.path.realpath(b) for b in bases if b):
        if os.path.commonpath([base, target]) == base and target != base:
            return pathlib.Path(target)
    return None


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in ("check", "write") or (argv[0] == "write" and len(argv) < 2):
        print(__doc__, file=sys.stderr)
        return 2
    options = dict(zip(argv[2::2], argv[3::2])) if argv[0] == "write" else {}
    unknown = set(options) - {"--tag", "--files"}
    if unknown:
        print(f"site_json: no option {sorted(unknown)}", file=sys.stderr)
        return 2
    out = written_to(argv[1]) if argv[0] == "write" else None
    if argv[0] == "write" and out is None:
        print(f"site_json: {argv[1]} is outside the repository and the temporary directories", file=sys.stderr)
        return 2
    src = load(ROOT)
    files = pathlib.Path(options["--files"]) if "--files" in options else None
    site, problems = build(src, options.get("--tag"), files)
    problems += check(site, ROOT)
    for note in problems.notes:
        print(f"::notice::site.json: {note}")
    for problem in problems:
        print(f"::error::site.json: {problem}")
    if problems:
        return 1
    if out is not None:
        out.write_text(dump(site))
        print(f"site_json: wrote {out}: {len(site['modules'])} modules, {len(site['pages'])} pages")
    else:
        print(f"site_json: {len(site['modules'])} modules, {len(site['pages'])} pages, {len(problems.notes)} words to write")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
