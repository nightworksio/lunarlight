"""Whether a push to main brings what a pull request's run has answered:
python3 .github/scripts/landed.py <workflow file>

Work lands by fast-forward (land.py), so main's new head is the very commit
the pull request's checks ran on, and a run of the push would ask the same
of the same tree again. This prints the pushed commit where that is so,
which affected.py takes as the base a push reaches nothing since, and
prints nothing where any of this does not hold, so the push runs
everything:

- the commit pushed over, BEFORE, is in the history of the new head, and
  the run of <workflow file> its own push started passed. What that commit
  left red, cancelled or unfinished is asked of this push;
- a run of <workflow file> for a pull request of this repository passed on
  the new head, against a base that BEFORE holds. GitHub forgets the base
  of a run once its pull request is closed, so the run keeps it as the name
  of an artifact, `checked-against-<commit>`. The base being in the head's
  history, the merge the run checked out is the head's own tree; and being
  in BEFORE's, what the run took as changed is all this push brings.

A pull request against another branch is held to the same: its base is a
commit main holds by the time its head lands, or it answers for nothing.

It reads EVENT, BEFORE and GITHUB_SHA, asks the API through `gh api`, or
the command LANDED_API names, with GITHUB_REPOSITORY and a GH_TOKEN of
`actions: read`, and says on stderr why it answers as it does. An API that
does not answer is a push that runs everything, never a failure."""
import json
import os
import re
import shlex
import subprocess
import sys
from typing import Any

# The workflows whose pull request runs keep what they were checked against.
WORKFLOWS = ("ci.yml", "php.yml", "python.yml")
COMMIT = re.compile(r"[0-9a-f]{40}")
KEPT = re.compile(r"checked-against-([0-9a-f]{40})")


class Everything(Exception):
    """The push runs everything, and why."""


def api(path: str) -> Any:
    command = [*shlex.split(os.environ.get("LANDED_API", "gh api")), path]
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise Everything(f"the API answered {path} with: {done.stderr.strip()}")
    try:
        return json.loads(done.stdout)
    except ValueError as broken:
        raise Everything(f"the API answered {path} with no JSON") from broken


def holds(commit: str, ancestor: str) -> bool:
    """Whether `ancestor` is `commit` or in its history."""
    return subprocess.run(["git", "merge-base", "--is-ancestor", ancestor, commit],
                          capture_output=True, check=False).returncode == 0


def passed(repository: str, workflow: str, event: str, commit: str) -> list[int]:
    """The runs of `workflow` on `commit` for `event`, of this repository's
    own branches, that passed."""
    found = api(f"repos/{repository}/actions/workflows/{workflow}/runs?event={event}&head_sha={commit}&per_page=100")
    return [run["id"] for run in found["workflow_runs"]
            if run["conclusion"] == "success" and run["head_sha"] == commit
            and (run.get("head_repository") or {}).get("full_name") == repository]


def bases(repository: str, run: int) -> list[str]:
    """The commits a pull request's run says it was checked against."""
    found = api(f"repos/{repository}/actions/runs/{run}/artifacts?per_page=100")
    names = (KEPT.fullmatch(kept["name"]) for kept in found["artifacts"])
    return [name.group(1) for name in names if name]


def landed(workflow: str) -> str:
    """The pushed commit, where its pull request's run answers for it."""
    repository = os.environ.get("GITHUB_REPOSITORY", "")
    before, head = os.environ.get("BEFORE", ""), os.environ.get("GITHUB_SHA", "")
    if os.environ.get("EVENT") != "push":
        raise Everything("it is no push")
    if not (COMMIT.fullmatch(before) and COMMIT.fullmatch(head)) or not holds(head, before):
        raise Everything("it is no fast-forward")
    if not passed(repository, workflow, "push", before):
        raise Everything(f"no push run of {workflow} passed on {before[:12]}, which it goes on from")
    for run in passed(repository, workflow, "pull_request", head):
        if any(holds(before, base) for base in bases(repository, run)):
            print(f"landed: run {run} answered for {head[:12]}", file=sys.stderr)
            return head
    raise Everything(f"no pull request's run of {workflow} answers for {head[:12]}")


def main(arguments: list[str]) -> int:
    # The name asked with is the one written above, never the argument's own.
    asked = [workflow for workflow in WORKFLOWS if [workflow] == arguments]
    if not asked:
        print(f"usage: landed.py {' | '.join(WORKFLOWS)}", file=sys.stderr)
        return 2
    try:
        print(landed(asked[0]))
    except (Everything, KeyError, TypeError) as why:
        print(f"landed: everything is run, as {why}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
