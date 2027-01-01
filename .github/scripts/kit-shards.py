"""The shards a tier of kit-ts.yml runs its commands in, and the one answer
of all of them:

  python3 kit-shards.py plan <shards> [<plan>]
      writes `shards=`, the indices of the shards that run, a JSON list, to
      $GITHUB_OUTPUT, or prints it where there is none: those <plan> lists,
      what the tier's `mutants-plan` command printed, or every one of
      <shards> where there is no plan
      With LEDGER, the directory kit-ledger.sh fetched a proof of an earlier
      run of the same pull request into, the shards that passed there are
      left out, and `held=` names them
  python3 kit-shards.py verdict <shards> <reported>
      how each shard of <shards>, a JSON list, ended, and whether all
      passed: each wrote `success` or `failure` to the file of its index in
      <reported>
  python3 kit-shards.py passed <shards> <held> <reported> <count> <base>
      what the run keeps for the pull request's next one, as JSON: the
      shards of <shards> that passed and those of <held>, of <count>, over
      the change since <base>

A shard that passed is not run again only where its answer must be the same:
the proof was made over as many shards and from the same base (BASE), and
what changed since reaches no mutant (`reached.txt`, by the caller's
mutants-reached). Any other proof, or one that is not what `passed` writes,
holds no shard. Where every shard a plan lists is held, none runs, `[]`, and
`verdict` of none passes.

A plan lists at least one shard, each once and below <shards>: a matrix
of none fails the run before any job starts, and one past the count would
mutate nothing. A shard that left no file, as one cancelled, timed out or
failed before its verdict leaves none, failed: what it would have tested
went untested. <reported> is a directory below the working directory,
where the job downloaded the shards' files: a path that leads out of it,
by `..`, a symlink or from the root, is refused, so `verdict` reads no file
it was not run beside. `verdict` exits 1 where a shard did not pass, and
each exits 2 when it is given what it cannot read."""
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


def written(listed: list[int]) -> str:
    return json.dumps(listed, separators=(",", ":"))


def passed_before(ledger: pathlib.Path, shards: int, base: str) -> set[int]:
    """The shards that passed in the earlier run whose proof is in `ledger`,
    where it was of as many `shards` from the same `base` and nothing since
    reaches a mutant; none where any of that is not so, or not said."""
    for directory in sorted(ledger.glob("proven-*")):
        reached = directory / "reached.txt"
        if not base or not reached.is_file() or reached.read_text(encoding="utf-8").strip():
            continue
        try:
            proof = json.loads((directory / "passed.json").read_text(encoding="utf-8"))
            if proof["shards"] == shards and proof["base"] == base and proof["passed"]:
                return set(indices(json.dumps(proof["passed"]), shards))
        except (OSError, ValueError, KeyError, TypeError) as error:
            print(f"kit: the proof in {directory.name} cannot be read, so it holds no shard: {error!r}")
    return set()


def plan(argv: list[str]) -> int:
    shards = count(argv[0])
    planned = indices(argv[1], shards) if len(argv) > 1 else list(range(shards))
    ledger = os.environ.get("LEDGER")
    before = passed_before(pathlib.Path(ledger), shards, os.environ.get("BASE", "")) if ledger else set()
    held = [shard for shard in planned if shard in before]
    taken = [shard for shard in planned if shard not in before]
    lines = [f"shards={written(taken)}", f"held={written(held)}"]
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write("".join(f"{line}\n" for line in lines))
    print(f"kit: {len(taken)} of {shards} shards run, {lines[0]}; {len(held)} passed in an earlier run, {lines[1]}")
    return 0


def said(reported: pathlib.Path, shard: int) -> str:
    """How `shard` ended, by the file it left, or nothing."""
    path = reported / str(shard)
    return path.read_text(encoding="utf-8").strip() if path.is_file() else ""


def listed(given: str) -> list[int]:
    """The shards a JSON list names, where none is a list too."""
    return [] if given.strip() == "[]" else indices(given)


def below(given: str) -> pathlib.Path:
    """The directory `given`, which is below the working directory."""
    here = os.path.realpath(os.getcwd())
    found = os.path.realpath(os.path.join(here, given))
    if os.path.commonpath([here, found]) != here:
        raise ValueError(f"{given} is not below the working directory {here}")
    return pathlib.Path(found)


def passed(argv: list[str]) -> int:
    reported, shards = below(argv[2]), count(argv[3])
    found = {shard for shard in listed(argv[0]) if said(reported, shard) == "success"} | set(listed(argv[1]))
    print(json.dumps({"base": argv[4], "passed": sorted(found), "shards": shards}))
    return 0


def verdict(argv: list[str]) -> int:
    reported = below(argv[1])
    failed = []
    shards = listed(argv[0])
    if not shards:
        print("kit: every shard of the change passed in an earlier run of the pull request")
    for shard in shards:
        ended = said(reported, shard)
        print(f"kit: shard {shard} {'ended ' + ended if ended else 'reported nothing'}")
        if ended != "success":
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
            case ["passed", _, _, _, _, _]:
                return passed(argv[1:])
        raise ValueError("usage: kit-shards.py plan <shards> [<plan>] | verdict <shards> <reported>"
                         " | passed <shards> <held> <reported> <count> <base>")
    except (OSError, ValueError) as error:
        print(f"kit-shards: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
