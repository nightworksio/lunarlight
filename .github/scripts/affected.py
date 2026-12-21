#!/usr/bin/env python3
"""What a change reaches since BASE, as step outputs for the jobs that follow
it:

    affected.py <name> [<base>]

`lunarlight-arch affected` says which crates, TypeScript packages and vectors
the changed paths reach. This reads what it does not: which crates build from
what changed in the lockfile and in the workspace's dependencies, what a
change to a binding or to a workspace of its own reaches, and from all of it
the suites, the jobs of ci.yml, adapters.yml, php.yml, python.yml and
codeql.yml, whose answer the change can alter. A pull request runs those alone. A push to main,
a nightly run and one started by hand run every suite.

With no base everything is reached, and so it is where a changed file is one
every check reads or one nothing here knows, since a check passed over by
mistake passes unseen.

The outputs, each after `<name>-`:

    everything   true where every one of <name> (ts, vectors) is reached
    ts, vectors  the components reached, space separated
    suites       a JSON list of the suites
    packages     the crates reached, space separated, or nothing for all
    changed      the crates whose own files changed, or nothing for all
    standalone   a JSON list of the workspaces under standalone/
    languages    a JSON list of the languages CodeQL reads"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field

ROOT = pathlib.Path(__file__).resolve().parents[2]

# The crates whose tests a job runs against a backend or a runtime of its
# own, by the suite. test_affected.py holds each to the job.
CRATES = {
    "postgres": {"lunarlight-store-postgres", "lunarlight-moth-tokio"},
    "dynamodb": {"lunarlight-store-dynamodb", "lunarlight-moth-lambda"},
    "spin": {"lunarlight-store-spin", "lunarlight-moth-spin", "lunarlight-llm-spin"},
    "deno-kv": {"lunarlight-store-deno-kv"},
    "contract-clients": {"lunarlight-moth-contract"},
    "workerd": {
        "lunarlight-crypto-webcrypto", "lunarlight-egress-fetch", "lunarlight-egress-workers",
        "lunarlight-files-r2", "lunarlight-llm-workers", "lunarlight-moth-workers", "lunarlight-store-d1",
        "lunarlight-store-durable-object",
    },
    "auth": {"lunarlight-wasm"},
    "c": {"lunarlight-c"},
    "go": {"lunarlight-c"},
}
# The suites that follow from what else is reached (`suites`).
FOLLOWING = {"clippy", "rust", "coverage", "vectors", "ts", "wasmtime", "moth-hosts", "miri", "php",
             "php-platforms", "python", "wheels", "wasm"}
SUITES = sorted(FOLLOWING | set(CRATES))
LANGUAGES = {
    "actions": (".yml", ".yaml"),
    "javascript-typescript": (".ts", ".js", ".mjs", ".cjs"),
    "rust": (".rs", "Cargo.toml", "Cargo.lock"),
}

# The crates of the workspace that are no directory of crates/.
BINDINGS = {"bridge", "c", "wasm"}
# What the workspace's crates neither build from nor carry: the workspaces
# of their own and the packages of the other languages. Their own suites
# read them, and so do the architecture rules, the tests of RULES.
APART = ("bindings/php/", "bindings/python/", "packages/php/", "packages/python/", "packages/go/", "fuzz/",
         "standalone/")
RULES = "lunarlight-arch"
# A workflow no suite but its own is run by. ci.yml and the kit's are every
# suite's.
WORKFLOWS = {
    "adapters": {"contract-clients", "deno-kv", "dynamodb", "postgres", "spin", "wasmtime", "workerd"},
    "php": {"php", "php-platforms"},
    "python": {"python", "wheels"},
}
SHARED_WORKFLOW = re.compile(r"\.github/workflows/(ci|kit.*)\.yml")


@dataclass
class Reach:
    """What a change reaches; `everything` holds `all`, `ts` or `vectors`."""
    everything: set = field(default_factory=set)
    crates: set = field(default_factory=set)
    changed: set = field(default_factory=set)
    ts: set = field(default_factory=set)
    vectors: set = field(default_factory=set)
    paths: list = field(default_factory=list)

    def all(self, kind: str = "all") -> bool:
        return "all" in self.everything or kind in self.everything


def tables(manifest: dict) -> list[dict]:
    """Every table of dependencies of a manifest, its targets' among them."""
    kinds = ("dependencies", "dev-dependencies", "build-dependencies")
    owners = [manifest, *manifest.get("target", {}).values()]
    return [owner[kind] for owner in owners for kind in kinds if kind in owner]


