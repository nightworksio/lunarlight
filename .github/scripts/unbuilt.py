#!/usr/bin/env python3
"""Which crates' tests all built, for unbuilt.sh:

    { cargo metadata --no-deps --format-version 1;
      cargo build --keep-going --message-format=json-render-diagnostics ...; } | unbuilt.py

prints a line for each crate of the workspace, in the order of their names:
`built <crate>` or `unbuilt <crate>`. One the build was not asked for is
among the unbuilt."""
import json
import sys
from collections.abc import Iterable


def built(said_by_cargo: Iterable[str]) -> set[tuple]:
    """Each target cargo says it built: its package, kinds and name, and
    whether that was its tests."""
    found = set()
    for line in said_by_cargo:
        said = json.loads(line) if line.startswith("{") else {}
        if said.get("reason") == "compiler-artifact":
            target = said["target"]
            found.add((said["package_id"], tuple(target["kind"]), target["name"], said["profile"]["test"]))
    return found


def whole(package: dict, found: set[tuple]) -> bool:
    """Whether every target of the package a run of its tests builds is in
    `found`: the tests of each that has them, and each program."""
    for target in package["targets"]:
        kind = tuple(target["kind"])
        if kind in (("bench",), ("custom-build",)):
            continue
        made = {test for test in (True, False) if (package["id"], kind, target["name"], test) in found}
        if kind == ("example",):
            missing = not made
        else:
            missing = (target["test"] and True not in made) or (kind == ("bin",) and False not in made)
        if missing:
            return False
    return True


def main() -> None:
    packages = json.loads(sys.stdin.readline())["packages"]
    found = built(sys.stdin)
    for package in sorted(packages, key=lambda package: package["name"]):
        print("built" if whole(package, found) else "unbuilt", package["name"])


if __name__ == "__main__":
    main()
