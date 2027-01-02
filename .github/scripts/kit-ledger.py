"""The ledger of the mutants of a push or of a pull request: which the kit's
mutants tier tests, and which it leaves unproven for the next run.

    python3 .github/scripts/kit-ledger.py plan <ledger> <own> <every> <out>
    python3 .github/scripts/kit-ledger.py settle <selection> <results> <out>
    python3 .github/scripts/kit-ledger.py proven <results> <out> [<selection>]
    python3 .github/scripts/kit-ledger.py regexes <list>
    python3 .github/scripts/kit-ledger.py lines <list>

A push mutates what it brings, and what the pushes before it left
unproven, so that a push too big for the shards' time is finished by the
next ones rather than asked again whole. The last push's backlog, the
mutants it left unproven named at its commit, is in <ledger>/backlog
(kit-ledger.sh fetches it), and the mutants a later run elsewhere proved,
as whole.yml's nightly share does, each at its own commit, in
<ledger>/proven-*, as a pull request's run does of the commit it checked.
Each directory holds `commit` and a list of names, one
to a line, as cargo-mutants writes them: `<file>:<line>:<column>: <what>`.
Every list is read without the terminal's colours, which cargo-mutants
writes into `--list` where CARGO_TERM_COLOR is `always`, as it is in the
kit's workflows: `--re` matches a name as plain text, so a coloured name
would select no mutant, and a shard would report none of those it was given.

`plan` moves each name to HEAD through the diff from its commit (`remap`):
a mutant on a line the diff leaves alone is the same mutant at its new
line, and one on a line the diff changes, or in a file it removes, is
dropped, since the change's own mutants, <own>, which the caller listed
from the diff since the backlog's commit, are made from those lines anew.
It drops what was proven since and what is no mutant of HEAD (<every>, the
whole list, read where the backlog is not empty). One of the change's own is
dropped too where a proof names it and nothing changed it since the proof's
commit: <ledger>/proven-*/since.txt lists the mutants of what changed since
(kit-since.sh), as a line changed elsewhere in a function changes the mutant
that replaces it whole, and a proof without that list proves none of the
change's own.

A proof with a file `pull` was made by an earlier run of a pull request. Each
line of its reached.txt (kit-reached.sh) is the start of the path of the files
whose mutants the change since can make a test answer otherwise, `.` for every
file, and the proof proves none of those: a test, a vector or a crate that
changed leaves the mutant's own line as it was. Without that file it proves
nothing.

`plan` then writes
<out>/selected.txt, the change's mutants first and then the backlog's
oldest, up to what the shards test in their time (MUTANTS_PER_SHARD and
MUTANTS_MOST, as shards.py reads them), which shards.py deals over the shards, and
<out>/carried.txt, the rest, which the next push takes. MUTANTS_CAP `none`
takes every one, for a run that keeps no backlog, such as a pull request's.

`settle` reads the shards' mutants.out directories under <results> and
writes <out>, the new backlog: every mutant of <selection>/selected.txt no
shard proved, and <selection>/carried.txt. A mutant is proven when it was
caught, or when it does not build (unviable); one that was missed, that
timed out, that was not tested because the unmutated tree of its run
failed its tests (a baseline-failed.txt beside the outcomes names it), or
that no shard reported, as in a shard that was cancelled, stays. It writes
`left=` to GITHUB_OUTPUT, what kinds are left of missed, baseline,
timeout, unreported and carried, joined by `+`, `carried=` how many the
cap carried and `backlog=` how many the new backlog holds. It exits 1
naming the backlog where it is not empty, so a carried mutant keeps the
tier red until a run proves it. Its first line, in the log, the summary
and the errors the `ci-red` issue lists, is how many are carried and how many the
backlog holds of what one push's shards test (MUTANTS_PER_SHARD and
MUTANTS_MOST, as for `plan`); a backlog larger than that is an error of its own, as no single
push can prove it, and it grows where pushes bring more than they prove. Its standard input is the lines of every
baseline-said.txt (mutants.sh), each why a run was not tested, a tab and a
mutant of it, so the mutants of one run are told once together.

`proven` writes what the mutants.out directories under <results> proved, and
nothing an earlier run did, which keeps its own. With <selection> it is what
of <selection>/selected.txt they proved, so an outcome that names a mutant the
run never handed out proves nothing.

`regexes` writes the `--re` patterns that take exactly the names of <list>, a
hundred to a line, so no argument is longer than a system takes
(kit-mutants.sh). `lines` writes a diff that adds each line a name of <list>
is on, as the file in this directory has it, for cargo-mutants' `--in-diff`
(kit-mutants.sh).

It exits 2 when it is given what it cannot read."""
import os
import pathlib
import re
import subprocess
import sys

