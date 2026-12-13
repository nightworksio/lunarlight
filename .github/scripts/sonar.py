"""What SonarCloud's open issues mean for a run, for sonar-open.sh:
python3 sonar.py <issues.json> [--since <time>]

On main, an issue fails the run when it was created after `--since`, the
time the last green run on main ended, so what a push brings is blocked
and what was there before it is not asked of it again. A rule whose count
rises past its count in .github/sonar-baseline.json fails the run too: an
issue SonarCloud dates back to the line's last change, as it does for a rule
it starts to apply, is not new by its date and is caught by its count.
Without `--since`, as on a pull request, whose analysis holds only the
issues it brings, every issue fails the run.

The issues of a rule the baseline names as approved, which the owner
judged the code right to break, are counted and printed, and fail nothing.
An approval is the reason alone, for the rule wherever it is found, or
`{"reason": ..., "at": [<path>, ...]}`, for its issues in those files
alone: the rule's issues anywhere else are held as any other rule's, so an
approval of SHA-1 where a format names it waives no SHA-1 elsewhere. The
list stands in for a quality profile: the organization's plan cannot give
one project a profile of its own, and a change to the default would change
every project of the organization. A rule below its baseline is named, so
the baseline is lowered with the fix that lowered the count."""
import collections
import datetime
import json
import pathlib
import sys

BASELINE = pathlib.Path(__file__).resolve().parents[1] / "sonar-baseline.json"


def when(text: str) -> datetime.datetime:
    """A time as SonarCloud writes it (`+0000`) or as GitHub does (`Z`)."""
    return datetime.datetime.strptime(text.replace("Z", "+0000"), "%Y-%m-%dT%H:%M:%S%z")


def path(issue: dict) -> str:
    """The file of `issue`, from the repository's root."""
    return issue["component"].split(":", 1)[-1]


def reason(approval: str | dict) -> str:
    return approval if isinstance(approval, str) else approval["reason"]


def passed(issue: dict, approved: dict) -> bool:
    """Whether an approval covers `issue`: one of its rule, wherever it is
    found or in the files the approval names."""
    approval = approved.get(issue["rule"])
    if approval is None:
        return False
    return isinstance(approval, str) or path(issue) in approval["at"]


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
    for rule in sorted(waived):
        notes.append(f"{rule}: {waived[rule]} open, approved by the owner ({reason(approved[rule])})")
    return errors, notes


def main(argv: list[str]) -> int:
    if len(argv) not in (2, 4) or (len(argv) == 4 and argv[2] != "--since"):
        print("usage: sonar.py <issues.json> [--since <time>]", file=sys.stderr)
        return 2
    issues = json.loads(pathlib.Path(argv[1]).read_text())
    baseline = json.loads(BASELINE.read_text())
    errors, notes = judge(issues, baseline, argv[3] if len(argv) == 4 else None)
    for note in notes:
        print(f"sonar: {note}")
    for error in errors:
        print(error)
    if errors:
        print(f"::error::SonarCloud holds {len(errors)} findings this run answers for.")
        return 1
    print(f"sonar: nothing this run answers for among {len(issues)} open issues.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
