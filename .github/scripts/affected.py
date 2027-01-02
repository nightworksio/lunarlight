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
a nightly run and one started by hand that names none run every suite.

AGAIN names suites asked whatever the change reaches, over the whole
workspace, and `standalone` for every workspace under standalone/: what a
push that lands a checked commit has still to ask (landed.py), and what a run
started by hand names (php.yml).

    affected.py --mutants <tier> <base>

prints, for the kit's mutants-reached, what the change since <base> can make
a test of a mutant answer otherwise, so which mutants an earlier run of the
pull request proved are tested again: for `rust` the directory of each crate
reached, and for `php` and `ts`, the extension and the TypeScript packages,
whose mutants any of their tests may be the one to catch, `.` where their
suite is reached at all, and nothing where it is not. A file the change adds
that only holds tests (ADDS) is passed over: every test there was is there as
it was, and catches what it caught.

With no base everything is reached, and so it is where a changed file is one
every check reads or one nothing here knows, since a check passed over by
mistake passes unseen.

The outputs, each after `<name>-`:

    everything   true where every one of <name> (ts, vectors) is reached
    ts, vectors  the components reached, space separated
    suites       a JSON list of the suites
    packages     the crates reached, space separated, or nothing for all
    standalone   a JSON list of the workspaces under standalone/
    languages    a JSON list of the languages CodeQL reads"""
import importlib.util
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field

ROOT = pathlib.Path(__file__).resolve().parents[2]
LOCK = "Cargo.lock"
MANIFEST = "Cargo.toml"
STANDALONE = "standalone/"
VECTORS = "vectors/"

# The crates .cargo/mutants-wasm.toml lists, by the host their tests run in.
_listed = importlib.util.spec_from_file_location("mutants_wasm", pathlib.Path(__file__).with_name("mutants-wasm.py"))
GLUE = importlib.util.module_from_spec(_listed)
_listed.loader.exec_module(GLUE)


def hosted(tests: str) -> set[str]:
    """The crates whose tests of the kind `tests` that list names."""
    return set(GLUE.tested(tests, GLUE.crates()))


# The crates whose tests a job runs against a backend, a runtime or a
# platform of its own, or whose fixture a job makes again with the tools it
# is made with, by the suite. test_affected.py holds each to the job.
CRATES = {
    "postgres": {"lunarlight-store-postgres", "lunarlight-moth-tokio", "lunarlight-moth-azure"},
    "dynamodb": {"lunarlight-store-dynamodb", "lunarlight-moth-lambda"},
    "spin": hosted("spin"),
    # Beside those it is listed for, the bundler, whose module runs in Deno,
    # and what serves the build it leaves.
    "deno-kv": {"lunarlight-bundle", "lunarlight-moth-spa"} | hosted("deno"),
    "contract-clients": {"lunarlight-contract", "lunarlight-testkit"},
    # The client the suite is run over is an example of the adapter's.
    "tuf": {"lunarlight-egress-reqwest", "lunarlight-tuf"},
    "codegen-layout": {"lunarlight-codegen"},
    # Beside those it is listed for, the crates whose mutants Node tests
    # that have a Worker of their own.
    "workerd": {"lunarlight-crypto-webcrypto", "lunarlight-files-r2", "lunarlight-store-d1",
                "lunarlight-store-durable-object"} | hosted("workerd"),
    "auth": {"lunarlight-wasm"},
    "c": {"lunarlight-c"},
    "go": {"lunarlight-c"},
    "jvm": {"lunarlight-c"},
    "disks": {"lunarlight-claim-std", "lunarlight-files-std"},
    "windows": {
        "lunarlight-claim-std",
        "lunarlight-daemon-std",
        "lunarlight-files-std",
        "lunarlight-mcp-tokio",
        "lunarlight-open",
        "lunarlight-prompt",
        "lunarlight-stop-tokio",
    },
    # Beside the core crates (`suites`): the page page.sh builds and what is
    # called on it, the app built.sh builds and what serves it, what both are
    # tried by, and the crates whose tests run in Node.
    "wasm": {"lunarlight-bundle", "lunarlight-dom", "lunarlight-egress-fetch",
             "lunarlight-moth-tokio", "lunarlight-shots"} | hosted("node"),
}
# The suites that follow from what else is reached (`suites`).
FOLLOWING = {"clippy", "rust", "coverage", "vectors", "ts", "wasmtime", "moth-hosts", "miri", "php",
             "php-platforms", "php-sanitized", "python", "wheels", "wasm", "links"}
SUITES = sorted(FOLLOWING | set(CRATES))
LANGUAGES = {
    "actions": (".yml", ".yaml"),
    "javascript-typescript": (".ts", ".js", ".mjs", ".cjs"),
    "rust": (".rs", MANIFEST, LOCK),
}

# The crates of the workspace that are no directory of crates/.
BINDINGS = {"bridge", "c", "wasm", "wit"}
# What the workspace's crates neither build from nor carry: the workspaces
# of their own and the packages of the other languages. Their own suites
# read them, and so do the architecture rules, the tests of RULES.
APART = ("bindings/php/", "bindings/python/", "packages/php/", "packages/python/", "packages/go/",
         "packages/jvm/", "packages/swift/", "fuzz/", STANDALONE)
RULES = "lunarlight-arch"
# What a run of the PHP extension under the address sanitizer is made of.
SANITIZED = ("bindings/php/src/", "bindings/php/Cargo.", "bindings/php/build.rs", "bindings/php/sanitized.sh",
             "bindings/php/toolchain.sh", "bindings/php/tests/planted/", "bindings/php/tests/leaks.supp")
# What a package asks of the engines' module, which the module's own tests
# read beside what the module answers.
ASKS = re.compile(r"packages/ts/[^/]+/src/wasm\.ts")
# A workflow no suite but its own is run by. ci.yml and the kit's are every
# suite's.
WORKFLOWS = {
    "adapters": {"contract-clients", "deno-kv", "disks", "dynamodb", "jvm", "postgres", "spin", "tuf", "wasmtime",
                 "workerd"},
    "php": {"php", "php-platforms", "php-sanitized"},
    "python": {"python", "wheels"},
}
OWN_WORKFLOW = re.compile(r"\.github/workflows/(?!ci\.yml|kit)[\w-]+\.yml")


# A file that holds tests, or a vector they read, and nothing else: one a
# change adds leaves every test that was there as it was.
ADDS = re.compile(r"bindings/php/tests/\w+Test\.php|crates/[^/]+/tests/\w+\.rs|vectors/[^/]+/.+\.json"
                  r"|packages/ts/[^/]+/test/.+\.test\.ts")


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


def asked_as(paths: list[str], lock: set[str], manifest: set[str]) -> list[str]:
    """`paths`, with the lockfile and the root manifest as the manifests of
    the crates whose change theirs is."""
    stands = {LOCK: lock, MANIFEST: manifest}
    return [each for path in paths
            for each in ([f"{directory(crate)}/{MANIFEST}" for crate in sorted(stands[path])]
                         if path in stands else [path])]


def binding_changed(reach: Reach, name: str) -> None:
    """A binding carries every component, so what answers through it is asked
    again of every component."""
    crate = f"lunarlight-{name}"
    reach.changed.add(crate)
    reach.crates |= {crate, RULES}
    if name == "bridge":
        reach.crates |= {f"lunarlight-{each}" for each in BINDINGS}
    reach.everything |= {"ts", "vectors"}


def placed(reach: Reach, path: str) -> bool:
    """Whether what `path` reaches is known here, and written to `reach`;
    `lunarlight-arch affected` is asked of any other."""
    if path.startswith(".github/scripts/test_") or path == ".github/dependabot.yml":
        return True
    if (binding := re.match(r"bindings/([^/]+)/", path)) and binding.group(1) in BINDINGS:
        binding_changed(reach, binding.group(1))
        return True
    if re.fullmatch(r"packages/ts/(tools/.*|[^/]+)", path):
        # The budget of a package's size is read by the ts job alone, which
        # reads every one whatever it tests.
        if path != "packages/ts/tools/sizes.ts":
            reach.everything |= {"ts", "vectors"}
    elif not path.startswith(APART) and not OWN_WORKFLOW.fullmatch(path):
        return False
    reach.crates.add(RULES)
    return True


def reached(paths: list[str], lock: set[str], manifest: set[str] | None, ask, root: pathlib.Path) -> Reach:
    """What the changed `paths` reach, where the lockfile's change is that of
    the crates `lock` and the root manifest's that of `manifest`, or of
    everything where that is None. `ask` answers paths as `lunarlight-arch
    affected` does."""
    reach = Reach(paths=paths, everything={"all"} if manifest is None else set())
    known = [path for path in asked_as(paths, lock, manifest or set()) if not placed(reach, path)]
    if any(ASKS.fullmatch(path) for path in paths):
        reach.crates.add("lunarlight-wasm")
    for owner in filter(None, (re.match(r"crates/([^/]+)/|vectors/([^/]+)/", path) for path in known)):
        reach.changed.add(owner.group(1) or f"lunarlight-{owner.group(2)}")
    kinds = {"crate": reach.crates, "ts": reach.ts, "vectors": reach.vectors, "everything": reach.everything}
    for line in ask(known).splitlines():
        kind, _, name = line.partition(" ")
        kinds[kind].add(name or "all")
    reach.changed = {crate for crate in reach.changed if (root / directory(crate)).is_dir()}
    return reach


def read(path: pathlib.Path) -> dict:
    return tomllib.loads(path.read_text())


def under(reach: Reach, *prefixes: str) -> bool:
    return any(path.startswith(prefixes) for path in reach.paths)


# What a language's tests read the vectors of though it has no package of it:
# Python's hold the rules of a header, which its `secret` shows none by, to a
# second writing of them.
READ_BESIDE = {"packages/python": ("http",)}


def answered(root: pathlib.Path, packages: str) -> tuple[str, ...]:
    """The vectors the tests of `packages`, the packages of one language,
    answer: those of the components that have a directory of it, and those of
    READ_BESIDE."""
    held = [path.name for path in (root / packages).iterdir() if path.is_dir()]
    return tuple(f"vectors/{name}/" for name in (*held, *READ_BESIDE.get(packages, ())))


def carried(reach: Reach, root: pathlib.Path, prefixes: tuple[str, str]) -> bool:
    """Whether the change reaches what a binding of its own workspace, the
    first of `prefixes`, carries: its files, its packages' or a crate it is
    built from."""
    return under(reach, *prefixes) or bool(needs(read(root / prefixes[0] / MANIFEST)) & reach.crates)


def suites(reach: Reach, root: pathlib.Path, hosts: set[str], core: set[str]) -> list[str]:
    """The suites whose answer the change can alter. `hosts` are Moth's host
    crates and `core` the core crates, as lunarlight-arch's table has them."""
    if reach.all():
        return SUITES
    php, python = ("bindings/php/", "packages/php/"), ("bindings/python/", "packages/python/")
    wasmtime = {script.parts[-3] for script in root.glob("crates/*/tests/wasmtime.mjs")}
    # The WIT component answers every vector, as the extension does.
    wasmtime |= {f"lunarlight-{script.parts[-3]}" for script in root.glob("bindings/*/tests/wasmtime.mjs")}
    holds = {
        # A link may be in any file, so any change is asked, and a push that
        # lands a checked commit changes none.
        "links": reach.paths,
        "clippy": reach.crates,
        "rust": reach.crates,
        "wasm": core & reach.crates,
        "coverage": reach.changed,
        "vectors": reach.vectors or reach.all("vectors"),
        "ts": reach.ts or reach.all("ts") or under(reach, "packages/ts/"),
        "auth": reach.all("ts") or "auth" in reach.ts,
        "wasmtime": wasmtime & reach.crates or under(reach, VECTORS),
        "moth-hosts": hosts & reach.crates or under(reach, STANDALONE),
        # What main runs of a binding on every push, a pull request runs of
        # each change to what it is built from, so none lands unread.
        "miri": {"lunarlight-bridge", "lunarlight-c"} & reach.crates,
        "php-platforms": carried(reach, root, php),
        # What the sanitizer tells of is how the extension holds memory, which
        # its own sources say and no crate it carries; a night asks it of all.
        "php-sanitized": under(reach, *SANITIZED),
        "wheels": carried(reach, root, python),
        "go": under(reach, "packages/go/", *answered(root, "packages/go")),
        # The Swift package's tests link the library this job builds.
        "c": under(reach, "packages/swift/", *answered(root, "packages/swift")),
        "jvm": under(reach, "packages/jvm/", *answered(root, "packages/jvm")),
        # The extension answers every component's vectors.
        "php": carried(reach, root, php) or under(reach, VECTORS),
        "python": carried(reach, root, python) or under(reach, *answered(root, "packages/python")),
    }
    found = {suite for suite, held in holds.items() if held}
    found |= {suite for suite, crates in CRATES.items() if crates & reach.crates}
    own = (ran for workflow, ran in WORKFLOWS.items() if f".github/workflows/{workflow}.yml" in reach.paths)
    return sorted(found.union(*own))


