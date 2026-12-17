#!/usr/bin/env python3
"""The files .cargo/mutants-wasm.toml lists, which compile for
wasm32-unknown-unknown or wasm32-wasip2 alone and are mutated there, as
mutants.sh reads them:

    python3 .github/scripts/mutants-wasm.py files [<package>]
    python3 .github/scripts/mutants-wasm.py crates

`files` writes every file the list names, one to a line, which the host's
run leaves out, or the files of one crate, which that crate's run takes.
`crates` writes each crate, what its mutants are tested by and the crates
whose tests are run in place of its own, joined by commas, a crate to a
line.

It exits 2 when the list is not what it reads."""
import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
LIST = ROOT / ".cargo/mutants-wasm.toml"
# What a crate's mutants are tested by, as mutants.sh runs each.
TESTS = {"node", "workerd", "deno", "wasmtime", "spin", "vectors"}
PACKAGE = re.compile(r"[a-z0-9][a-z0-9-]*")


class Unreadable(Exception):
    """The list is not what this script reads."""


def crates(path: pathlib.Path = LIST) -> list[dict]:
    """Each crate the list names, with its package, its tests, its files,
    each a source of a crate's `src/`, and the crates whose tests are run in
    place of its own, where it names them."""
    try:
        listed = tomllib.loads(path.read_text()).get("crate")
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise Unreadable(f"{path}: {error}") from error
    if not isinstance(listed, list) or not listed:
        raise Unreadable(f"{path} names no [[crate]]")
    seen: set[str] = set()
    for crate in listed:
        checked(path, crate, seen)
        seen.add(crate["package"])
    return listed


def checked(path: pathlib.Path, crate: dict, seen: set[str]) -> None:
    """Refuses `crate` of the list at `path` where it is not what this
    script reads, or names a package of `seen` again."""
    package, tests, files = crate.get("package"), crate.get("tests"), crate.get("files")
    if not {"package", "tests", "files"} <= set(crate) <= {"package", "tests", "files", "test-packages"}:
        raise Unreadable(f"{path}: a crate has package, tests, files and maybe test-packages, "
                         f"and {sorted(crate)} is not that")
    others = crate.get("test-packages", [package])
    if not isinstance(others, list) or not others or any(
            not isinstance(other, str) or not PACKAGE.fullmatch(other) for other in others):
        raise Unreadable(f"{path}: {package}'s test-packages are packages")
    if not isinstance(package, str) or not PACKAGE.fullmatch(package) or package in seen:
        raise Unreadable(f"{path}: {package!r} is no package, or is named twice")
    if tests not in TESTS:
        raise Unreadable(f"{path}: {package}'s tests are {tests!r}, not one of {sorted(TESTS)}")
    if not isinstance(files, list) or not files or any(
            not isinstance(file, str) or "/src/" not in file or not file.endswith(".rs") or ".." in file
            for file in files):
        raise Unreadable(f"{path}: {package}'s files are each a .rs file under a crate's src/")


def main(argv: list[str]) -> int:
    try:
        listed = crates()
        match argv:
            case ["files"]:
                print("".join(f"{file}\n" for crate in listed for file in crate["files"]), end="")
            case ["files", package]:
                print("".join(f"{file}\n" for crate in listed if crate["package"] == package
                              for file in crate["files"]), end="")
            case ["crates"]:
                print("".join(f"{crate['package']} {crate['tests']} {','.join(crate.get('test-packages', []))}\n"
                              for crate in listed), end="")
            case _:
                print(__doc__.split("\n\n")[1], file=sys.stderr)
                return 2
    except Unreadable as error:
        print(f"mutants-wasm: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
