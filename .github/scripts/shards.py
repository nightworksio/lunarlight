"""How a push's mutants are dealt over the mutants shards:
python3 .github/scripts/shards.py <list> <out>

The bases job of kit-rust.yml hands it <list>, the mutants kit-ledger.py
took, one name to a line, and it writes each shard's own names to
<out>/shard-<index>.txt, and `shards`, the indices of the mutants-shard
matrix, to $GITHUB_OUTPUT, or prints it where there is none. A shard tests
about PER_SHARD mutants, which with the baseline and a mutant that runs to
its timeout ends well within the time a shard is given; past MOST shards,
which leave the organisation's runners room for the other jobs, each shard
takes more. A project whose mutants each take longer to build and test
sets fewer in MUTANTS_PER_SHARD (kit-rust.yml's mutants-per-shard), and one
whose runners take more jobs at once sets more shards in MUTANTS_MOST (its
mutants-most), up to the 256 jobs GitHub makes of one matrix. A push with
no mutant has one shard, with no name in it, which passes saying so.

The names are dealt round-robin, the first to shard 0, the next to shard
1, as cargo-mutants' `--sharding round-robin` deals: neighbours in the
list, such as the mutants of one function, which cost alike to build and
test, are spread over the shards, so the shards end at about the same
time. Each shard is handed its own names alone because cargo-mutants
compiles every `--re` pattern it is given into one expression, which it
cannot compile past a size: 960 names compile, and 2400 do not.

<list> and <out> are below the working directory, where the bases job
keeps its plan: a path that leads out of it, by `..`, a symlink or from the
root, is refused, so the script reads and writes nothing it was not run
beside. It exits 2 when it is given what it cannot read."""
import json
import os
import pathlib
import sys

# A shard spends about two minutes on its baseline and about six seconds
# a mutant, so 150 end in about 17 minutes, under a quarter of the 75 its
# command is given (kit-rust.yml's mutants-minutes). The rest is the
# margin: for mutants that build slower than the average, as one low in
# the layers rebuilds every crate above it, and for those that run to
# their timeout. A shard's 150 names, two `--re` patterns, compile.
PER_SHARD = 150
MOST = 16
# The jobs GitHub makes of one matrix; it fails a run that asks for more.
MATRIX = 256


def per_shard() -> int:
    """How many mutants a shard tests: MUTANTS_PER_SHARD where it is set,
    else PER_SHARD."""
    given = os.environ.get("MUTANTS_PER_SHARD", "").strip()
    if not given:
        return PER_SHARD
    if not given.isdigit() or int(given) == 0:
        raise ValueError(f"MUTANTS_PER_SHARD is {given!r}, and a shard tests a whole number of mutants above 0")
    return int(given)


def most() -> int:
    """How many shards a push's mutants are dealt over at most: MUTANTS_MOST
    where it is set, else MOST."""
    given = os.environ.get("MUTANTS_MOST", "").strip()
    if not given:
        return MOST
    if not given.isdigit() or not 0 < int(given) <= MATRIX:
        raise ValueError(f"MUTANTS_MOST is {given!r}, and a matrix has 1 to {MATRIX} shards")
    return int(given)


def shards(mutants: int) -> list[int]:
    count = min(most(), max(1, -(-mutants // per_shard())))
    return list(range(count))


def deal(listed: list[str]) -> list[list[str]]:
    """Each shard's names, the one at index i of `listed` to shard i modulo
    the count of shards."""
    count = len(shards(len(listed)))
    return [listed[index::count] for index in range(count)]


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__.split("\n\n")[0], file=sys.stderr)
        return 2
    try:
        here = os.path.realpath(os.getcwd())
        listed = os.path.realpath(os.path.join(here, argv[0]))
        if os.path.commonpath([here, listed]) != here:
            raise ValueError(f"{argv[0]} is not below the working directory {here}")
        out = os.path.realpath(os.path.join(here, argv[1]))
        if os.path.commonpath([here, out]) != here:
            raise ValueError(f"{argv[1]} is not below the working directory {here}")
        listed, out = pathlib.Path(listed), pathlib.Path(out)
        dealt = deal([line for line in listed.read_text().splitlines() if line.strip()])
        out.mkdir(parents=True, exist_ok=True)
        for index, own in enumerate(dealt):
            (out / f"shard-{index}.txt").write_text("".join(f"{name}\n" for name in own))
    except (OSError, ValueError) as error:
        print(f"shards: {error}", file=sys.stderr)
        return 2
    line = f"shards={json.dumps(list(range(len(dealt))), separators=(',', ':'))}"
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write(line + "\n")
    print(f"shards: {sum(len(own) for own in dealt)} mutants, {line}, "
          + ", ".join(str(len(own)) for own in dealt) + " to a shard")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
