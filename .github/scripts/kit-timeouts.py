"""The mutants of a Stryker run whose tests timed out, read from the report
its `json` reporter writes, as kit-stryker.sh asks:

  python3 .github/scripts/kit-timeouts.py ranges <report>
      each timed-out mutant's place, `<file>:<line>:<column>-<line>:<column>`
      comma separated, as Stryker's --mutate takes them; nothing where no
      mutant timed out
  python3 .github/scripts/kit-timeouts.py verdict <first> <again>
      what the run of those places alone, <again>, says of the mutants that
      timed out in <first>, as Markdown for the job's summary

Stryker counts a mutant whose tests ran out of time as caught: a mutant that
loops without end is one, and so is a mutant no test kills on a runner too
busy to finish the tests in time. So the timed-out ones run again, one at a
time with a longer limit, and that run's report is the answer. `verdict`
exits 1 where it holds a mutant that survived, or one no test covers, and
where a mutant that timed out is not in it at all, since nothing then says
it was caught. A mutant that times out alone as well is named and counted
as caught.

The report counts lines and columns from 1, and --mutate lines from 1 and
columns from 0, so a place is written with each column one lower. Stryker
mutates the nodes that lie wholly inside a place, so a place takes its own
mutant, the others of the same node and those of the nodes inside it, and
`verdict` reads every one of them.

It exits 2 when it is given what it cannot read."""
import json
import pathlib
import sys

TIMEOUT = "Timeout"
# What Stryker counts as not caught: a mutant every covering test passed
# with, and one no test covers.
ALIVE = ("Survived", "NoCoverage")
# How much of a replacement a line of the summary shows.
SHOWN = 60


def mutants(report: object) -> list[dict]:
    """Each mutant of `report`, in the order of its file and place, with the
    file it is in."""
    try:
        found = []
        for name, file in report["files"].items():
            for mutant in file["mutants"]:
                start, end = mutant["location"]["start"], mutant["location"]["end"]
                found.append({"file": name, "mutator": mutant["mutatorName"],
                              "replacement": str(mutant.get("replacement", "")), "status": mutant["status"],
                              "place": (int(start["line"]), int(start["column"]), int(end["line"]),
                                        int(end["column"]))})
    except (AttributeError, KeyError, TypeError, ValueError) as error:
        raise ValueError(f"no report of Stryker's json reporter: {error!r}") from error
    return sorted(found, key=same)


def same(mutant: dict) -> tuple:
    """What tells a mutant from every other, in one report as in the next:
    Stryker numbers them anew in each run."""
    return (mutant["file"], mutant["place"], mutant["mutator"], mutant["replacement"])


def place(mutant: dict) -> str:
    """Where `mutant` is, as --mutate takes it."""
    first, start, last, end = mutant["place"]
    return f"{mutant['file']}:{first}:{start - 1}-{last}:{end - 1}"


def named(mutant: dict) -> str:
    """`mutant` as a reader finds it: its file, line and column as an editor
    counts them, the mutator and what it wrote, on one line."""
    first, start, _, _ = mutant["place"]
    wrote = " ".join(mutant["replacement"].split())
    if len(wrote) > SHOWN:
        wrote = wrote[:SHOWN] + "..."
    return f"`{mutant['file']}:{first}:{start}` {mutant['mutator']}: `{wrote}`"


def ranges(report: object) -> str:
    places: list[str] = []
    for mutant in mutants(report):
        if mutant["status"] == TIMEOUT and place(mutant) not in places:
            places.append(place(mutant))
    return ",".join(places)


def verdict(first: object, again: object) -> tuple[list[str], bool]:
    """The summary's lines, and whether every mutant that timed out in
    `first` is caught by what `again` says."""
    timed = [mutant for mutant in mutants(first) if mutant["status"] == TIMEOUT]
    alone = mutants(again)
    ran = {same(mutant) for mutant in alone}
    alive = [f"{named(mutant)} ({mutant['status']})" for mutant in alone if mutant["status"] in ALIVE]
    absent = [named(mutant) for mutant in timed if same(mutant) not in ran]
    still = [named(mutant) for mutant in alone if mutant["status"] == TIMEOUT]
    lines = ["### Timed-out mutants, run again alone", "",
             f"{len(timed)} timed out in the run and ran again one at a time with a longer limit."]
    for title, group in [("Not caught, which fails the run", alive),
                         ("Not in the second run's report, which fails the run", absent),
                         ("Timed out alone as well, counted as caught", still)]:
        if group:
            lines += ["", f"{title}:", "", *(f"- {each}" for each in group)]
    return lines, not alive and not absent


def read(name: str) -> object:
    return json.loads(pathlib.Path(name).read_text(encoding="utf-8"))


def main(argv: list[str]) -> int:
    try:
        match argv:
            case ["ranges", report]:
                print(ranges(read(report)))
                return 0
            case ["verdict", first, again]:
                lines, caught = verdict(read(first), read(again))
                print("\n".join(lines))
                return 0 if caught else 1
        raise ValueError("usage: kit-timeouts.py ranges <report> | verdict <first> <again>")
    except (OSError, ValueError) as error:
        print(f"kit-timeouts: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
