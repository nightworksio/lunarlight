"""The fixture's vector runner, as vectors/README.md says a runner is
written: python3 runner.py <vectors directory> <component>

It answers each case below the component's directory with the sum of its
input's a and b, and writes a line of JSON for each. Its exit status is 0
when every case passed, 1 when one failed or there was none, and 2 when it
could not run."""
import json
import pathlib
import sys


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print("usage: runner.py <vectors directory> <component>", file=sys.stderr)
        return 2
    root = pathlib.Path(argv[1]) / argv[2]
    outcomes = []
    for path in sorted(root.rglob("*.json")):
        vector = json.loads(path.read_text())
        case = path.relative_to(root).with_suffix("").as_posix()
        outcome = "pass" if vector["input"]["a"] + vector["input"]["b"] == vector["expect"]["ok"]["sum"] else "fail"
        print(json.dumps({"component": argv[2], "case": case, "outcome": outcome}))
        outcomes.append(outcome)
    return 0 if outcomes and set(outcomes) == {"pass"} else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
