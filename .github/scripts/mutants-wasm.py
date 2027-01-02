#!/usr/bin/env python3
"""The files .cargo/mutants-wasm.toml lists, which compile for
wasm32-unknown-unknown or wasm32-wasip2 alone and are mutated there, as
mutants.sh reads them:

    python3 .github/scripts/mutants-wasm.py files [<package>]
    python3 .github/scripts/mutants-wasm.py crates
    python3 .github/scripts/mutants-wasm.py tested <tests>
    python3 .github/scripts/mutants-wasm.py job <tests>
    python3 .github/scripts/mutants-wasm.py unmutated

`files` writes every file the list names, one to a line, which the host's
run leaves out, or the files of one crate, which that crate's run takes.
`crates` writes each crate, what its mutants are tested by and the crates
whose tests are run beside its own, joined by commas, a crate to a
line. `tested` writes the crates whose own tests those of one kind are, a
crate to a line, which the ordinary run of that kind runs once as they are,
and `job` the job of CI that does.

`unmutated` asks mutants.sh for every mutant of the listed files, whatever
changed, which builds nothing, and names each of their functions that has none. Such a file is compiled for no host, so no line of
it is in the coverage the suite is held to, and a mutant some test notices
is what shows that a test runs the function. cargo-mutants makes none of a
function that is `unsafe`, that a macro writes, or that answers an `impl
Future` and holds no operator to change, so nothing would tell of one no test
runs: a crate names it under `unmutated`, with what runs it. A method `new`
has none either, and is passed over where its file has a mutant, as the value
it makes is what the others are called on. It exits 1 where a function is not
named, or is named and has a mutant or is not there.

It exits 2 when the list is not what it reads."""
import os
import pathlib
import re
import subprocess
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LIST = ROOT / ".cargo/mutants-wasm.toml"
# What a crate's mutants are tested by, as mutants.sh runs each.
TESTS = {"node", "workerd", "deno", "wasmtime", "spin", "vectors"}
# The job of CI that runs the same tests once, as they are, which tells of
# one that fails. test_hosted.py holds each to its workflow.
JOBS = {"node": "wasm", "workerd": "adapters / workerd", "deno": "adapters / deno-kv",
        "wasmtime": "adapters / wasmtime", "spin": "adapters / spin", "vectors": "rust / vectors"}
PACKAGE = re.compile(r"[a-z0-9][a-z0-9-]*")


class Unreadable(Exception):
    """The list is not what this script reads."""


def crates(path: pathlib.Path = LIST) -> list[dict]:
    """Each crate the list names, with its package, its tests, its files,
    each a source of a crate's `src/`, and the crates whose tests are run
    beside its own, where it names them."""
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
    known = {"package", "tests", "files", "test-packages", "unmutated"}
    if not {"package", "tests", "files"} <= set(crate) <= known:
        raise Unreadable(f"{path}: a crate has package, tests, files and maybe test-packages and unmutated, "
                         f"and {sorted(crate)} is not that")
    others = crate.get("test-packages", [package])
    if not isinstance(others, list) or not others or any(
            not isinstance(other, str) or not PACKAGE.fullmatch(other) for other in others):
        raise Unreadable(f"{path}: {package}'s test-packages are packages")
    if not explained(crate.get("unmutated", []), files):
        raise Unreadable(f"{path}: each of {package}'s unmutated says why, and names functions of its files, "
                         "`<file>:<function>`")
    if not isinstance(package, str) or not PACKAGE.fullmatch(package) or package in seen:
        raise Unreadable(f"{path}: {package!r} is no package, or is named twice")
    if tests not in TESTS:
        raise Unreadable(f"{path}: {package}'s tests are {tests!r}, not one of {sorted(TESTS)}")
    if not isinstance(files, list) or not files or any(
            not isinstance(file, str) or "/src/" not in file or not file.endswith(".rs") or ".." in file
            for file in files):
        raise Unreadable(f"{path}: {package}'s files are each a .rs file under a crate's src/")


def explained(reasons: object, files: object) -> bool:
    """Whether each of `reasons` says why, and names functions of `files`."""
    if not isinstance(reasons, list) or not isinstance(files, list):
        return False
    for given in reasons:
        if not isinstance(given, dict) or set(given) != {"why", "functions"}:
            return False
        why, names = given["why"], given["functions"]
        if not isinstance(why, str) or not why.strip() or not isinstance(names, list) or not names:
            return False
        if any(not isinstance(name, str) or name.rpartition(":")[0] not in files for name in names):
            return False
    return True


