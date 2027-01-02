"""Which of the TypeScript packages' source each shard of `ts / mutants`
mutates, as ts-mutants.sh asks it:

  python3 .github/scripts/ts-shards.py files <shard> <shards>
      the shard's files, comma separated, as Stryker's --mutate takes them
  python3 .github/scripts/ts-shards.py ranges <shard> <shards> < <ranges>
      those of the ranges on stdin, `<file>:<first>-<last>` comma separated as
      ts-mutants.sh --ranges writes them, that are on the shard's files
  python3 .github/scripts/ts-shards.py plan <shards> [- < <ranges>]
      the shards that have a line to mutate, a JSON list: those with a line
      of the ranges on stdin where it is given `-`, every shard with a file where it is
      not, and shard 0, which says there is nothing, where none has one
  python3 .github/scripts/ts-shards.py rates <shards> <minutes>
      the minutes of each package's 1,000 weight, a JSON object to write
      into RATE, from <minutes>, comma separated, those each shard of a run
      of every mutant took, on the commit that run tested

Every file stryker.config.js mutates, some 82,600 mutants of them, is more
than one job of 110 minutes can test, so each shard takes its own files.
They are taken in the order of their paths, so the files of a package are
neighbours, and cut into runs of neighbours, one to a shard, the most
costly run as cheap as such a cut can make it. A shard then mutates the
files of few packages, and its first run of the tests, which Stryker takes
over the tests related to the files it mutates, runs few packages' tests; a
package that costs more than a shard, as forge does, spans neighbouring
shards.

A file's weight is the count of what Stryker mutates most in its code: its
string literals, comparisons, operators of logic and arithmetic, conditions
and blocks. That follows its count of mutants closer than its count of
lines does, and needs nothing installed. What a mutant costs is another
matter: it runs the tests that reach it, and one Stryker calls static, run
as its module is loaded, runs every test that imports its file, which for
bytes is most of the packages'. So a file costs its weight times its
package's rate, the minutes a runner takes over each 1,000 of the weight,
which RATE holds as `rates` measured them. Paths are relative to
packages/ts.

The ranges come on stdin, as they grow with the change: Linux hands a
program no argument of 131,072 bytes or more.

It exits 2 when it is given what it cannot read."""
import json
import math
import pathlib
import re
import sys
from typing import TextIO

PACKAGES = pathlib.Path(__file__).resolve().parents[2] / "packages/ts"
# stryker.config.js's `mutate`, which test_ts_shards.py holds to it.
MUTATE = ["*/src/**/*.ts", "tools/vectors.ts"]
# A comment that starts its line, which Stryker never mutates.
COMMENT = re.compile(r"^[ \t]*(?:/\*.*?\*/|//[^\n]*)", re.M | re.S)
TOKEN = re.compile(r"""'(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\.)*`"""
                   r"|===|!==|==|!=|<=|>=|&&|\|\||\?\?|\+\+|--|[-+*/%<>!?{]"
                   r"|\b(?:if|while|for|return|true|false|case)\b")
# The minutes a runner of CI takes over each 1,000 of a package's weight, as
# `rates` measured them over the shards of the nightly run of every mutant.
# A shard that hit its job's limit is given the minutes its last progress
# line foretold. They tell a package whose tests are slow, or reached by many
# static mutants, from one whose tests are quick: a shard of redact's or
# crypto's takes some six times one of the forge families'. Those of redact,
# schema, secret, units and url are raised by the shards of a change that
# touched most of their files and took up to twice what was foretold: mutants
# that time out run a second time, alone.
RATE = {
    "activitypub": 33, "backoff": 33, "browser": 10, "bytes": 40, "calendar": 40, "cassette": 30, "cbor": 8,
    "ci": 8, "clock": 8, "codegen": 20, "config": 18, "crawl": 23, "crypto": 51, "crypto-rustcrypto": 27,
    "csv": 22, "doctor": 22, "forge": 20, "forge-admin": 10, "forge-ci": 8, "forge-contents": 8,
    "forge-events": 7, "forge-graphql": 7, "forge-pulls": 7, "gateway": 10, "glob": 23, "handoff": 23,
    "hls": 23, "http": 25, "ical": 30, "ident": 40, "ip": 46, "json": 28, "jsonld": 20, "lines": 20,
    "locale": 18, "mail": 16, "messageformat": 21, "named": 13, "oauth": 13, "openid": 22, "pace": 30,
    "problem": 30, "redact": 65, "schedule": 20, "schema": 40, "secret": 28, "shared": 40, "shown": 13, "sse": 13,
    "statement": 13, "textmark": 12, "token": 13, "tools": 13, "trace": 29, "unicode": 30, "units": 20,
    "url": 18, "version": 12, "webauthn": 22, "webhook": 22, "webpush": 23, "xml": 20, "yaml": 28,
}
# The rate of a package `rates` has not measured, a new one: more than three
# in four of those measured, so a new package is no shard's surprise.
UNMEASURED = 30


