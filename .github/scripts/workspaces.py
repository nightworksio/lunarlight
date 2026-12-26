#!/usr/bin/env python3
"""The Cargo workspaces each commit changed what builds, for commits.sh, which
builds them:

    git rev-list --reverse <base>..HEAD | workspaces.py

One line for each, in the order the commits are named in: the commit and the
directory of the workspace, `.` for the root's.

It is read from the manifests and the sources of the commit, through git and
with nothing checked out, so no list of workspaces is kept by hand. A
workspace is a manifest with a `[workspace]` table or a lockfile beside it.
It builds from

- its manifest and lockfile, and the toolchain and the cargo configuration
  of its directory and of each above it;
- the Rust and the manifests of its members, and of every package it
  reaches by path, but for that package's tests, which only its own
  workspace compiles;
- each file those sources name in `#[path]`, `include!`, `include_str!` or
  `include_bytes!`, wherever it lies, and what such a source names in turn.

A file a commit deleted counts where a source still names it. Where none does,
the source or the manifest that named it changed too, and counts itself.

What the root workspace builds from by itself (ROOT_INPUTS) is asked of the
root workspace alone: a crate and what is built on it in another workspace
land as commits of their own. A file of a crate that another workspace names
in its source is that workspace's source as well, and is asked of both."""
import fnmatch
import functools
import posixpath
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field

MANIFEST = "Cargo.toml"
LOCK = "Cargo.lock"
WORKSPACE = "workspace"
ROOT_INPUTS = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/", "crates/")
# The directories of a package that no build of a dependent reads.
OWN_TARGETS = ("tests/", "benches/", "examples/")

INCLUDED = re.compile(r'\binclude(?:_str|_bytes)?!\s*[(\[{]\s*"([^"]+)"')
PATHED = re.compile(r'\bpath\s*=\s*"([^"]+\.rs)"')
MODULE = re.compile(r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(\w+)\s*;", re.M)
COMMIT = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")


def git(*arguments: str) -> str:
    return subprocess.run(["git", *arguments], capture_output=True, text=True, check=True).stdout


class Blobs:
    """The contents of git's blobs, each read once, by one process."""

    def __init__(self):
        self.process = subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE)
        self.manifests: dict[str, dict] = {}
        self.named: dict[str, tuple[list[str], list[str]]] = {}

    def text(self, blob: str) -> str:
        self.process.stdin.write(f"{blob}\n".encode())
        self.process.stdin.flush()
        size = int(self.process.stdout.readline().split()[2])
        return self.process.stdout.read(size + 1)[:size].decode(errors="replace")

    def manifest(self, blob: str) -> dict:
        """A manifest, or nothing where it is no TOML, which no build passes."""
        if blob not in self.manifests:
            try:
                self.manifests[blob] = tomllib.loads(self.text(blob))
            except tomllib.TOMLDecodeError:
                self.manifests[blob] = {}
        return self.manifests[blob]

    def names(self, blob: str) -> tuple[list[str], list[str]]:
        """The files a source includes, and the modules it declares."""
        if blob not in self.named:
            text = self.text(blob)
            self.named[blob] = INCLUDED.findall(text) + PATHED.findall(text), MODULE.findall(text)
        return self.named[blob]

    def close(self) -> None:
        self.process.stdin.close()
        self.process.stdout.close()
        self.process.wait()


def joined(directory: str, path: str) -> str:
    """`path` from `directory`, where the root is the empty directory."""
    found = posixpath.normpath(posixpath.join(directory, path))
    return "" if found == "." else found


@functools.cache
def above(directory: str) -> tuple[str, ...]:
    """`directory` and each above it, the root last."""
    parts = directory.split("/") if directory else []
    return tuple("/".join(parts[:count]) for count in range(len(parts), -1, -1))


def dependencies(manifest: dict, *kinds: str) -> dict:
    """The dependencies of `kinds` a manifest declares, its targets' too."""
    owners = [manifest, *manifest.get("target", {}).values()]
    return {(at, kind, name): spec for at, owner in enumerate(owners) for kind in kinds
            for name, spec in owner.get(kind, {}).items() if isinstance(spec, dict)}


@dataclass
class Workspace:
    """What one workspace builds from."""
    files: set = field(default_factory=set)
    members: set = field(default_factory=set)
    reached: set = field(default_factory=set)

    def builds(self, path: str) -> bool:
        if path in self.files:
            return True
        if not path.endswith((".rs", f"/{MANIFEST}")):
            return False
        around = above(posixpath.dirname(path))
        return not self.members.isdisjoint(around) or any(
            package in self.reached and not posixpath.relpath(path, package or ".").startswith(OWN_TARGETS)
            for package in around)