import shards

# What the shards test in their time, the most a push takes, where a shard
# tests PER_SHARD and there are at most MOST.
CAP = shards.PER_SHARD * shards.MOST
# What `settle` names in the log and the summary, the rest in the backlog
# artifact.
SHOWN = 50
# The file of a selection that names the mutants taken.
SELECTED = "selected.txt"
NAME = re.compile(r"^(?P<file>[^:]+):(?P<line>\d+):(?P<column>\d+): (?P<what>.+)$")
# What cargo-mutants' regular expressions read as other than itself.
META = set("\\.+*?()|[]{}^$#&-~")
# The names in one `--re` pattern.
PER_PATTERN = 100
HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
# A terminal's escape sequence (ECMA-48 CSI), as a colour is written.
ESCAPE = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
# A commit as a ledger's `commit` file names it: its hash, in full or cut.
COMMIT = re.compile(r"[0-9a-f]{7,64}")
# Why a mutant is left unproven, as the log and the summary say it, and as
# the step's `left` output names it, in the order they are counted.
TIMED_OUT, BASELINE, NOT_REPORTED, CARRIED = "timed out", "baseline failed", "not reported", "carried"
LEFT = {"missed": "missed", BASELINE: "baseline", TIMED_OUT: "timeout", NOT_REPORTED: "unreported",
        CARRIED: "carried"}
# The outcomes each mutants.out directory may hold, by the file that names
# them: cargo-mutants writes the first four, and mutants.sh the last, the
# mutants a run took whose unmutated tree failed its tests.
OUTCOMES = {"caught": "caught.txt", "unviable": "unviable.txt", "missed": "missed.txt",
            "timeout": "timeout.txt", "baseline": "baseline-failed.txt"}
# What is said of the mutants of a run whose unmutated tree failed its tests,
# where the run says nothing of them itself.
UNSAID = "the unmutated tree fails its tests"


class Unreadable(Exception):
    """What this script is given is not what it reads."""


def names(path: pathlib.Path) -> list[str]:
    """The names a file lists, one to a line, without colours, blank lines
    passed over; none where there is no file."""
    if not path.is_file():
        return []
    plain = (ESCAPE.sub("", line).strip() for line in path.read_text().splitlines())
    return [line for line in plain if line]


def unique(listed: list[str]) -> list[str]:
    seen: set[str] = set()
    return [name for name in listed if not (name in seen or seen.add(name))]


def hunks(diff: str) -> dict[str, list[tuple[int, int, int]]]:
    """The hunks of a `git diff -U0 --no-renames` of each old file: where
    each starts in the old file, how many old lines it replaces, and how
    many new lines it writes. A removed file is one hunk over every line."""
    found: dict[str, list[tuple[int, int, int]]] = {}
    old = None
    for line in diff.splitlines():
        if line.startswith("--- "):
            old = None if line == "--- /dev/null" else line.removeprefix("--- a/")
            if old is not None:
                found[old] = []
        elif line == "+++ /dev/null" and old is not None:
            found[old] = [(1, sys.maxsize, 0)]
            old = None
        elif (match := HUNK.match(line)) and old is not None:
            found[old].append((int(match.group(1)), int(match.group(2) or "1"), int(match.group(4) or "1")))
    return found


