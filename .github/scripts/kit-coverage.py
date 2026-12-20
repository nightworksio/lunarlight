"""The coverage floor of a report, a Clover one as PHPUnit writes it or an
lcov one as cargo llvm-cov writes it:
python3 .github/scripts/kit-coverage.py <report> <floor>

In Clover, a statement is run when its `count` is more than nought. In
lcov, a line is run when any instance of its function runs it: `DA:<line>,
<count>` is a line and how often an instance ran it, and a line written
more than once, for each instance or each run, is run when any count of it
is more than nought. A report that begins with `<` is Clover, and any other
is lcov. The report is a file below the working directory, where the
project's suite left it: a path that leads out of it, by `..`, a symlink or
from the root, is refused, so the script reads no file it was not run
beside. The report passes when the share run is at least <floor> percent,
and fails naming each statement or line no test ran, as `<file>:<line>`, a
file below the working directory named from it. A report with nothing in
it is no proof that everything ran, and fails too. Lunarlight's own gate
holds its workspace to its floor with it, and lunarlight-check coverage
any project's."""
import os
import pathlib
import sys
import xml.etree.ElementTree as ElementTree


def clover(report: str) -> tuple[int, list[str]]:
    """How many statements a Clover report holds, and each that no test
    ran."""
    root = ElementTree.fromstring(report)
    statements = 0
    found = []
    for file in root.iter("file"):
        name = file.get("name", "")
        for line in file.iter("line"):
            if line.get("type") != "stmt":
                continue
            statements += 1
            if int(line.get("count", "0")) == 0:
                found.append(f"{name}:{line.get('num')}")
    return statements, found


def lcov(report: str) -> tuple[int, list[str]]:
    """How many lines an lcov report holds, and each that no instance ran."""
    here = pathlib.Path.cwd().resolve()
    file = ""
    run: dict[tuple[str, int], bool] = {}
    for line in report.splitlines():
        if line.startswith("SF:"):
            file = named(line[3:], here)
        elif line.startswith("DA:"):
            number, count = line[3:].split(",")[:2]
            place = (file, int(number))
            run[place] = run.get(place, False) or int(count) > 0
    return len(run), [f"{name}:{number}" for (name, number), ran in run.items() if not ran]


def named(file: str, here: pathlib.Path) -> str:
    """`file` named from `here` where it is below it, and as written
    otherwise. The name is read as written, `..` and all, and nothing on
    the disk is asked of it: a report names files as the tool that wrote it
    found them, from the working directory's own path, and a name the
    report holds is no path to look up. A file named by a path through a
    symlink is therefore not merged with its real path; cargo llvm-cov
    names every file by the real path cargo builds it from, so none of its
    reports names one twice."""
    try:
        return pathlib.PurePath(os.path.normpath(here / file)).relative_to(here).as_posix()
    except ValueError:
        return file


def below_here(given: str) -> pathlib.Path:
    """`given` as the path it names below the working directory, its
    symlinks followed, or ValueError where that is not below it."""
    here = os.path.realpath(os.getcwd())
    found = os.path.realpath(os.path.join(here, given))
    if os.path.commonpath([here, found]) != here:
        raise ValueError(f"{given} is not below the working directory {here}")
    return pathlib.Path(found)


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print("usage: kit-coverage.py <report> <floor>", file=sys.stderr)
        return 2
    try:
        text = below_here(argv[1]).read_text()
    except ValueError as error:
        print(f"kit-coverage: {error}", file=sys.stderr)
        return 2
    xml = text.lstrip().startswith("<")
    what = "statements" if xml else "lines"
    total, found = clover(text) if xml else lcov(text)
    floor = float(argv[2])
    if total == 0:
        print(f"kit-coverage: the report holds no {what[:-1]}")
        return 1
    run = total - len(found)
    share = 100 * run / total
    print(f"kit-coverage: {run} of {total} {what} run, {share:.2f}%, and the floor is {floor:g}%")
    if share >= floor:
        return 0
    print(f"kit-coverage: each {what[:-1]} no test ran:")
    for place in found:
        print(f"  {place}")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
