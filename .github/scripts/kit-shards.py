"""The shards a tier of kit-ts.yml runs its commands in, and the one answer
of all of them:

  python3 kit-shards.py plan <shards> [<plan>]
      writes `shards=`, the indices of the shards that run, a JSON list, to
      $GITHUB_OUTPUT, or prints it where there is none: those <plan> lists,
      what the tier's `mutants-plan` command printed, or every one of
      <shards> where there is no plan
  python3 kit-shards.py verdict <shards> <reported>
      how each shard of <shards>, a JSON list, ended, and whether all
      passed: each wrote `success` or `failure` to the file of its index in
      <reported>

A plan lists at least one shard, each once and below <shards>: a matrix
of none fails the run before any job starts, and one past the count would
mutate nothing. A shard that left no file, as one cancelled, timed out or
failed before its verdict leaves none, failed: what it would have tested
went untested. <reported> is a directory below the working directory,
where the job downloaded the shards' files: a path that leads out of it,
by `..`, a symlink or from the root, is refused, so `verdict` reads no file
it was not run beside. `verdict` exits 1 where a shard did not pass, and
both exit 2 when they are given what they cannot read."""
import json
import os
import pathlib
import sys


def count(given: str) -> int:
    if not given.isdigit() or int(given) == 0:
        raise ValueError(f"{given!r} is no count of shards, a whole number above 0")
    return int(given)


def indices(given: str, below: int | None = None) -> list[int]:
    """The shards a JSON list names, each a whole number from 0, and below
    `below` where it is given."""
    try:
        listed = json.loads(given)
    except json.JSONDecodeError as error:
        raise ValueError(f"{given!r} is no JSON list of shards: {error}") from error
    if (not isinstance(listed, list) or not listed or len(set(map(str, listed))) != len(listed)
            or not all(type(shard) is int and shard >= 0 and (below is None or shard < below) for shard in listed)):
        raise ValueError(f"{given!r} is no list of shards, each once, from 0"
                         + (f" and below {below}" if below is not None else ""))
    return listed


def plan(argv: list[str]) -> int:
    shards = count(argv[0])
    taken = indices(argv[1], shards) if len(argv) > 1 else list(range(shards))
    line = f"shards={json.dumps(taken, separators=(',', ':'))}"
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write(line + "\n")
    print(f"kit: {len(taken)} of {shards} shards run, {line}")
    return 0


def below_here(given: str) -> pathlib.Path:
    """`given` as the path it names below the working directory, its
    symlinks followed, or ValueError where that is not below it."""
    here = os.path.realpath(os.getcwd())
    found = os.path.realpath(os.path.join(here, given))
    if os.path.commonpath([here, found]) != here:
        raise ValueError(f"{given} is not below the working directory {here}")
    return pathlib.Path(found)


def verdict(argv: list[str]) -> int:
    reported = below_here(argv[1])
    failed = []
    for shard in indices(argv[0]):
        path = reported / str(shard)
        said = path.read_text(encoding="utf-8").strip() if path.is_file() else ""
        print(f"kit: shard {shard} {'ended ' + said if said else 'reported nothing'}")
        if said != "success":
            failed.append(shard)
    if failed:
        print(f"::error::kit: of the shards, {', '.join(map(str, failed))} did not pass")
        return 1
    return 0


def main(argv: list[str]) -> int:
    try:
        match argv:
            case ["plan", _] | ["plan", _, _]:
                return plan(argv[1:])
            case ["verdict", _, _]:
                return verdict(argv[1:])
        raise ValueError("usage: kit-shards.py plan <shards> [<plan>] | verdict <shards> <reported>")
    except (OSError, ValueError) as error:
        print(f"kit-shards: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