def moved(line: int, changes: list[tuple[int, int, int]]) -> int | None:
    """Where an old line is after `changes`, or None where they change it.
    A hunk that replaces no line inserts after the line it starts at."""
    shift = 0
    for start, count, written in changes:
        if count and start <= line < start + count:
            return None
        if (line >= start + count) if count else (line > start):
            shift += written - count
    return line + shift


def remap(listed: list[str], diff: str) -> list[str]:
    """Each name of `listed` where the diff leaves its line, and none of
    those whose line it changes."""
    changes = hunks(diff)
    found = []
    for name in listed:
        match = NAME.match(name)
        if match is None:
            raise Unreadable(f"`{name}` is not `<file>:<line>:<column>: <what>`")
        line = moved(int(match.group("line")), changes.get(match.group("file"), []))
        if line is not None:
            found.append(f"{match.group('file')}:{line}:{match.group('column')}: {match.group('what')}")
    return found


def diff(commit: str) -> str:
    # A project's mutants name its files from its own directory, which is
    # the one this runs in, so the diff names them from there too, and
    # holds nothing outside it. The commit is read from an artifact, so
    # what is not a hash is refused, and git reads it as no option.
    # A file may hold bytes that are no text where git takes it for text, and
    # only the headers and the hunks' lines are read, so such a byte is
    # replaced, and never an error.
    if not COMMIT.fullmatch(commit):
        raise Unreadable(f"`{commit}` is not a commit's hash")
    run = subprocess.run(["git", "diff", "-U0", "--no-renames", "--no-color", "--src-prefix=a/", "--dst-prefix=b/",
                          "--no-ext-diff", "--relative", "--end-of-options", commit, "HEAD"],
                         capture_output=True, encoding="utf-8", errors="replace", check=False)
    if run.returncode != 0:
        raise Unreadable(f"git cannot diff {commit} with HEAD: {run.stderr.strip()}")
    return run.stdout


def at_head(directory: pathlib.Path, listed: str) -> list[str]:
    """The names a ledger directory lists, moved to HEAD from its commit."""
    commit = (directory / "commit").read_text().strip() if (directory / "commit").is_file() else ""
    if not commit:
        raise Unreadable(f"{directory} names no commit")
    return remap(names(directory / listed), diff(commit))


def within(name: str, starts: list[str]) -> bool:
    """Whether the mutant `name` is in a file whose path starts with one of
    `starts`, `.` for any."""
    return any(start == "." or name.startswith(start) for start in starts)


def plan(ledger: pathlib.Path, own: list[str], every: list[str], out: pathlib.Path, cap: int = CAP) -> str:
    backlog = at_head(ledger / "backlog", "backlog.txt") if (ledger / "backlog").is_dir() else []
    proven: set[str] = set()
    checked: set[str] = set()
    for directory in sorted(ledger.glob("proven-*")):
        if (directory / "pull").is_file() and not (directory / "reached.txt").is_file():
            continue
        reached = names(directory / "reached.txt")
        found = {name for name in at_head(directory, "proven.txt") if not within(name, reached)}
        proven |= found
        if (directory / "since.txt").is_file():
            checked |= found - set(names(directory / "since.txt"))
    there = set(every)
    carried = [name for name in backlog if name not in proven and name in there]
    left = [name for name in own if name not in checked]
    wanted = unique([*left, *carried])
    out.mkdir(parents=True, exist_ok=True)
    (out / SELECTED).write_text("".join(f"{name}\n" for name in wanted[:cap]))
    (out / "carried.txt").write_text("".join(f"{name}\n" for name in wanted[cap:]))
    before = len(names(ledger / "backlog" / "backlog.txt"))
    return (f"kit-ledger: {len(own)} mutants of the change, {len(own) - len(left)} of them proven by "
            f"an earlier run, and {len(carried)} of the {before} left "
            f"unproven before, the rest proven since, made anew by the change or made no more; "
            f"{min(len(wanted), cap)} taken, {max(0, len(wanted) - cap)} carried to the next push")