def needs(manifest: dict) -> set[str]:
    """The packages a manifest's dependencies name."""
    return {spec.get("package", name) if isinstance(spec, dict) else name
            for table in tables(manifest) for name, spec in table.items()}


def lock_changed(old: dict, new: dict) -> set[str]:
    """The crates of the workspace that build from what differs between two
    lockfiles: those whose own entry differs, and those that depend on a
    package from outside that does, or that builds from one that does."""
    def entries(lock: dict) -> dict:
        found: dict = {}
        for package in lock.get("package", []):
            found.setdefault(package["name"], []).append(json.dumps(package, sort_keys=True))
        return {name: sorted(each) for name, each in found.items()}

    before, after = entries(old), entries(new)
    differs = {name for name in before.keys() | after.keys() if before.get(name) != after.get(name)}
    ours = {package["name"] for package in new.get("package", []) if "source" not in package}
    users: dict = {}
    for package in new.get("package", []):
        for dependency in package.get("dependencies", []):
            users.setdefault(dependency.split(" ")[0], set()).add(package["name"])
    waiting = [name for name in differs if name not in ours]
    while waiting:
        for user in users.get(waiting.pop(), set()) - differs:
            differs.add(user)
            if user not in ours:
                waiting.append(user)
    return differs & ours


def manifest_changed(old: dict, new: dict, crates: dict[str, dict]) -> set[str] | None:
    """The crates that take a dependency of the workspace's manifest that
    differs between the two, or None where anything else of it does."""
    def split(manifest: dict) -> tuple[dict, dict]:
        workspace = dict(manifest.get("workspace", {}))
        dependencies = workspace.pop("dependencies", {})
        return dependencies, {**manifest, "workspace": workspace}

    (before, rest_before), (after, rest_after) = split(old), split(new)
    if rest_before != rest_after:
        return None
    differs = {name for name in before.keys() | after.keys() if before.get(name) != after.get(name)}
    return {crate for crate, manifest in crates.items()
            if any(name in differs and isinstance(spec, dict) and spec.get("workspace")
                   for table in tables(manifest) for name, spec in table.items())}


def directory(crate: str) -> str:
    """The directory of a crate of the workspace."""
    short = crate.removeprefix("lunarlight-")
    return f"bindings/{short}" if short in BINDINGS else f"crates/{crate}"


