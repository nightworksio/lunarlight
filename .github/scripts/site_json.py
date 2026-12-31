#!/usr/bin/env python3
"""Writes site.json, what Lunarlight says of itself for its site, from the
sources, and checks it: .github/scripts/site_json.py

    site_json.py check                    writes it in memory, holds it to
                                          schemas/site.schema.json and to
                                          its references, and says what
                                          words for readers are missing
    site_json.py write <file> [--tag T] [--files DIR]
                                          the same, written to <file>: a
                                          release names its tag and the
                                          directory of the files it attaches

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
the small validator below, which refuses a keyword it does not know rather
than pass it by."""
import datetime
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import docs  # noqa: E402  (the slugs and blocks docs.py reads pages by)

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


ROW = re.compile(r'(core|ambient|adapter|harness|Row::new)\(\s*("lunarlight[a-z0-9-]*"|[A-Z_]+)'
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
        if array is None:
            continue
        for item in items(array.group(1)):
            row = ROW.search(item)
            if row is None:
                continue
            crate = names.get(row.group(2), row.group(2).strip('"'))
            kind, role, of = row.group(1), "core", None
            if kind == "adapter":
                role, of = "adapter", row.group(4).strip('"')
            elif kind == "harness":
                role = "host"
            elif kind == "Row::new":
                adapted = re.search(r'Role::Adapter\s*\{\s*of:\s*(?:"([^"]+)"|([A-Z_]+))', item)
                if adapted:
                    role, of = "adapter", adapted.group(1) or names.get(adapted.group(2))
                elif "Role::Tooling" in item:
                    role = "tooling"
                else:
                    role = "host"
            ranked = re.match(r"\s*at\(\s*(\d+)", item) or re.search(r"\brank:\s*(\d+)", item)
            found.append({"crate": crate, "layer": row.group(3) or "Harnesses", "role": role,
                          "of": of, "rank": int(ranked.group(1)) if ranked else 0})
    return found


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
        path = root / base / crate / "Cargo.toml"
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
        features[binding] = tomllib.loads(text(root, f"{binding}/Cargo.toml")).get("features", {})
    swift = dict((directory, f"Lunarlight{name}") for name, directory in
                 re.findall(r'component\("(\w+)", in: "([\w-]+)"', text(root, "packages/swift/Package.swift")))
    sha = git("rev-parse", commit).strip()
    return {
        "root": root, "commit": sha, "date": git("log", "-1", "--format=%cI", sha).strip(),
        "version": tomllib.loads(text(root, "Cargo.toml"))["workspace"]["package"]["version"],
        "repository": tomllib.loads(text(root, "Cargo.toml"))["workspace"]["package"]["repository"],
        "members": tomllib.loads(text(root, "Cargo.toml"))["workspace"]["members"],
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
    found = re.search(r"registries:\s*\n\s*description: The registries published to, of ([^;]+);", workflow)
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
                 "group": "kit" if layer in arch["kit"] else "moth" if layer in arch["framework"] else "tools"}
        if entry["id"] in says:
            entry["says"] = says[entry["id"]]
        else:
            problems.notes.append(f"layer {entry['id']} has no `says` in {VOCABULARY}")
        found.append(entry)
    return found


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

    add("wasm", "bindings/wasm", {"carrier": "module", "package": "lunarlight-wasm", "registry": "github"})
    add("php", "bindings/php", {"carrier": "ext", "package": "nightworksio/ext-lunarlight", "registry": "packagist"})
    if name in src["python_names"]:
        found["python"] = [{"carrier": "package", "package": src["python_names"][name], "registry": "pypi"}]
    add("python", "bindings/python", {"carrier": "native", "package": "lunarlight-native", "registry": "pypi"})
    if name in src["manifest_files"]["go"]:
        found["go"] = [{"carrier": "package", "package": f"github.com/nightworksio/lunarlight-go/{name}", "registry": "go"}]
    if name in src["manifest_files"]["swift"] and name in src["swift"]:
        found["swift"] = [{"carrier": "package", "package": src["swift"][name], "registry": "swift"}]
    if name in src["manifest_files"]["jvm"]:
        found["jvm"] = [{"carrier": "package", "package": f"lunarlight-{name}", "registry": "maven"}]
    add("c", "bindings/c", {"carrier": "abi", "package": "lunarlight-c"})
    add("wit", "bindings/wit", {"carrier": "component", "package": "lunarlight-wit"})
    return found


def modules(src: dict, problems: Problems) -> list[dict]:
    arch = src["arch"]
    placed = set(arch["kit"] + arch["framework"] + [TOOLS])
    chosen = [row for row in src["rows"] if row["layer"] in placed]
    names = {short(row["crate"]) for row in chosen}
    all_sections = [s for path in src["areas"] for s in sections(src["pages"], path)]
    moth_sections = {}
    found, only_tests = [], []
    for row in chosen:
        crate, name = row["crate"], short(row["crate"])
        manifest = src["manifests"].get(crate)
        if manifest is None:
            problems.append(f"{name}: the arch table places {crate}, which has no manifest")
            continue
        manifest.setdefault("data", tomllib.loads(manifest["text"]))
        package = manifest["data"]["package"]
        description = package.get("description")
        if not description:
            problems.append(f"{name}: its manifest has no description")
            continue
        meta = metadata(manifest)
        declared = meta.get("docs")
        if declared:
            path = declared.partition("#")[0]
            if path not in src["pages"]:
                problems.append(f"{name}: its docs {declared} are no page")
                continue
            if path not in moth_sections:
                moth_sections[path] = sections(src["pages"], path)
            anchor = declared.partition("#")[2]
            if anchor and anchor not in docs.anchors(src["pages"][path]):
                problems.append(f"{name}: {path} has no section #{anchor}")
                continue
        located = module_docs(name, crate, row, declared,
                              moth_sections[declared.partition("#")[0]] if declared else all_sections)
        if located is None:
            problems.append(f"{name}: no area page has a section of its own, and its manifest names no `docs`")
            continue
        doc, section, own = located
        page = doc.partition("#")[0]
        area = "moth" if page.startswith(".docs/moth/") else pathlib.PurePosixPath(page).stem if page.startswith(f"{AREAS}/") else None
        if area is None:
            problems.append(f"{name}: its docs {doc} are on no area's page")
            continue
        if section is not None:
            blocks = section["blocks"]
        else:
            blocks = docs.blocks(src["pages"][page])
        data = manifest["data"]
        deps = dict(data.get("dependencies", {}))
        for target in data.get("target", {}).values():
            deps.update(target.get("dependencies", {}))
        needs = sorted({short(d) for d, v in deps.items()
                        if d.startswith(PREFIX) and not (isinstance(v, dict) and v.get("optional"))})
        comments = feature_comments(manifest["text"])
        default = set(data.get("features", {}).get("default", []))
        features = []
        for feature in data.get("features", {}):
            if feature == "default":
                continue
            entry = {"name": feature, "default": feature in default}
            if feature in comments:
                entry["description"] = comments[feature]
            features.append(entry)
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
        found_examples = examples(src, name, manifest["dir"], blocks, own, problems)
        if found_examples and all(e["test"] for exs in found_examples.values() for e in exs):
            only_tests.append(name)
        entry.update({"needs": needs, "features": features,
                      "languages": languages(src, name, crate, manifest["dir"], own_publish, names),
                      "docs": doc, "examples": found_examples, "vectors": src["vectors"].get(name, 0)})
        found.append(entry)
    for name in only_tests:
        problems.notes.append(f"module {name}: every example of it is cut from a test")
    # A page shows Rust or Go code first; a module with neither has a page
    # with no code on it, so the list says which to write an example for.
    codeless = [entry["name"] for entry in found
                if not (entry["examples"].get("rust") or entry["examples"].get("go"))]
    if codeless:
        problems.notes.append(f"{len(codeless)} modules have no example in Rust or Go: {' '.join(codeless)}")
    return found


def pages(src: dict, problems: Problems) -> list[dict]:
    linked = []
    for target in re.findall(r"\]\(([^)#\s]+\.md)", src["docs_index"]):
        path = (pathlib.PurePosixPath(".docs") / target).as_posix()
        path = re.sub(r"[^/]+/\.\./", "", path)
        if path not in linked:
            linked.append(path)
    found = []
    for path, page in src["pages"].items():
        parts = path.split("/")
        if path in INDEXES or parts[1] in UNLISTED or path.startswith(f"{AREAS}/"):
            continue
        section = front_matter(page).get("section") or (SECTIONS.get(parts[1]) if len(parts) > 2 else None)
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


def hosts(src: dict, modules_: list[dict], problems: Problems) -> list[dict]:
    targets = src["arch"]["targets"]
    by_crate = {h["crate"]: h for h in src["hosts"]}
    wanted = [row["crate"] for row in src["rows"] if row["layer"] == "MothHosts" and row["role"] == "host"]
    for crate in wanted:
        if crate not in by_crate:
            problems.append(f"{crate}: a host of the arch table with no offers in {HOSTS}")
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
        deps = set(data.get("dependencies", {}))
        for target in data.get("target", {}).values():
            deps |= set(target.get("dependencies", {}))
        for capability, offer in host["offers"].items():
            for name in offer.get("modules", []):
                if PREFIX + name not in deps:
                    problems.append(f"{crate}/{capability}: offers {name}, which it does not depend on")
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
    write from the same table: a row this reading gets wrong fails here."""
    tables = src["tables"]
    for row in src["rows"]:
        name = short(row["crate"])
        if row["layer"] not in src["arch"]["kit"] or row["role"] not in ("core", "adapter"):
            continue
        said = (tables["COMPONENTS"].get(name), tables["ADAPTERS"].get(name), tables["RANKS"].get(name))
        read = (row["layer"] if row["role"] == "core" else None,
                short(row["of"]) if row["role"] == "adapter" else None, row["rank"])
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
        "pages": pages(src, problems), "hosts": hosts(src, found_modules, problems),
        "capabilities": vocabulary["capabilities"], "platforms": vocabulary["platforms"],
        "hostNotes": vocabulary["hostNotes"], "languages": vocabulary["languages"],
        "registries": vocabulary["registries"],
    }
    return site, problems


# The schema's check: the keywords schemas/site.schema.json is written with.

FORMATS = {
    "date-time": lambda v: bool(re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:\d\d)", v)) and _date(v),
    "uri": lambda v: bool(re.fullmatch(r"[A-Za-z][A-Za-z0-9+.-]*:[^\s]+", v)),
}
KNOWN = {"$schema", "$defs", "$ref", "title", "description", "type", "required", "properties",
         "additionalProperties", "propertyNames", "items", "minItems", "uniqueItems", "enum", "const",
         "pattern", "minLength", "minimum", "format", "if", "then", "else", "not", "dependentRequired"}


def _date(value: str) -> bool:
    try:
        datetime.datetime.fromisoformat(value.replace("Z", "+00:00"))
        return True
    except ValueError:
        return False


TYPES = {"object": dict, "array": list, "string": str, "boolean": bool}


def _typed(value, kind: str) -> bool:
    if kind == "integer":
        return isinstance(value, int) and not isinstance(value, bool)
    return isinstance(value, TYPES[kind])


def validate(value, schema: dict, root: dict | None = None, at: str = "") -> list[str]:
    """What is wrong with `value` by `schema`, each with the path it is at."""
    root = root if root is not None else schema
    unknown = set(schema) - KNOWN
    if unknown:
        raise ValueError(f"the schema uses {sorted(unknown)}, which this check does not know")
    where = at or "the file"
    errors = []
    if "$ref" in schema:
        target = root
        for part in schema["$ref"].removeprefix("#/").split("/"):
            target = target[part]
        errors += validate(value, target, root, at)
    if "type" in schema and not _typed(value, schema["type"]):
        return errors + [f"{where}: not of type {schema['type']}"]
    if "const" in schema and value != schema["const"]:
        errors.append(f"{where}: is not {schema['const']!r}")
    if "enum" in schema and value not in schema["enum"]:
        errors.append(f"{where}: {value!r} is not one of its words")
    if isinstance(value, str):
        if "pattern" in schema and not re.search(schema["pattern"], value):
            errors.append(f"{where}: {value!r} does not match {schema['pattern']}")
        if len(value) < schema.get("minLength", 0):
            errors.append(f"{where}: too short")
        if "format" in schema and not FORMATS[schema["format"]](value):
            errors.append(f"{where}: {value!r} is no {schema['format']}")
    if isinstance(value, int) and not isinstance(value, bool) and value < schema.get("minimum", value):
        errors.append(f"{where}: below {schema['minimum']}")
    if isinstance(value, list):
        if len(value) < schema.get("minItems", 0):
            errors.append(f"{where}: fewer than {schema['minItems']} items")
        if schema.get("uniqueItems") and len({json.dumps(v, sort_keys=True) for v in value}) != len(value):
            errors.append(f"{where}: an item twice")
        if "items" in schema:
            for k, item in enumerate(value):
                errors += validate(item, schema["items"], root, f"{at}[{k}]")
    if isinstance(value, dict):
        for key in schema.get("required", []):
            if key not in value:
                errors.append(f"{where}: no {key}")
        properties = schema.get("properties", {})
        for key, item in value.items():
            if "propertyNames" in schema:
                errors += validate(key, schema["propertyNames"], root, f"{at}.{key} (its name)")
            if key in properties:
                errors += validate(item, properties[key], root, f"{at}.{key}")
            elif schema.get("additionalProperties") is False:
                errors.append(f"{where}: a field {key} it does not have")
            elif isinstance(schema.get("additionalProperties"), dict):
                errors += validate(item, schema["additionalProperties"], root, f"{at}.{key}")
        for key, needed in schema.get("dependentRequired", {}).items():
            if key in value:
                errors += [f"{where}: {key} without {other}" for other in needed if other not in value]
    if "if" in schema:
        branch = "then" if not validate(value, schema["if"], root, at) else "else"
        if branch in schema:
            errors += validate(value, schema[branch], root, at)
    if "not" in schema and not validate(value, schema["not"], root, at):
        errors.append(f"{where}: is what it may not be")
    return errors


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
    carriers = {l["id"]: {c["id"]: c for c in l["carriers"]} for l in site["languages"]}
    pages_ = ids["pages"] | {a["docs"] for a in site["areas"]}
    rank = {l["id"]: l["rank"] for l in site["layers"]}
    place = {m["name"]: (rank.get(m["layer"], -1), m["rank"]) for m in site["modules"]}
    for language in site["languages"]:
        for carrier in language["carriers"]:
            if "registry" in carrier and carrier["registry"] not in ids["registries"]:
                found.append(f"{language['id']}/{carrier['id']}: no registry {carrier['registry']}")
    for area in site["areas"]:
        if not any(m["area"] == area["id"] for m in site["modules"]):
            found.append(f"area {area['id']} holds no module")
    for m in site["modules"]:
        name = m["name"]
        if m["layer"] not in ids["layers"]:
            found.append(f"{name}: no layer {m['layer']}")
        if m["area"] not in ids["areas"]:
            found.append(f"{name}: no area {m['area']}")
        if "adapterOf" in m and m["adapterOf"] not in ids["modules"]:
            found.append(f"{name}: no module {m['adapterOf']}")
        if m["docs"].partition("#")[0] not in pages_:
            found.append(f"{name}: no page {m['docs']}")
        for need in m["needs"]:
            if need not in ids["modules"]:
                found.append(f"{name}: no module {need}")
            elif not place[need] < place[name]:
                found.append(f"{name} needs {need}, which does not stand below it")
        for language, carried_ in m["languages"].items():
            for by in carried_:
                carrier = carriers.get(language, {}).get(by["carrier"])
                if carrier is None:
                    found.append(f"{name}: {language} has no carrier {by['carrier']}")
                elif "registry" in by and by["registry"] != carrier.get("registry"):
                    found.append(f"{name}: {language}/{by['carrier']} is published to {carrier.get('registry')}, not {by['registry']}")
        for language in m["examples"]:
            if language not in m["languages"]:
                found.append(f"{name}: an example in {language}, which does not carry it")
    for host in site["hosts"]:
        crate = host["crate"]
        if host["docs"].partition("#")[0] not in pages_:
            found.append(f"{crate}: no page {host['docs']}")
        if short(crate) not in ids["modules"]:
            found.append(f"{crate}: a host that is no module")
        for capability in ids["capabilities"] - set(host["offers"]):
            found.append(f"{crate} says nothing of {capability}")
        for capability, offer in host["offers"].items():
            if capability not in ids["capabilities"]:
                found.append(f"{crate}: no capability {capability}")
            if "note" in offer and offer["note"] not in ids["hostNotes"]:
                found.append(f"{crate}/{capability}: no note {offer['note']}")
            found += [f"{crate}/{capability}: no module {n}" for n in offer.get("modules", []) if n not in ids["modules"]]
            found += [f"{crate}/{capability}: no platform {p}" for p in offer.get("platform", []) if p not in ids["platforms"]]
    for change in site["release"]["breaking"]:
        if change["module"] not in ids["modules"]:
            found.append(f"a breaking change: no module {change['module']}")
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


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in ("check", "write") or (argv[0] == "write" and len(argv) < 2):
        print(__doc__, file=sys.stderr)
        return 2
    options = dict(zip(argv[2::2], argv[3::2])) if argv[0] == "write" else {}
    unknown = set(options) - {"--tag", "--files"}
    if unknown:
        print(f"site_json: no option {sorted(unknown)}", file=sys.stderr)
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
    if argv[0] == "write":
        pathlib.Path(argv[1]).write_text(dump(site))
        print(f"site_json: wrote {argv[1]}: {len(site['modules'])} modules, {len(site['pages'])} pages")
    else:
        print(f"site_json: {len(site['modules'])} modules, {len(site['pages'])} pages, {len(problems.notes)} words to write")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
