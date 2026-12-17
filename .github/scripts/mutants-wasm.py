"""The files .cargo/mutants-wasm.toml lists, which compile for
wasm32-unknown-unknown alone and are mutated there, as mutants.sh reads
them:

    python3 .github/scripts/mutants-wasm.py files [<package>]
    python3 .github/scripts/mutants-wasm.py crates

`files` writes every file the list names, one to a line, which the host's
run leaves out, or the files of one crate, which that crate's run takes.
`crates` writes each crate and what its mutants are tested by, `node` or
`workerd`, a crate to a line.

It exits 2 when the list is not what it reads."""
import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
LIST = ROOT / ".cargo/mutants-wasm.toml"
# What a crate's mutants are tested by, as mutants.sh runs each.
TESTS = {"node", "workerd"}
PACKAGE = re.compile(r"[a-z0-9][a-z0-9-]*")


class Unreadable(Exception):
    """The list is not what this script reads."""


def crates(path: pathlib.Path = LIST) -> list[dict]:
    """Each crate the list names, with its package, its tests and its
    files, each file under the crate's own `src/`."""
    try:
        listed = tomllib.loads(path.read_text()).get("crate")
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise Unreadable(f"{path}: {error}") from error
    if not isinstance(listed, list) or not listed:
        raise Unreadable(f"{path} names no [[crate]]")
    seen: set[str] = set()
    for crate in listed:
        package, tests, files = crate.get("package"), crate.get("tests"), crate.get("files")
        if set(crate) != {"package", "tests", "files"}:
            raise Unreadable(f"{path}: a crate has package, tests and files, and {sorted(crate)} is not that")
        if not isinstance(package, str) or not PACKAGE.fullmatch(package) or package in seen:
            raise Unreadable(f"{path}: {package!r} is no package, or is named twice")
        if tests not in TESTS:
            raise Unreadable(f"{path}: {package}'s tests are {tests!r}, not one of {sorted(TESTS)}")
        if not isinstance(files, list) or not files or any(
                not isinstance(file, str) or not file.startswith(f"crates/{package}/src/") or not file.endswith(".rs")
                for file in files):
            raise Unreadable(f"{path}: {package}'s files are each a .rs file under crates/{package}/src/")
        seen.add(package)
    return listed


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
                print("".join(f"{crate['package']} {crate['tests']}\n" for crate in listed), end="")
            case _:
                print(__doc__.split("\n\n")[1], file=sys.stderr)
                return 2
    except Unreadable as error:
        print(f"mutants-wasm: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