def outcomes(results: pathlib.Path) -> dict[str, set[str]]:
    """Each outcome's names, over every mutants.out directory below `results`."""
    found: dict[str, set[str]] = {kind: set() for kind in OUTCOMES}
    for kind, listed in found.items():
        for path in sorted(results.rglob(OUTCOMES[kind])):
            listed.update(names(path))
    return found


def untested(said: list[str], failed: set[str]) -> dict[str, set[str]]:
    """The mutants `failed`, of runs whose unmutated tree failed its tests, by
    what their run says of it in `said`: the shards that took mutants of the
    same run say the same. One no line names is said to be of some run."""
    found: dict[str, set[str]] = {}
    for line in said:
        reason, _, name = ESCAPE.sub("", line).strip().partition("\t")
        if name in failed:
            found.setdefault(reason, set()).add(name)
    unsaid = failed.difference(*found.values())
    return {**found, UNSAID: unsaid} if unsaid else found


def summary(text: str) -> None:
    path = os.environ.get("GITHUB_STEP_SUMMARY")
    if path:
        with open(path, "a", encoding="utf-8") as file:
            file.write(text)


def escaped(text: str) -> str:
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def why(name: str, found: dict[str, set[str]], carried: list[str]) -> str:
    """Why the mutant `name` is left, by what `found` says came of it."""
    for kind, said in [("missed", "missed"), ("timeout", TIMED_OUT), ("baseline", BASELINE)]:
        if name in found[kind]:
            return said
    return CARRIED if name in carried else NOT_REPORTED


def settle(selection: pathlib.Path, results: pathlib.Path, out: pathlib.Path, said: list[str],
           cap: int = CAP) -> int:
    selected, carried = names(selection / SELECTED), names(selection / "carried.txt")
    found = outcomes(results)
    proven = found["caught"] | found["unviable"]
    left = unique([name for name in selected if name not in proven] + carried)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("".join(f"{name}\n" for name in left))

    reasons = {name: why(name, found, carried) for name in left}
    counts = {said: sum(1 for reason in reasons.values() if reason == said) for said in LEFT}
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write(f"left={'+'.join(LEFT[said] for said, count in counts.items() if count)}\n"
                       f"carried={counts[CARRIED]}\nbacklog={len(left)}\n")
    tested = sum(1 for name in selected if name in proven)
    line = (f"{tested} of {len(selected)} mutants taken were proven; {len(left)} are left unproven: "
            + ", ".join(f"{count} {said}" for said, count in counts.items()))
    held = (f"{counts[CARRIED]} {'mutant is' if counts[CARRIED] == 1 else 'mutants are'} carried to the next "
            f"push, and the backlog holds {len(left)} of the {cap} one push's shards test")
    over = len(left) > cap
    print(f"kit-ledger: {line}")
    if left:
        print(f"::error::{escaped(f'kit-ledger: {held}')}")
    if over:
        print(f"::error::kit-ledger: the backlog holds more than one push's shards test, so no push proves it "
              f"all; it shrinks only where pushes bring fewer than {cap} mutants, or more shards run")
    # A test that failed is one fault however many mutants it was to test, so
    # those are told in a line for each run.
    runs = [(reason, sum(1 for name in left if name in listed and reasons[name] == BASELINE))
            for reason, listed in untested(said, found["baseline"]).items()]
    together = [f"{reason}: {count} of its mutants {'is' if count == 1 else 'are'} left untested"
                for reason, count in runs if count]
    alone = [name for name in left if reasons[name] != BASELINE]
    rows = "".join(f"| {told} | {BASELINE} |\n" for told in together)
    rows += "".join(f"| `{name}` | {reasons[name]} |\n" for name in alone[:SHOWN])
    more = f"\nAnd {len(alone) - SHOWN} more, in the ledger artifact.\n" if len(alone) > SHOWN else ""
    past = ", more than a push proves" if over else ""
    bound = f"**{held}{past}.**\n\n" if left else ""
    summary(f"### Mutants\n\n{bound}{line}.\n\n" + (f"| Mutant | Why |\n| --- | --- |\n{rows}{more}" if left else ""))
    for told in together:
        print(f"::error::{escaped(told)}")
    for name in alone[:SHOWN]:
        print(f"::error::{escaped(f'mutant {reasons[name]}: {name}')}")
    if len(alone) > SHOWN:
        print(f"::error::{len(alone) - SHOWN} more mutants are left unproven, named in the ledger artifact")
    return 1 if left else 0


