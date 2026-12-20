"""What SonarCloud says of an analysis means for a run, for sonar-open.sh:
python3 sonar.py [--since <time>] < {"issues": [...], "gate": {...}}

What it reads comes on its standard input as one JSON object: `issues`,
the open issues of the analysis, and `gate`, what
api/qualitygates/project_status answered for it. No argument names a file,
so a caller can point it at no file to read.

SonarCloud's quality gate fails the run where its status is ERROR, naming
each condition it failed; any status but OK fails too, since a gate that
was not worked out has not passed. The issues are held on top of it, so
the run is at least as strict as the gate: an issue fails it that the
gate's ratings would let through.

On main, an issue fails the run when it was created after `--since`, the
time the last green run on main ended, so what a push brings is blocked
and what was there before it is not asked of it again. A rule whose count
rises past its count in .github/sonar-baseline.json fails the run too: an
issue SonarCloud dates back to the line's last change, as it does for a rule
it starts to apply, is not new by its date and is caught by its count.
Without `--since`, as on a pull request, whose analysis holds only the
issues it brings, every issue fails the run.

An approval in the baseline is `{"reason": ..., "at": [<path>, ...]}`: the
owner judged the code right to break the rule in those files, so their
issues of it are counted and printed, and fail nothing. The rule's issues
in any other file are held as any other rule's, so an approval of SHA-1
where a format names it waives no SHA-1 elsewhere. The list stands in for
a quality profile: the organization's plan cannot give one project a
profile of its own, and a change to the default would change every project
of the organization. A rule below its baseline is named, and on main so is
a file an approval names that holds none of the rule's issues, so the
baseline is lowered with the fix that lowered it."""
import collections
import datetime
import json
import pathlib
import sys

BASELINE = pathlib.Path(__file__).resolve().parents[1] / "sonar-baseline.json"
RATINGS = "ABCDE"


def when(text: str) -> datetime.datetime:
    """A time as SonarCloud writes it (`+0000`) or as GitHub does (`Z`)."""
    return datetime.datetime.strptime(text.replace("Z", "+0000"), "%Y-%m-%dT%H:%M:%S%z")


def path(issue: dict) -> str:
    """The file of `issue`, from the repository's root."""
    return issue["component"].split(":", 1)[-1]


def passed(issue: dict, approved: dict) -> bool:
    """Whether an approval covers `issue`: one of its rule, in a file the
    approval names."""
    approval = approved.get(issue["rule"])
    return approval is not None and path(issue) in approval["at"]


def annotation(issue: dict) -> str:
    return f"::error file={path(issue)},line={issue.get('line', 1)}::{issue['rule']}: {issue['message']}"


def judge(issues: list[dict], baseline: dict, since: str | None) -> tuple[list[str], list[str]]:
    """The errors that fail the run, and the notes that do not."""
    approved = baseline["approved"]
    held = [issue for issue in issues if not passed(issue, approved)]
    counts = collections.Counter(issue["rule"] for issue in held)
    waived = collections.Counter(issue["rule"] for issue in issues if passed(issue, approved))
    errors, notes = [], []
    if since is None:
        errors += [annotation(issue) for issue in held]
    else:
        start = when(since)
        errors += [annotation(issue) for issue in held if when(issue["creationDate"]) > start]
        for rule in sorted(set(counts) | set(baseline["counts"])):
            found, allowed = counts.get(rule, 0), baseline["counts"].get(rule, 0)
            if found > allowed:
                errors.append(f"::error::{rule} has {found} open issues, and .github/sonar-baseline.json "
                              f"allows {allowed}")
            elif found < allowed:
                notes.append(f"{rule} has {found} open issues, fewer than the {allowed} "
                             f".github/sonar-baseline.json allows: lower it to {found}")
        # Main's analysis holds every open issue, where a pull request's
        # holds only those it brings, so only here does a file without
        # issues say the approval there is spent.
        found_at = {(issue["rule"], path(issue)) for issue in issues}
        for rule, approval in sorted(approved.items()):
            notes += [f"{rule} is approved in {place}, which holds none of its issues: take the file "
                      "out of .github/sonar-baseline.json" for place in approval["at"] if (rule, place) not in found_at]
    for rule in sorted(waived):
        notes.append(f"{rule}: {waived[rule]} open, approved by the owner ({approved[rule]['reason']})")
    return errors, notes


def shown(metric: str, value: str) -> str:
    """A value of `metric` as SonarCloud shows it: a rating as its letter."""
    if metric.endswith("_rating") and value in {"1", "2", "3", "4", "5"}:
        return RATINGS[int(value) - 1]
    return value


def gate(answer: dict) -> list[str]:
    """The errors SonarCloud's quality gate gives the run: each condition it
    failed, or its status where it names none."""
    status = answer.get("projectStatus", {})
    said = status.get("status", "not given")
    if said == "OK":
        return []
    failed = [condition for condition in status.get("conditions", []) if condition.get("status") == "ERROR"]
    if said != "ERROR" or not failed:
        return [f"::error::SonarCloud's quality gate is {said}, not OK"]
    errors = []
    for condition in failed:
        metric = condition.get("metricKey", "a metric")
        bound = "at most" if condition.get("comparator") == "GT" else "at least"
        errors.append(f"::error::SonarCloud's quality gate fails on {metric}: "
                      f"{shown(metric, condition.get('actualValue', '?'))}, where it allows {bound} "
                      f"{shown(metric, condition.get('errorThreshold', '?'))}")
    return errors


def main(argv: list[str]) -> int:
    if len(argv) not in (1, 3) or (len(argv) == 3 and argv[1] != "--since"):
        print('usage: sonar.py [--since <time>] < {"issues": [...], "gate": {...}}', file=sys.stderr)
        return 2
    try:
        read = json.load(sys.stdin)
        issues, answer = read["issues"], read["gate"]
    except (json.JSONDecodeError, KeyError, TypeError) as error:
        print(f"sonar: the standard input is no object of issues and a gate ({error!r})", file=sys.stderr)
        return 2
    baseline = json.loads(BASELINE.read_text())
    errors, notes = judge(issues, baseline, argv[2] if len(argv) == 3 else None)
    errors += gate(answer)
    for note in notes:
        print(f"sonar: {note}")
    for error in errors:
        print(error)
    if errors:
        print(f"::error::SonarCloud holds {len(errors)} findings this run answers for.")
        return 1
    print(f"sonar: nothing this run answers for among {len(issues)} open issues, and the quality gate passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