def standalone(reach: Reach, root: pathlib.Path) -> list[str]:
    """The workspaces under standalone/ whose gates the change can alter."""
    manifests = {path.parent.name: needs(read(path)) for path in sorted(root.glob(f"{STANDALONE}*/{MANIFEST}"))}
    if reach.all() or any(re.fullmatch(r"standalone/[^/]+", path) for path in reach.paths):
        return sorted(manifests)
    chosen = {path.split("/")[1] for path in reach.paths if path.startswith(STANDALONE)} & manifests.keys()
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


def outputs(name: str, reach: Reach, root: pathlib.Path, hosts: set[str], core: set[str],
            again: frozenset[str] = frozenset()) -> dict[str, str]:
    if unknown := again - {*SUITES, "standalone"}:
        raise ValueError(f"no suite is named {', '.join(sorted(unknown))}")
    whole = reach.all()
    return {
        "everything": str(reach.all(name)).lower(),
        "ts": "" if whole else " ".join(sorted(reach.ts)),
        "vectors": "" if whole else " ".join(sorted(reach.vectors)),
        "suites": json.dumps(sorted({*suites(reach, root, hosts, core), *(again - {"standalone"})})),
        "packages": "" if whole or again else " ".join(sorted(reach.crates)),
        "standalone": json.dumps(standalone(Reach(everything={"all"}) if "standalone" in again else reach, root)),
        "languages": json.dumps(languages(reach)),
    }