def files(root: pathlib.Path = PACKAGES) -> list[str]:
    """Each file Stryker mutates, in the order of its path."""
    found = {path.relative_to(root).as_posix() for pattern in MUTATE for path in root.glob(pattern)
             if path.is_file()}
    return sorted(found)


def weight(source: str) -> int:
    return len(TOKEN.findall(COMMENT.sub("", source)))


def package(name: str) -> str:
    """The package of a file, by its path: `tools` for the tools' file."""
    return name.split("/", 1)[0]


def cost(name: str, source: str) -> int:
    """What testing the mutants of the file `name` takes, in thousandths of a
    minute of a runner."""
    return weight(source) * RATE.get(package(name), UNMEASURED)


def cut(weights: list[int], shards: int) -> list[int]:
    """The shard of each weight, in order: the runs of neighbours, at most
    `shards` of them, whose heaviest is the lightest it can be, each filled
    as far as that weight lets it. A weight here is a file's cost."""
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
    return dict(zip(listed, cut([cost(name, (root / name).read_text(encoding="utf-8")) for name in listed], shards)))


def rates(shards: int, minutes: list[float], root: pathlib.Path = PACKAGES) -> dict[str, int]:
    """The rate of each package, from the minutes each of `shards` shards
    took, as they were cut on the tree at `root` and by RATE as it is: the
    minutes of each 1,000 weight of each shard the package is in, laid over
    it as much as the package makes up of that shard, so a shard of one
    package says the most of it, rounded up."""
    if len(minutes) != shards:
        raise ValueError(f"{len(minutes)} minutes for {shards} shards: give each shard's")
    held: dict[str, dict[int, int]] = {}
    shard_weight = [0] * shards
    for name, owner in owners(shards, root).items():
        each = weight((root / name).read_text(encoding="utf-8"))
        own = held.setdefault(package(name), {})
        own[owner] = own.get(owner, 0) + each
        shard_weight[owner] += each
    found = {}
    for name, shares in sorted(held.items()):
        # A share is the weight times how much of its shard it is.
        said = {owner: each * each / shard_weight[owner] for owner, each in shares.items() if each}
        if said:
            found[name] = math.ceil(sum(share * minutes[owner] * 1000 / shard_weight[owner]
                                        for owner, share in said.items()) / sum(said.values()))
    return found


def spent(given: str) -> list[float]:
    found = []
    for each in given.split(","):
        try:
            value = float(each)
        except ValueError:
            value = math.nan
        if not math.isfinite(value) or value < 0:
            raise ValueError(f"{each!r} is no count of minutes")
        found.append(value)
    return found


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
        if not name or not re.fullmatch(r"\d+-\d+", lines, re.ASCII):
            raise ValueError(f"{entry!r} is no `<file>:<first>-<last>`")
        found.append((name, entry))
    return found


def answer(argv: list[str], root: pathlib.Path = PACKAGES, given: TextIO = sys.stdin) -> str:
    match argv:
        case ["files", shard, shards]:
            total = count(shards)
            own = index(shard, total)
            return ",".join(name for name, owner in owners(total, root).items() if owner == own)
        case ["ranges", shard, shards]:
            total = count(shards)
            own = index(shard, total)
            owned = owners(total, root)
            return ",".join(entry for name, entry in split(given.read()) if owned.get(name) == own)
        case ["plan", shards, *changed] if changed in ([], ["-"]):
            owned = owners(count(shards), root)
            taken = set(owned.values()) if not changed else {owned[name] for name, _ in split(given.read())
                                                             if name in owned}
            return json.dumps(sorted(taken) or [0], separators=(",", ":"))
        case ["rates", shards, minutes]:
            return json.dumps(rates(count(shards), spent(minutes), root), indent=4)
    raise ValueError("usage: ts-shards.py files <shard> <shards> | ranges <shard> <shards> < <ranges>"
                     " | plan <shards> [- < <ranges>] | rates <shards> <minutes>")


def main(argv: list[str]) -> int:
    try:
        print(answer(argv))
    except (OSError, ValueError) as error:
        print(f"ts-shards: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
