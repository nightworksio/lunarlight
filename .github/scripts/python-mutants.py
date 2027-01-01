"""What a shard tests of a Python package's mutants, and what its tests missed:
python .github/scripts/python-mutants.py deal <session> <shard> <shards>
python .github/scripts/python-mutants.py missed <session> <skips>

python.sh's mutants step runs both from packages/python, with the Python
Cosmic Ray is installed in, over <session>, Cosmic Ray's database of a
package's mutants.

`deal` leaves <session> with the mutants of <shard> of <shards> to test, each
<shards>th of them in the order they are written, and prints how many. A
file's mutants are so spread over every shard: one of `secret` has some 1,600,
each tested for the better part of half a minute. A mutant inside an
annotation of a file with `from __future__ import annotations` is no shard's:
Python keeps such an annotation as text, so the program is the same with it,
and mypy is what reads it.

`missed`, once Cosmic Ray has tested them, names each mutant the tests did
not notice, each whose tests ran out of time and each that never ran, and
exits 1 where there is one. A mutant <skips> names, packages/python/mutants.toml,
is told with its reason and not held against the tests. An entry gives the
`file`, the `operator` and the `line` as it is written, since a line's number
moves with the code above it.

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


def dealt(items: list, shard: int, shards: int) -> tuple[list, list]:
    """Of the mutants of a session: those of `shard`, and every other. The
    session gives them in no order, by a name made anew in each shard."""
    sources: dict[str, Source] = {}
    tested, left = [], []
    for item in items:
        [mutation] = item.mutations
        file = str(mutation.module_path)
        if file not in sources:
            sources[file] = Source(file)
        (left if sources[file].annotates(tuple(mutation.start_pos)) else tested).append(
            ((file, *mutation.start_pos, mutation.operator_name, mutation.occurrence), item))
    tested.sort(key=lambda each: each[0])
    own = [item for _, item in tested[shard::shards]]
    others = [item for index, (_, item) in enumerate(tested) if index % shards != shard]
    return own, others + [item for _, item in left]


def deal(session: str, shard: int, shards: int) -> int:
    from cosmic_ray.work_db import WorkDB, use_db
    from cosmic_ray.work_item import WorkerOutcome, WorkResult

    with use_db(session, WorkDB.Mode.open) as db:
        own, others = dealt(list(db.work_items), shard, shards)
        db.set_multiple_results([item.job_id for item in others],
                                WorkResult(worker_outcome=WorkerOutcome.SKIPPED, output="not of this shard"))
    print(len(own))
    return 0


def judged(missed: list[tuple[object, str]], skipped: dict[tuple[str, str, str], str]) -> tuple[list[str], list[str]]:
    """Of each mutation missed and how: what is held against the tests, and
    what <skips> names."""
    sources: dict[str, Source] = {}
    held, named = [], []
    for mutation, why in missed:
        file = str(mutation.module_path)
        if file not in sources:
            sources[file] = Source(file)
        source = sources[file]
        line = mutation.start_pos[0]
        said = f"{file}:{line} {mutation.operator_name} #{mutation.occurrence}: {why}"
        reason = skipped.get((file, mutation.operator_name, source.lines[line - 1].strip()))
        if reason is not None:
            named.append(f"{said}, skipped: {reason}")
        else:
            held.append(said)
    return held, named


def missed_of(session: str, skipped: dict[tuple[str, str, str], str]) -> int:
    from cosmic_ray.work_db import WorkDB, use_db
    from cosmic_ray.work_item import TestOutcome, WorkerOutcome

    with use_db(session, WorkDB.Mode.open) as db:
        never = [(each, "never run") for item in db.pending_work_items for each in item.mutations]
        missed, count = [], 0
        for item, result in db.completed_work_items:
            if result.worker_outcome == WorkerOutcome.SKIPPED:
                continue
            count += 1
            if result.test_outcome == TestOutcome.SURVIVED:
                why = "survived"
            elif result.output == "timeout":
                why = "its tests ran out of time"
            elif result.worker_outcome != WorkerOutcome.NORMAL:
                why = f"the worker ended {result.worker_outcome}"
            else:
                continue
            missed += [(each, why) for each in item.mutations]
    held, named = judged(missed, skipped)
    # One never run was judged by nothing, so no skip answers for it.
    held += [f"{each.module_path}:{each.start_pos[0]} {each.operator_name} #{each.occurrence}: {why}"
             for each, why in never]
    print(f"python: {count} mutants, {len(held)} missed, {len(named)} skipped with a reason")
    for line in sorted(held) + sorted(named):
        print(f"  {line}")
    return 1 if held else 0


def main(argv: list[str]) -> int:
    try:
        match argv:
            case ["deal", session, shard, shards] if shard.isdigit() and shards.isdigit() and int(shard) < int(shards):
                return deal(session, int(shard), int(shards))
            case ["missed", session, listed]:
                return missed_of(session, skips(pathlib.Path(listed)))
            case _:
                print(__doc__.split("\n\n")[0], file=sys.stderr)
    except (Unreadable, SyntaxError, OSError) as error:
        print(f"python-mutants: {error}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