def reached(paths: list[str], lock: set[str], manifest: set[str] | None, ask, root: pathlib.Path) -> Reach:
    """What the changed `paths` reach, where the lockfile's change is that of
    the crates `lock` and the root manifest's that of `manifest`. `ask`
    answers paths as `lunarlight-arch affected` does."""
    reach = Reach(paths=paths)
    asked: list[str] = []
    for path in paths:
        if path == "Cargo.lock":
            asked += [f"{directory(crate)}/Cargo.toml" for crate in sorted(lock)]
        elif path == "Cargo.toml":
            if manifest is None:
                reach.everything.add("all")
            else:
                asked += [f"{directory(crate)}/Cargo.toml" for crate in sorted(manifest)]
        else:
            asked.append(path)
    known: list[str] = []
    for path in asked:
        binding = re.match(r"bindings/([^/]+)/", path)
        if path.startswith(APART):
            reach.crates.add(RULES)
        elif binding and binding.group(1) in BINDINGS:
            # A binding carries every component, so what answers through it
            # is asked again of every component.
            crate = f"lunarlight-{binding.group(1)}"
            reach.changed.add(crate)
            reach.crates |= {crate, RULES}
            if crate == "lunarlight-bridge":
                reach.crates |= {f"lunarlight-{name}" for name in BINDINGS}
            reach.everything |= {"ts", "vectors"}
        elif path.startswith("packages/ts/tools/") or re.fullmatch(r"packages/ts/[^/]+", path):
            # The budget of a package's size is read by the ts job alone,
            # which reads every one whatever it tests.
            if path != "packages/ts/tools/sizes.ts":
                reach.everything |= {"ts", "vectors"}
            reach.crates.add(RULES)
        elif path.startswith(".github/scripts/test_") or path == ".github/dependabot.yml":
            continue
        elif re.fullmatch(r"\.github/workflows/[\w-]+\.yml", path) and not SHARED_WORKFLOW.fullmatch(path):
            reach.crates.add(RULES)
        else:
            known.append(path)
            if owner := re.match(r"crates/([^/]+)/|vectors/([^/]+)/", path):
                reach.changed.add(owner.group(1) or f"lunarlight-{owner.group(2)}")
    for line in ask(known).splitlines():
        kind, _, name = line.partition(" ")
        if kind == "everything":
            reach.everything.add("all")
        else:
            {"crate": reach.crates, "ts": reach.ts, "vectors": reach.vectors}[kind].add(name)
    reach.changed = {crate for crate in reach.changed if (root / directory(crate)).is_dir()}
    return reach


def read(path: pathlib.Path) -> dict:
    return tomllib.loads(path.read_text())


def suites(reach: Reach, root: pathlib.Path, hosts: set[str], core: set[str]) -> list[str]:
    """The suites whose answer the change can alter. `hosts` are Moth's host
    crates and `core` the core crates, as lunarlight-arch's table has them."""
    if reach.all():
        return SUITES

    def under(*prefixes: str) -> bool:
        return any(path.startswith(prefixes) for path in reach.paths)

    found = {suite for suite, crates in CRATES.items() if crates & reach.crates}
    if reach.crates:
        found |= {"clippy", "rust"}
    if core & reach.crates:
        found.add("wasm")
    if reach.changed:
        found.add("coverage")
    if reach.vectors or reach.all("vectors"):
        found.add("vectors")
    if reach.ts or reach.all("ts") or under("packages/ts/"):
        found.add("ts")
    if reach.all("ts") or "auth" in reach.ts:
        found.add("auth")
    if {script.parts[-3] for script in root.glob("crates/*/tests/wasmtime.mjs")} & reach.crates:
        found.add("wasmtime")
    if hosts & reach.crates or under("standalone/"):
        found.add("moth-hosts")
    # The bindings' own code, which a component behind it changes nothing of:
    # the unsafe calls Miri reads, and the build of each platform's file.
    if under("bindings/bridge/", "bindings/c/"):
        found.add("miri")
    if under("packages/go/", "vectors/"):
        found.add("go")
    for suite, platforms, prefixes in (
        ("php", "php-platforms", ("bindings/php/", "packages/php/")),
        ("python", "wheels", ("bindings/python/", "packages/python/")),
    ):
        if under(*prefixes, "vectors/") or needs(read(root / prefixes[0] / "Cargo.toml")) & reach.crates:
            found.add(suite)
        if under(*prefixes, "bindings/bridge/"):
            found.add(platforms)
    for workflow, ran in WORKFLOWS.items():
        if f".github/workflows/{workflow}.yml" in reach.paths:
            found |= ran
    return sorted(found)


