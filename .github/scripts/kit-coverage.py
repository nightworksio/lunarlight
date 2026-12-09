"""The coverage floor of a Clover report, as PHPUnit writes one:
python3 .github/scripts/kit-coverage.py <clover.xml> <floor>

A statement is run when its `count` is more than nought. The report passes
when the share of statements run is at least <floor> percent, and fails
naming each statement no test ran, as `<file>:<line>`. A report with no
statement in it is no proof that every line ran, and fails too."""
import pathlib
import sys
import xml.etree.ElementTree as ElementTree


def missed(report: str) -> tuple[int, list[str]]:
    """How many statements the report holds, and each that no test ran."""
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


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print("usage: kit-coverage.py <clover.xml> <floor>", file=sys.stderr)
        return 2
    statements, found = missed(pathlib.Path(argv[1]).read_text())
    floor = float(argv[2])
    if statements == 0:
        print("kit-coverage: the report holds no statement")
        return 1
    run = statements - len(found)
    share = 100 * run / statements
    print(f"kit-coverage: {run} of {statements} statements run, {share:.2f}%, and the floor is {floor:g}%")
    if share >= floor:
        return 0
    print("kit-coverage: each statement no test ran:")
    for place in found:
        print(f"  {place}")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