# What holds a brace, or the word `fn`, and is no code: a comment, a string,
# raw or not, and a character, which a lifetime is not.
NO_CODE = re.compile("|".join([
    r"//[^\n]*", r"/\*.*?\*/", r'r(#*)".*?"\1', r'"(?:\\.|[^"\\])*"',
    r"'\\u\{[^}]*\}'", r"'\\.[^']*'", r"'[^'\\\n]'"]), re.S)
FUNCTION = re.compile(r"\bfn\s+([a-z_][a-z0-9_]*)")
MUTANT = re.compile(r"([^:\s]+\.rs):(\d+):\d+: .")


def code(source: str) -> str:
    """`source` with a space for each character that is no code."""
    return NO_CODE.sub(lambda found: re.sub(r"[^\n]", " ", found.group()), source)


def functions(source: str) -> list[tuple[str, int, int]]:
    """The name of each function `source` writes that holds anything, with
    the lines its name and its last brace are on. One without a body, as a
    trait declares one, runs nothing, and neither does an empty one."""
    written = code(source)
    named = []
    for found in FUNCTION.finditer(written):
        # The body opens at the first brace outside the brackets of the
        # signature, and a `;` there says there is none.
        at, depth = found.end(), 0
        while at < len(written) and (depth or written[at] not in "{;"):
            depth += {"(": 1, "[": 1, ")": -1, "]": -1}.get(written[at], 0)
            at += 1
        if at == len(written) or written[at] == ";":
            continue
        start = at
        depth = 1
        while depth and at + 1 < len(written):
            at += 1
            depth += {"{": 1, "}": -1}.get(written[at], 0)
        if written[start + 1:at].strip():
            named.append((found.group(1), written.count("\n", 0, found.start()) + 1, written.count("\n", 0, at) + 1))
    return named


def mutated() -> str:
    """Every mutant of the listed files, a mutant to a line."""
    run = subprocess.run([HERE / "mutants.sh", "--wasm", "--list"], stdout=subprocess.PIPE, text=True, check=False,
                         env={**os.environ, "EVENT": "everything"})
    if run.returncode != 0:
        raise Unreadable(f"mutants.sh listed no mutants, and ended with {run.returncode}")
    return run.stdout


def untested(held: list[tuple[str, int, int]], lines: set[int]) -> list[tuple[str, int]]:
    """The functions of a file, `held` as `functions` names them, with no
    mutant on its `lines`, and the line each starts on."""
    found = []
    for name, first, last in held:
        # A mutant within a function that is in another is the inner one's
        # alone.
        inner = [(a, b) for _, a, b in held if first < a and b < last]
        own = any(first <= line <= last and not any(a <= line <= b for a, b in inner) for line in lines)
        if not own and not (name == "new" and lines):
            found.append((name, first))
    return found


def unmutated(listed: list[dict], mutants: str, root: pathlib.Path = ROOT) -> list[str]:
    """What is wrong with the functions of the files of `listed` that have
    none of `mutants`, a mutant to a line as cargo-mutants lists them."""
    lines: dict[str, set[int]] = {}
    for found in MUTANT.finditer(mutants):
        lines.setdefault(found.group(1), set()).add(int(found.group(2)))
    if not lines:
        return ["no mutant was listed, so nothing is known of any function"]
    wrong = []
    for crate in listed:
        reasons = {name for given in crate.get("unmutated", []) for name in given["functions"]}
        used = set()
        for file in crate["files"]:
            for name, first in untested(functions((root / file).read_text()), lines.get(file, set())):
                if f"{file}:{name}" in reasons:
                    used.add(f"{file}:{name}")
                else:
                    wrong.append(f"{file}:{first}: {name} has no mutant, so nothing shows that a test runs it")
        wrong += [f"{crate['package']} says why {name} has no mutant, and it has one or is not there"
                  for name in sorted(reasons - used)]
    return wrong


def tested(tests: str, listed: list[dict]) -> list[str]:
    """The crates whose tests of the kind `tests` test a crate of `listed`:
    its own, or those of the crates it names."""
    return sorted({package for crate in listed if crate["tests"] == tests
                   for package in crate.get("test-packages", [crate["package"]])})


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
            case ["tested", tests] if tests in TESTS:
                print("".join(f"{package}\n" for package in tested(tests, listed)), end="")
            case ["job", tests] if tests in TESTS:
                print(JOBS[tests])
            case ["unmutated"]:
                wrong = unmutated(listed, mutated())
                print("".join(f"::error::{one}\n" for one in wrong), end="")
                return 1 if wrong else 0
            case _:
                print(__doc__.split("\n\n")[1], file=sys.stderr)
                return 2
    except Unreadable as error:
        print(f"mutants-wasm: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
