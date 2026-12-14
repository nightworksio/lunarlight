"""Which of the TypeScript packages' source each shard of `ts / mutants`
mutates, as ts-mutants.sh asks it:

  python3 .github/scripts/ts-shards.py files <shard> <shards>
      the shard's files, comma separated, as Stryker's --mutate takes them
  python3 .github/scripts/ts-shards.py ranges <shard> <shards> <ranges>
      those of <ranges>, `<file>:<first>-<last>` comma separated as
      ts-mutants.sh --ranges writes them, that are on the shard's files
  python3 .github/scripts/ts-shards.py plan <shards> [<ranges>]
      the shards that have a line to mutate, a JSON list: those with a line
      of <ranges> where it is given, every shard with a file where it is
      not, and shard 0, which says there is nothing, where none has one

Every file stryker.config.js mutates, some 82,600 mutants of them, is more
than one job of 110 minutes can test, so each shard takes its own files.
They are taken in the order of their paths, so the files of a package are
neighbours, and cut into runs of neighbours, one to a shard, the heaviest
run as light as such a cut can make it. A shard then mutates the files of
few packages, and its first run of the tests, which Stryker takes over the
tests related to the files it mutates, runs few packages' tests; a package
heavier than a shard, as forge is, spans neighbouring shards. A file's
weight is the count of what Stryker mutates most in its code: its string
literals, comparisons, operators of logic and arithmetic, conditions and
blocks. That follows its count of mutants closer than its count of lines
does, and needs nothing installed. Paths are relative to packages/ts.

It exits 2 when it is given what it cannot read."""
import json
import pathlib
import re
import sys

PACKAGES = pathlib.Path(__file__).resolve().parents[2] / "packages/ts"
# stryker.config.js's `mutate`, which test_ts_shards.py holds to it.
MUTATE = ["*/src/**/*.ts", "tools/vectors.ts"]
# A comment that starts its line, which Stryker never mutates.
COMMENT = re.compile(r"^[ \t]*(?:/\*.*?\*/|//[^\n]*)", re.M | re.S)
TOKEN = re.compile(r"""'(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\.)*`"""
                   r"|===|!==|==|!=|<=|>=|&&|\|\||\?\?|\+\+|--|[-+*/%<>!?{]"
                   r"|\b(?:if|while|for|return|true|false|case)\b")


def files(root: pathlib.Path = PACKAGES) -> list[str]:
    """Each file Stryker mutates, in the order of its path."""
    found = {path.relative_to(root).as_posix() for pattern in MUTATE for path in root.glob(pattern)
             if path.is_file()}
    return sorted(found)


def weight(source: str) -> int:
    return len(TOKEN.findall(COMMENT.sub("", source)))


def cut(weights: list[int], shards: int) -> list[int]:
    """The shard of each weight, in order: the runs of neighbours, at most
    `shards` of them, whose heaviest is the lightest it can be, each filled
    as far as that weight lets it."""
    def runs(most: int) -> list[int]:
        owner, shard, held = [], 0, 0
        for each in weights:
            if held and held + each > most:
                shard, held = shard + 1, 0
            owner.append(shard)
            held += each
        return owner

    least, most = max([1, *weights]), max(1, sum(weights))
    while least < most:
        middle = (least + most) // 2
        if (runs(middle) or [0])[-1] < shards:
            most = middle
        else:
            least = middle + 1
    return runs(least)


def owners(shards: int, root: pathlib.Path = PACKAGES) -> dict[str, int]:
    """Each file Stryker mutates, and the shard that mutates it."""
    listed = files(root)
    return dict(zip(listed, cut([weight((root / name).read_text(encoding="utf-8")) for name in listed], shards)))


def count(given: str) -> int:
    if not given.isdigit() or int(given) == 0:
        raise ValueError(f"{given!r} is no count of shards, a whole number above 0")
    return int(given)


def index(given: str, shards: int) -> int:
    if not given.isdigit() or int(given) >= shards:
        raise ValueError(f"{given!r} is no shard of {shards}, a whole number from 0 below it")
    return int(given)


def split(ranges: str) -> list[tuple[str, str]]:
    """Each of `ranges`, with the file it is on."""
    found = []
    for entry in filter(None, ranges.split(",")):
        name, _, lines = entry.rpartition(":")
        if not name or not re.fullmatch(r"[0-9]+-[0-9]+", lines):
            raise ValueError(f"{entry!r} is no `<file>:<first>-<last>`")
        found.append((name, entry))
    return found


def answer(argv: list[str], root: pathlib.Path = PACKAGES) -> str:
    match argv:
        case ["files", shard, shards]:
            total = count(shards)
            own = index(shard, total)
            return ",".join(name for name, owner in owners(total, root).items() if owner == own)
        case ["ranges", shard, shards, ranges]:
            total = count(shards)
            own = index(shard, total)
            owned = owners(total, root)
            return ",".join(entry for name, entry in split(ranges) if owned.get(name) == own)
        case ["plan", shards, *ranges] if len(ranges) <= 1:
            owned = owners(count(shards), root)
            taken = set(owned.values()) if not ranges else {owned[name] for name, _ in split(ranges[0])
                                                            if name in owned}
            return json.dumps(sorted(taken) or [0], separators=(",", ":"))
    raise ValueError("usage: ts-shards.py files <shard> <shards> | ranges <shard> <shards> <ranges>"
                     " | plan <shards> [<ranges>]")


def main(argv: list[str]) -> int:
    try:
        print(answer(argv))
    except (OSError, UnicodeDecodeError, ValueError) as error:
        print(f"ts-shards: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
