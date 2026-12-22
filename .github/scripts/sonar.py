"""What SonarCloud says of an analysis means for a run, for sonar-open.sh:
python3 sonar.py < {"issues": [...], "gate": {...}}

What it reads comes on its standard input as one JSON object: `issues`,
the open issues of the analysis, and `gate`, what
api/qualitygates/project_status answered for it. No argument names a file,
so a caller can point it at no file to read.

Every open issue fails the run, of a pull request and of main alike,
whatever its rule, its file and its age: the repository holds no open
issue, and no list here lets one pass. SonarCloud's quality gate fails the
run too where its status is ERROR, naming each condition it failed; any
status but OK fails as well, since a gate that was not worked out has not
passed.

An issue the code is right to raise is marked Accepted, or a false
positive, in SonarCloud by the owner. SonarCloud then holds it as
resolved, with who judged it and why, and the search for unresolved issues
that sonar-open.sh makes leaves it out, so it reaches this script no
more."""
import json
import sys

RATINGS = "ABCDE"


def path(issue: dict) -> str:
    """The file of `issue`, from the repository's root."""
    return issue["component"].split(":", 1)[-1]


def annotation(issue: dict) -> str:
    return f"::error file={path(issue)},line={issue.get('line', 1)}::{issue['rule']}: {issue['message']}"


def judge(issues: list[dict]) -> list[str]:
    """The errors the open issues give the run: one for each."""
    return [annotation(issue) for issue in issues]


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
    if len(argv) != 1:
        print('usage: sonar.py < {"issues": [...], "gate": {...}}', file=sys.stderr)
        return 2
    try:
        read = json.load(sys.stdin)
        issues, answer = read["issues"], read["gate"]
    except (json.JSONDecodeError, KeyError, TypeError) as error:
        print(f"sonar: the standard input is no object of issues and a gate ({error!r})", file=sys.stderr)
        return 2
    errors = judge(issues) + gate(answer)
    for error in errors:
        print(error)
    if errors:
        print(f"::error::SonarCloud holds {len(errors)} findings this run answers for.")
        return 1
    print("sonar: SonarCloud holds no open issue, and the quality gate passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
