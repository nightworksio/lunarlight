"""What the tests of a Python package missed of its mutants:
python .github/scripts/python-mutants.py <session> <skips>

python.sh's mutants step runs it from packages/python once Cosmic Ray has
tested every mutant of <session>, its database, with the Python Cosmic Ray
is installed in. It names each mutant the tests did not notice, each whose
tests ran out of time and each that never ran, and exits 1 where there is
one.

Two kinds are told and not held against the tests:

- a mutant inside an annotation of a file with `from __future__ import
  annotations`: Python keeps such an annotation as text, so the program is
  the same with it, and mypy is what reads it;
- a mutant <skips> names, packages/python/mutants.toml, with its reason. An
  entry gives the `file`, the `operator` and the `line` as it is written,
  since a line's number moves with the code above it.

An entry whose file holds no such line is a skip of nothing, and it exits 2
naming it, as it does where it is given what it cannot read."""
import ast
import pathlib
import sys
import tomllib

KEYS = {"file", "operator", "line", "reason"}


class Unreadable(Exception):
    """What was given cannot be read, and why."""


def skips(path: pathlib.Path) -> dict[tuple[str, str, str], str]:
    """The reason of each mutant <skips> names, by its file, its operator
    and its line."""
    try:
        listed = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise Unreadable(f"{path}: {error}") from error
    entries = listed.get("skip", [])
    if set(listed) - {"skip"} or not isinstance(entries, list):
        raise Unreadable(f"{path} holds [[skip]] entries and nothing else")
    found = {}
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != KEYS \
                or not all(isinstance(value, str) and value.strip() for value in entry.values()):
            raise Unreadable(f"{path}: an entry gives a {', a '.join(sorted(KEYS))}, each a text, and not {entry}")
        try:
            lines = pathlib.Path(entry["file"]).read_text(encoding="utf-8").splitlines()
        except (OSError, ValueError) as error:
            raise Unreadable(f"{path}: {error}") from error
        if entry["line"] not in [line.strip() for line in lines]:
            raise Unreadable(f"{path}: {entry['file']} has no line `{entry['line']}`, so its skip is of nothing")
        found[entry["file"], entry["operator"], entry["line"]] = entry["reason"]
    return found


class Source:
    """A file as it is written: its lines, and where its annotations are."""

    def __init__(self, path: str) -> None:
        text = pathlib.Path(path).read_text(encoding="utf-8")
        self.lines = text.split("\n")
        tree = ast.parse(text)
        as_text = any(isinstance(node, ast.ImportFrom) and node.module == "__future__"
                      and any(name.name == "annotations" for name in node.names) for node in tree.body)
        self.annotations = [self.span(each) for node in ast.walk(tree) if as_text
                            for each in (getattr(node, "annotation", None), getattr(node, "returns", None))
                            if isinstance(each, ast.AST)]

    def span(self, node: ast.AST) -> tuple[tuple[int, int], tuple[int, int]]:
        return (self.place(node.lineno, node.col_offset), self.place(node.end_lineno, node.end_col_offset))

    def place(self, line: int, column: int) -> tuple[int, int]:
        """A place as Cosmic Ray counts it, in characters, where ast counts a
        line's bytes."""
        return line, len(self.lines[line - 1].encode()[:column].decode())

    def annotates(self, place: tuple[int, int]) -> bool:
        return any(start <= place < end for start, end in self.annotations)


def judged(missed: list[tuple[object, str]], skipped: dict[tuple[str, str, str], str]) -> tuple[list[str], list[str], int]:
    """Of each mutation missed and how: what is held against the tests, what
    <skips> names, and how many change an annotation alone."""
    sources: dict[str, Source] = {}
    held, named, annotated = [], [], 0
    for mutation, why in missed:
        file = str(mutation.module_path)
        if file not in sources:
            sources[file] = Source(file)
        source = sources[file]
        line, column = mutation.start_pos
        said = f"{file}:{line} {mutation.operator_name} #{mutation.occurrence}: {why}"
        reason = skipped.get((file, mutation.operator_name, source.lines[line - 1].strip()))
        if source.annotates((line, column)):
            annotated += 1
        elif reason is not None:
            named.append(f"{said}, skipped: {reason}")
        else:
            held.append(said)
    return held, named, annotated


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__.split("\n\n")[0], file=sys.stderr)
        return 2
    from cosmic_ray.work_db import WorkDB, use_db
    from cosmic_ray.work_item import TestOutcome, WorkerOutcome

    try:
        skipped = skips(pathlib.Path(argv[1]))
        with use_db(argv[0], WorkDB.Mode.open) as db:
            never = [(each, "never run") for item in db.pending_work_items for each in item.mutations]
            missed, count = [], 0
            for item, result in db.completed_work_items:
                count += 1
                if result.test_outcome == TestOutcome.SURVIVED:
                    why = "survived"
                elif result.output == "timeout":
                    why = "its tests ran out of time"
                elif result.worker_outcome not in (WorkerOutcome.NORMAL, WorkerOutcome.SKIPPED):
                    why = f"the worker ended {result.worker_outcome}"
                else:
                    continue
                missed += [(each, why) for each in item.mutations]
        held, named, annotated = judged(missed, skipped)
        # One never run was judged by nothing, so no skip answers for it.
        held += [f"{each.module_path}:{each.start_pos[0]} {each.operator_name} #{each.occurrence}: {why}"
                 for each, why in never]
    except (Unreadable, SyntaxError, OSError) as error:
        print(f"python-mutants: {error}", file=sys.stderr)
        return 2
    print(f"python: {count} mutants, {len(held)} missed, {len(named)} skipped with a reason, "
          f"{annotated} of an annotation no run reads")
    for line in held + named:
        print(f"  {line}")
    return 1 if held else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