def run(*command: str, given: str | None = None) -> str:
    """What `command` answers. One that fails ends this too, after all it said,
    which for cargo is why the tree does not build."""
    done = subprocess.run(command, input=given, capture_output=True, text=True, check=False, cwd=ROOT)
    if done.returncode != 0:
        print(done.stdout, done.stderr, sep="", end="", file=sys.stderr)
        sys.exit(f"affected: `{' '.join(command)}` exited with {done.returncode}")
    return done.stdout


def arch(*arguments: str, given: str | None = None) -> str:
    return run("cargo", "run", "--quiet", "--locked", "-p", "lunarlight-arch", "--", *arguments, given=given)


def alters(statuses: str, root: pathlib.Path) -> list[str]:
    """The paths of a `git diff --name-status` but those of files it adds that
    only hold tests. A component's vector stands for its crate too: the
    adapters and the bindings, which depend on the crate, test by it as well."""
    changes = (line.split("\t", 1) for line in statuses.splitlines())
    paths = [path for status, path in changes if not (status == "A" and ADDS.fullmatch(path))]
    crates = {directory(f"lunarlight-{path.split('/')[1]}") for path in paths if path.startswith(VECTORS)}
    return [*paths, *(f"{crate}/{MANIFEST}" for crate in sorted(crates) if (root / crate).is_dir())]