def standalone(reach: Reach, root: pathlib.Path) -> list[str]:
    """The workspaces under standalone/ whose gates the change can alter."""
    manifests = {path.parent.name: needs(read(path)) for path in sorted(root.glob("standalone/*/Cargo.toml"))}
    if reach.all() or any(re.fullmatch(r"standalone/[^/]+", path) for path in reach.paths):
        return sorted(manifests)
    chosen = {path.split("/")[1] for path in reach.paths if path.startswith("standalone/")} & manifests.keys()
    while more := {name for name, takes in manifests.items() if takes & (reach.crates | chosen)} - chosen:
        chosen |= more
    return sorted(chosen)


def languages(reach: Reach) -> list[str]:
    """The languages CodeQL has a changed file to read of, all of them where
    its own workflow or its configuration changed."""
    if reach.all() or any(path.startswith((".github/codeql/", ".github/workflows/codeql")) for path in reach.paths):
        return sorted(LANGUAGES)
    return [language for language, ends in sorted(LANGUAGES.items())
            if any(path.endswith(ends) and (language != "actions" or path.startswith(".github/"))
                   for path in reach.paths)]


def outputs(name: str, reach: Reach, root: pathlib.Path, hosts: set[str], core: set[str]) -> dict[str, str]:
    whole = reach.all()
    return {
        "everything": str(reach.all(name)).lower(),
        "ts": "" if whole else " ".join(sorted(reach.ts)),
        "vectors": "" if whole else " ".join(sorted(reach.vectors)),
        "suites": json.dumps(suites(reach, root, hosts, core)),
        "packages": "" if whole else " ".join(sorted(reach.crates)),
        "changed": "" if whole else " ".join(sorted(reach.changed)),
        "standalone": json.dumps(standalone(reach, root)),
        "languages": json.dumps(languages(reach)),
    }


def run(*command: str, given: str | None = None) -> str:
    return subprocess.run(command, input=given, capture_output=True, text=True, check=True, cwd=ROOT).stdout


def arch(*arguments: str, given: str | None = None) -> str:
    return run("cargo", "run", "--quiet", "--locked", "-p", "lunarlight-arch", "--", *arguments, given=given)


def since(base: str) -> Reach:
    """What changed in this checkout since the commit `base` reaches."""
    paths = run("git", "diff", "--no-renames", "--name-only", base, "HEAD").splitlines()

    def before(path: str) -> dict:
        return tomllib.loads(run("git", "show", f"{base}:{path}"))

    lock: set[str] = set()
    manifest: set[str] | None = set()
    if "Cargo.lock" in paths:
        lock = lock_changed(before("Cargo.lock"), read(ROOT / "Cargo.lock"))
    if "Cargo.toml" in paths:
        found = [*ROOT.glob("crates/*/Cargo.toml"), *(ROOT / "bindings" / name / "Cargo.toml" for name in BINDINGS)]
        crates = {each["package"]["name"]: each for each in map(read, found)}
        manifest = manifest_changed(before("Cargo.toml"), read(ROOT / "Cargo.toml"), crates)
    return reached(paths, lock, manifest, lambda known: arch("affected", given="\n".join(known)), ROOT)


def main() -> int:
    if len(sys.argv) not in (2, 3):
        print("usage: affected.py <name> [<base>]", file=sys.stderr)
        return 2
    name, base = sys.argv[1], "".join(sys.argv[2:])
    reach = since(base) if base else Reach(everything={"all"})
    hosts, core = (set() if reach.all() else {line.split(" ")[0] for line in arch(table).splitlines()}
                   for table in ("hosts", "core"))
    written = "".join(f"{name}-{key}={value}\n" for key, value in outputs(name, reach, ROOT, hosts, core).items())
    print(f"affected: since {base or 'the start'}, the change reaches:\n{written}", end="")
    if target := os.environ.get("GITHUB_OUTPUT"):
        with open(target, "a", encoding="utf-8") as file:
            file.write(written)
    return 0


if __name__ == "__main__":
    sys.exit(main())