def regexes(listed: list[str]) -> list[str]:
    """Patterns that match each name of `listed` whole, and nothing else."""
    def literal(name: str) -> str:
        return "".join(f"\\{character}" if character in META else character for character in name)

    return [f"^(?:{'|'.join(literal(name) for name in listed[at:at + PER_PATTERN])})$"
            for at in range(0, len(listed), PER_PATTERN)]


def runs(file: str, numbers: set[int], length: int) -> list[list[int]]:
    """`numbers`, lines of `file`, which has `length` lines, in order and in
    runs of neighbouring lines."""
    found: list[list[int]] = []
    for number in sorted(numbers):
        if not 1 <= number <= length:
            raise Unreadable(f"{file} has no line {number}")
        if found and found[-1][-1] == number - 1:
            found[-1].append(number)
        else:
            found.append([number])
    return found


def lines(listed: list[str]) -> str:
    """A diff that adds each line a name of `listed` is on, from a file
    without them to the file as it is, each run of neighbouring lines one
    hunk. cargo-mutants 27 applies `--re` to every mutant but one that
    deletes a field of a struct expression, which it makes of every such
    field it reads; it applies `--in-diff` to that one too, so with this
    diff a shard tests those on its own names' lines and no other shard's.
    cargo-mutants refuses a diff whose lines are not the file's."""
    wanted: dict[str, set[int]] = {}
    for name in listed:
        match = NAME.match(name)
        if match is None:
            raise Unreadable(f"`{name}` is not `<file>:<line>:<column>: <what>`")
        wanted.setdefault(match.group("file"), set()).add(int(match.group("line")))
    found = []
    for file, numbers in sorted(wanted.items()):
        text = pathlib.Path(file).read_text(encoding="utf-8").split("\n")
        if text[-1] == "":
            text.pop()
        found.append(f"--- a/{file}\n+++ b/{file}\n")
        added = 0
        for run in runs(file, numbers, len(text)):
            found.append(f"@@ -{run[0] - 1 - added},0 +{run[0]},{len(run)} @@\n")
            found.extend(f"+{text[number - 1]}\n" for number in run)
            added += len(run)
    return "".join(found)


def main(argv: list[str]) -> int:
    try:
        match argv:
            case ["plan", ledger, own, every, out]:
                cap = sys.maxsize if os.environ.get("MUTANTS_CAP") == "none" else shards.per_shard() * shards.most()
                print(plan(pathlib.Path(ledger), names(pathlib.Path(own)), names(pathlib.Path(every)),
                           pathlib.Path(out), cap))
                return 0
            case ["settle", selection, results, out]:
                return settle(pathlib.Path(selection), pathlib.Path(results), pathlib.Path(out),
                              sys.stdin.read().splitlines(), shards.per_shard() * shards.most())
            case ["proven", results, out, *selection] if len(selection) <= 1:
                found = outcomes(pathlib.Path(results))
                pathlib.Path(out).parent.mkdir(parents=True, exist_ok=True)
                proven = found["caught"] | found["unviable"]
                for each in selection:
                    proven &= set(names(pathlib.Path(each) / SELECTED))
                pathlib.Path(out).write_text("".join(f"{name}\n" for name in sorted(proven)))
                return 0
            case ["regexes", listed]:
                print("".join(f"{pattern}\n" for pattern in regexes(names(pathlib.Path(listed)))), end="")
                return 0
            case ["lines", listed]:
                print(lines(names(pathlib.Path(listed))), end="")
                return 0
            case _:
                print(__doc__.split("\n\n")[1], file=sys.stderr)
                return 2
    except (Unreadable, OSError, ValueError) as error:
        print(f"kit-ledger: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
