#!/usr/bin/env python3
"""A run of the workspace's tests that goes on past a crate whose tests do
not build:

    unbuilt.py cargo nextest run <--workspace | -p <crate>...> --all-features [<argument>...]

Neither cargo test nor nextest runs one test where one crate's do not build:
`--no-fail-fast` is of tests that fail, and `--keep-going` is a flag of cargo
build, which neither takes. So where the command ends by a build that failed,
and only there, the tests are built once more past every crate that does not,
each error said, and the command is asked again for the crates whose tests
all built. The run ends as the first did all the same. Where the build
passes, this is the command and nothing else."""
import json
import subprocess
import sys

# What nextest ends by where cargo could not build the tests.
UNBUILT = 101


def selected(command: list[str], every: list[str]) -> list[str]:
    """The crates the command names, or every one of the workspace."""
    named = [command[at + 1] for at, word in enumerate(command[:-1]) if word == "-p"]
    return named or every


def over(command: list[str], crates: list[str]) -> list[str]:
    """The command, over `crates` in place of those it names."""
    kept, skip = [], False
    for word in command:
        if skip or word in ("-p", "--workspace"):
            skip = word == "-p" and not skip
            continue
        kept.append(word)
    return [*kept, *(word for crate in crates for word in ("-p", crate))]


def built(stdout: str) -> set[tuple]:
    """Each target cargo says it built: its package, kinds and name, and
    whether that was its tests."""
    found = set()
    for line in stdout.splitlines():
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


def main(command: list[str]) -> int:
    ended = subprocess.run(command, check=False).returncode
    if ended != UNBUILT:
        return ended
    told = subprocess.run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
                          stdout=subprocess.PIPE, text=True, check=False)
    if told.returncode:
        return ended
    packages = {package["name"]: package for package in json.loads(told.stdout)["packages"]}
    crates = selected(command, sorted(packages))
    print("unbuilt: the tests do not all build, so each crate's are built past those that fail", flush=True)
    build = ["cargo", "build", *over([], crates), "--all-features", "--locked", "--bins", "--tests", "--examples",
             "--keep-going", "--message-format=json-render-diagnostics"]
    found = built(subprocess.run(build, stdout=subprocess.PIPE, text=True, check=False).stdout)
    ready = [crate for crate in crates if whole(packages[crate], found)]
    missing = [crate for crate in crates if crate not in ready]
    if ready and missing:
        subprocess.run(over(command, ready), check=False)
    if missing:
        print(f"::error::the tests of these do not build, and none of theirs ran: {' '.join(missing)}")
    return ended


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
