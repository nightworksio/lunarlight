#!/usr/bin/env python3
"""Holds a job to an approval its run was given in another environment, so a
job that goes on with an approved one is not asked for again and is no way
round it (release.yml's jobs for crates.io).

    approved.py <environment> <job>

<job> is the first job, in <environment>, which waits for its reviewers; the
jobs that go on with it run in an environment without one. Each of them runs
this before it is handed a secret, the first job too. It asks GitHub, and not
anything a job of the run could have written, that

- the run is release.yml's, started by dispatch at the tag TAG names, and of
  the commit that is checked out;
- <environment> asks the approval of someone, by name;
- one of those approved this very run there;
- and, in any job but the first, that the first ended well in this run, which
  it does too where it stopped at its deadline.

So a run started by hand has an approval of its own to wait for, whichever of
its jobs is asked for. What this does not hold off is a tag whose own workflow
leaves it out: the environment without a reviewer takes the tags `v*` alone,
which a ruleset lets the owner and the train's App alone make.

It needs GH_TOKEN, a token that may read the repository's actions. It exits 0
where all of it holds, 1 naming what does not, and 2 on a wrong call, which is
any but for an environment of FIRST and its job."""
import json
import os
import subprocess
import sys
from typing import Any

WORKFLOW = ".github/workflows/release.yml"
# The environments a later job goes on with the approval of, each with its
# first job.
FIRST = {"crates": "crates-publish"}
PAGE = 100


class Refused(Exception):
    """GitHub did not answer."""


def asked(path: str) -> Any:
    done = subprocess.run(["gh", "api", f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"], capture_output=True,
                          text=True, check=False)
    if done.returncode != 0:
        raise Refused(f"GitHub did not answer {path}: {done.stderr.strip()}")
    return json.loads(done.stdout)


def jobs(run: str) -> list[dict]:
    """Every job of the run, of every attempt at it."""
    found, page = [], 1
    while True:
        answer = asked(f"actions/runs/{run}/jobs?filter=all&per_page={PAGE}&page={page}")["jobs"]
        found += answer
        if len(answer) < PAGE:
            return found
        page += 1


def started(run: dict) -> list[str]:
    """What is wrong with the run itself."""
    tag = os.environ["TAG"]
    commit = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
    wanted = {"path": WORKFLOW, "event": "workflow_dispatch", "head_branch": tag, "head_sha": commit}
    said = {**run, "path": str(run.get("path", "")).partition("@")[0]}
    return [f"the run's {name} is {said.get(name)}, not {value}" for name, value in wanted.items()
            if said.get(name) != value]


def reviewers(environment: str) -> set[str]:
    """Who may approve there, by name; a team's members are not told."""
    rules = asked(f"environments/{environment}").get("protection_rules", [])
    return {each["reviewer"]["login"] for rule in rules if rule.get("type") == "required_reviewers"
            for each in rule.get("reviewers", []) if each.get("type") == "User"}


def faults(environment: str, first: str) -> list[str]:
    run = os.environ["GITHUB_RUN_ID"]
    wrong = started(asked(f"actions/runs/{run}"))
    may = reviewers(environment)
    if not may:
        wrong.append(f"the environment {environment} names nobody whose approval it asks")
    given = {each["user"]["login"] for each in asked(f"actions/runs/{run}/approvals")
             if each.get("state") == "approved"
             and environment in {one.get("name") for one in each.get("environments", [])}}
    if not given & may:
        wrong.append(f"no reviewer of {environment} approved this run there")
    if os.environ["GITHUB_JOB"] != first and not any(
            job.get("name") == first and job.get("conclusion") == "success" for job in jobs(run)):
        wrong.append(f"{first} did not end well in this run")
    return wrong


def main(arguments: list[str]) -> int:
    # What is asked of GitHub is the list's own word, never the argument's.
    asks = [(environment, first) for environment, first in FIRST.items() if arguments == [environment, first]]
    if not asks:
        print(__doc__, file=sys.stderr)
        return 2
    [(environment, first)] = asks
    try:
        wrong = faults(environment, first)
    except (Refused, KeyError, TypeError, ValueError, AttributeError) as refused:
        wrong = [f"what GitHub says of this run cannot be read: {refused}"]
    for each in wrong:
        print(f"::error::approved: {each}")
    if not wrong:
        print(f"approved: a reviewer of {environment} approved this run")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