class Tree:
    """The manifests and the sources of one commit."""

    def __init__(self, commit: str, blobs: Blobs):
        self.blobs = blobs
        self.files = {}
        for entry in git("ls-tree", "-r", "-z", commit).split("\0"):
            if entry:
                about, path = entry.split("\t", 1)
                self.files[path] = about.split(" ")[2]
        self.packages = {posixpath.dirname(path) for path in self.files if posixpath.basename(path) == MANIFEST}
        self.workspaces = {root: self.workspace(root) for root in sorted(self.packages)
                           if WORKSPACE in self.manifest(root) or joined(root, LOCK) in self.files}

    def manifest(self, directory: str) -> dict:
        blob = self.files.get(joined(directory, MANIFEST))
        return self.blobs.manifest(blob) if blob else {}

    def listed(self, root: str) -> set[str]:
        """The packages a workspace's manifest lists, itself among them."""
        table = self.manifest(root).get(WORKSPACE, {})

        def among(directory: str, patterns: list[str]) -> bool:
            return any(fnmatch.fnmatchcase(directory, joined(root, pattern))
                       and directory.count("/") == joined(root, pattern).count("/") for pattern in patterns)

        found = {each for each in self.packages if among(each, table.get("members", []))
                 and not among(each, table.get("exclude", []))}
        return found | ({root} if "package" in self.manifest(root) else set())

    def by_path(self, package: str, *kinds: str) -> set[str]:
        """The packages one depends on by path, itself or as its workspace
        declares them."""
        found = set()
        for (_, _, name), spec in dependencies(self.manifest(package), *kinds).items():
            at = package
            if spec.get(WORKSPACE):
                at = next((each for each in above(package) if WORKSPACE in self.manifest(each)), "")
                spec = self.manifest(at).get(WORKSPACE, {}).get("dependencies", {}).get(name, {})
            if isinstance(spec, dict) and "path" in spec:
                found.add(joined(at, spec["path"]))
        return found

    def workspace(self, root: str) -> Workspace:
        found = Workspace(files={joined(root, MANIFEST), joined(root, LOCK)}, members=self.listed(root))
        for directory in above(root):
            found.files |= {joined(directory, name) for name in (
                "rust-toolchain", "rust-toolchain.toml", ".cargo/config", ".cargo/config.toml")}
        waiting = [(each, ("dependencies", "build-dependencies", "dev-dependencies")) for each in found.members]
        while waiting:
            package, kinds = waiting.pop()
            for each in self.by_path(package, *kinds) - found.members - found.reached:
                if not each.startswith(ROOT_INPUTS):
                    found.reached.add(each)
                    waiting.append((each, ("dependencies", "build-dependencies")))
        found.files |= self.included(found)
        return found

    def included(self, workspace: Workspace) -> set[str]:
        """The files the sources of a workspace name, and those that a named
        source names in turn, its modules among them."""
        found: set[str] = set()
        # A source, and where its modules lie where it is one that was named:
        # those of a package's own source are in the package.
        waiting = [(path, None) for path in self.files if path.endswith(".rs") and workspace.builds(path)]
        while waiting:
            path, modules_at = waiting.pop()
            files, modules = self.blobs.names(self.files[path])
            here = posixpath.dirname(path)
            # A source named by its path keeps its modules beside it, and a
            # module of its own keeps them in a directory of its name.
            named = [(each, posixpath.dirname(each)) for each in (joined(here, file) for file in files)]
            if modules_at is not None:
                named += [(joined(modules_at, file), joined(modules_at, name)) for name in modules
                          for file in (f"{name}.rs", f"{name}/mod.rs")]
            for each, at in named:
                if each not in found:
                    found.add(each)
                    if each.endswith(".rs") and each in self.files:
                        waiting.append((each, at))
        return found


def changed(commit: str) -> list[str]:
    """The files a commit changed, a merge's against each of its parents."""
    return git("diff-tree", "--root", "--no-commit-id", "--name-only", "--no-renames", "-r", "-m", "-z",
               commit).split("\0")[:-1]


def reached(paths: list[str], tree: Tree) -> list[str]:
    """The workspaces of `tree` that build from one of `paths`."""
    found = {root for root, workspace in tree.workspaces.items() if any(map(workspace.builds, paths))}
    if any(path.startswith(ROOT_INPUTS) for path in paths):
        found.add("")
    return [root or "." for root in sorted(found)]


def main() -> int:
    commits = sys.stdin.read().split()
    if not all(map(COMMIT.fullmatch, commits)):
        print("workspaces: every line is a commit's whole hash", file=sys.stderr)
        return 2
    blobs = Blobs()
    for commit in commits:
        for root in reached(changed(commit), Tree(commit, blobs)):
            print(commit, root)
    blobs.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