def mutants(tier: str, reach: Reach, root: pathlib.Path) -> list[str]:
    """Where the mutants of `tier` are that a test may answer otherwise, each
    the start of a path as the tier names its files."""
    if tier in ("php", "ts"):
        return ["."] if tier in suites(reach, root, set(), set()) else []
    if tier != "rust":
        raise ValueError(f"no tier of mutants is named {tier}")
    if reach.all():
        return ["."]
    # The glue is tested in its host, by other crates' tests and the packages'
    # tools, which the crates it is built from do not name.
    glue = {crate["package"] for crate in GLUE.crates()} if reach.crates or reach.ts or reach.everything else set()
    return [f"{directory(crate)}/" for crate in sorted(reach.crates | glue)]


def since(base: str, paths: list[str] | None = None) -> Reach:
    """What changed in this checkout since the commit `base` reaches, or the
    `paths` of it."""
    if paths is None:
        paths = run("git", "diff", "--no-renames", "--name-only", base, "HEAD").splitlines()

    def before(path: str) -> dict:
        return tomllib.loads(run("git", "show", f"{base}:{path}"))

    lock: set[str] = set()
    manifest: set[str] | None = set()
    if LOCK in paths:
        lock = lock_changed(before(LOCK), read(ROOT / LOCK))
    if MANIFEST in paths:
        found = [*ROOT.glob(f"crates/*/{MANIFEST}"), *(ROOT / "bindings" / name / MANIFEST for name in BINDINGS)]
        crates = {each["package"]["name"]: each for each in map(read, found)}
        manifest = manifest_changed(before(MANIFEST), read(ROOT / MANIFEST), crates)
    return reached(paths, lock, manifest, lambda known: arch("affected", given="\n".join(known)), ROOT)


def main() -> int:
    if sys.argv[1:2] == ["--mutants"] and len(sys.argv) == 4:
        tier, base = sys.argv[2:]
        paths = alters(run("git", "diff", "--no-renames", "--name-status", base, "HEAD"), ROOT)
        print("".join(f"{start}\n" for start in mutants(tier, since(base, paths), ROOT)), end="")
        return 0
    if len(sys.argv) not in (2, 3):
        print("usage: affected.py <name> [<base>] | --mutants <tier> <base>", file=sys.stderr)
        return 2
    name, base = sys.argv[1], "".join(sys.argv[2:])
    reach = since(base) if base else Reach(everything={"all"})
    hosts, core = (set() if reach.all() else {line.split(" ")[0] for line in arch(table).splitlines()}
                   for table in ("hosts", "core"))
    again = frozenset(os.environ.get("AGAIN", "").split())
    found = outputs(name, reach, ROOT, hosts, core, again)
    written = "".join(f"{name}-{key}={value}\n" for key, value in found.items())
    print(f"affected: since {base or 'the start'}, the change reaches:\n{written}", end="")
    if target := os.environ.get("GITHUB_OUTPUT"):
        with open(target, "a", encoding="utf-8") as file:
            file.write(written)
    return 0


if __name__ == "__main__":
    sys.exit(main())
