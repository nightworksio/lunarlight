"""Opens an issue for each crash a night's fuzzing found:
python3 .github/scripts/night_finds.py <directory>   (fuzz.yml's finds job)

<directory> is what fuzz.sh's --finds kept, a directory for each target that
found an input: the input, under the name libFuzzer gave it, `log`, what the
run said, and `again`, whether the input failed a second time.

A crash is a target and the place its log names, which are the issue's title.
Where an issue labelled `night-find` of that title is open, nothing is
written: the night that found it first said all there is. One that is closed
was mended, so the crash found again is an issue of its own. The issue holds
the whole input, which outlives the run's artifacts, and the release train
leaves no commit while one is open (train.yml's hold-label).

An input is a text no one has vouched for, and so is what a log says of it.
The input is written in base64 and in no other way, in the command that runs
it again too. Of the log, the title takes a place of the characters a path
has, and the body what was said, in a block of code it cannot end, where
GitHub reads no markup, no mention and no link.

It needs GH_TOKEN with `issues: write`, GITHUB_REPOSITORY, GITHUB_SERVER_URL,
GITHUB_RUN_ID, GITHUB_SHA and GITHUB_WORKSPACE, which the places in a log are
cut to. It fails where a find is not as fuzz.sh keeps one, or is longer than
an issue holds, once every other find has its issue."""
import base64
import os
import pathlib
import re
import sys
import textwrap

from red import Api

LABEL = "night-find"
TARGET = re.compile(r"[a-z0-9_]{1,64}")
INPUT = re.compile(r"(?:crash|leak|oom|timeout)-[0-9a-f]{40}")
PLACE = r"[A-Za-z0-9_./+-]{1,160}:[0-9]{1,9}(?::[0-9]{1,9})?"
PANIC = re.compile(rf"\bpanicked at ({PLACE}):?$", re.M)
SUMMARY = re.compile(rf"^SUMMARY: ([A-Za-z]{{1,40}}): ([A-Za-z-]{{1,60}}(?: signal)?)(?:.*?\s({PLACE})(?=\s|$))?", re.M)
# What follows a panic's message in a log.
AFTER = re.compile(r"^(?:note: run with|stack backtrace:|==\d+==)", re.M)
# What is shown of what was said, and the most an issue's body may hold.
SAID = 2000
BODY = 65536


class Unfit(Exception):
    """A find no issue can be opened for, and why."""


def crash(log: str) -> str:
    """How a target failed, by the first place its log names: a panic's,
    or a sanitizer's or libFuzzer's own."""
    if found := PANIC.search(log):
        return f"panics at {found.group(1)}"
    if found := SUMMARY.search(log):
        tool, kind, place = found.groups()
        return f"ends with {tool}'s {kind}" + (f" at {place}" if place else "")
    return "fails in a way its log does not name"


def said(log: str) -> str:
    """What a log says of the failure, in printable ASCII and with no
    backtick, which could end the block it is shown in."""
    if found := PANIC.search(log):
        text = log[found.end():]
        if end := AFTER.search(text):
            text = text[:end.start()]
    else:
        text = "\n".join(line for line in log.splitlines() if re.match(r"==\d+== ?ERROR|SUMMARY", line))
    clean = re.sub(r"[^\n -_a-~]", "?", text.replace("`", "'")).strip()
    return clean[:SAID] or "(nothing)"


def body(target: str, name: str, data: bytes, log: str, again: bool, run: str, commit: str) -> str:
    kept = f"fuzz/artifacts/{target}/{name}"
    second = ("The input failed again when it was run a second time, alone." if again else
              "The input held when it was run a second time, alone, so what fails depends on the inputs before it.")
    text = f"""\
Found by the nightly fuzzing of `{target}` in {run}, at {commit}.
{second}

What it said, as it was said:

```text
{said(log)}
```

This writes the input, of {len(data)} bytes, and runs it:

```sh
mkdir -p fuzz/artifacts/{target}
base64 -d > {kept} <<'INPUT'
{textwrap.fill(base64.b64encode(data).decode(), 76)}
INPUT
just fuzz {target} {kept} -- -timeout=30
```

Close it with the fix, whose test holds the input. No release leaves while
it is open.
"""
    if len(text) > BODY:
        raise Unfit(f"its input of {len(data)} bytes is longer than an issue holds; it is in the run's artifacts")
    return text


def read(place: pathlib.Path, workspace: str, run: str, commit: str) -> tuple[str, str]:
    """The title and the body of the issue of the find kept in `place`."""
    target = place.name
    names = {file.name for file in place.iterdir()}
    inputs = [name for name in names if INPUT.fullmatch(name)]
    if not TARGET.fullmatch(target) or len(inputs) != 1 or names != {inputs[0], "log", "again"}:
        raise Unfit("it is not as fuzz.sh keeps a find")
    log = (place / "log").read_text(encoding="utf-8", errors="replace")
    if workspace:
        log = log.replace(f"{workspace.rstrip('/')}/", "")
    again = (place / "again").read_text().strip() == "yes"
    return (f"{target} {crash(log)}",
            body(target, inputs[0], (place / inputs[0]).read_bytes(), log, again, run, commit))


def open_titles(api) -> set[str]:
    found, page = set(), 1
    while True:
        listed = api.get(f"issues?labels={LABEL}&state=open&per_page=100&page={page}")
        found |= {issue["title"] for issue in listed if "pull_request" not in issue}
        if len(listed) < 100:
            return found
        page += 1


def report(api, directory: pathlib.Path, workspace: str, run: str, commit: str) -> int:
    """Opens the issues, and answers 1 where a find has none."""
    places = sorted(directory.iterdir()) if directory.is_dir() else []
    if not places:
        print("night_finds.py: the night found nothing")
        return 0
    known, failed = open_titles(api), 0
    if api.missing(f"labels/{LABEL}"):
        api.call("POST", "labels", {"name": LABEL, "color": "b60205",
                                    "description": "An input a night's fuzzing found; it holds the release train"})
    for place in places:
        try:
            title, text = read(place, workspace, run, commit)
        except Unfit as why:
            print(f"::error::night_finds.py: the find in {place.name!a} has no issue: {why}")
            failed = 1
            continue
        if title in known:
            print(f"night_finds.py: known already: {title}")
            continue
        made = api.call("POST", "issues", {"title": title, "body": text, "labels": [LABEL]})
        known.add(title)
        print(f"night_finds.py: opened #{made['number']}: {title}")
    return failed


def main(arguments: list[str]) -> int:
    names = ["GH_TOKEN", "GITHUB_REPOSITORY", "GITHUB_SERVER_URL", "GITHUB_RUN_ID", "GITHUB_SHA"]
    values = [os.environ.get(name, "") for name in names]
    if len(arguments) != 1 or not all(values):
        print(f"usage: night_finds.py <directory>, with {', '.join(names)}", file=sys.stderr)
        return 2
    token, repository, server, run, commit = values
    return report(Api(token, repository), pathlib.Path(arguments[0]), os.environ.get("GITHUB_WORKSPACE", ""),
                  f"{server}/{repository}/actions/runs/{run}", commit)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
