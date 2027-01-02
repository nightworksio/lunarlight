"""Whether a push to main brings what a pull request's run has answered:
python3 .github/scripts/landed.py <workflow file>

Work lands by fast-forward (land.py), so main's new head is the very commit
the pull request's checks ran on, and a run of the push would ask the same
of the same tree again. This prints `commit=` and the pushed commit where
that is so, which affected.py takes as the base a push reaches nothing
since, and `again=` and the suites asked again all the same. It prints both
empty where any of this does not hold, so the push runs everything:

- the commit pushed over, BEFORE, is in the history of the new head, and
  the run of <workflow file> its own push started has ended. Where it
  passed, nothing is asked again. Where it failed, the suites of the jobs
  that failed are (JOBS), and no other: every other job passed on BEFORE,
  or was passed over since it was answered before that. A job every push
  runs is asked by being run. One that is not listed, such as one the
  others wait for, asks everything, and so does a run that was cancelled or has
  not ended, since what it did not reach is not told apart. A workflow
  that BEFORE's run leaves nothing to ask (OWN) is not read there: fuzz.yml's
  push asks of its own change alone, and kit.yml's run asks everything of
  the tree it is of, a pull request's as a push's, so the one that passed
  on the new head answered for all of it;
- a run of <workflow file> for a pull request of this repository passed on
  the new head, against a base that BEFORE holds. GitHub forgets the base
  of a run once its pull request is closed, so the run keeps it as the name
  of an artifact, `checked-against-<commit>`. The base being in the head's
  history, the merge the run checked out is the head's own tree; and being
  in BEFORE's, what the run took as changed is all this push brings.

A pull request against another branch is held to the same: its base is a
commit main holds by the time its head lands, or it answers for nothing.

It reads EVENT, BEFORE and GITHUB_SHA, writes step outputs, asks the API through `gh api`, or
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

# The jobs of a push's run, by the workflow whose pull request runs keep what
# they were checked against: a job's whole name, and the suites
# (affected.py) that ask it again, none where every push runs it.
JOBS: dict[str, list[tuple[str, tuple[str, ...]]]] = {
    "ci.yml": [
        (r"unused|markdown|lines|signed-off|scripts|package-age|report", ()),
        (r"rust / (smoke|supply-chain)", ()),
        (r"links|clippy|codegen-layout|wasm|moth-hosts|c|miri|windows|go|auth", ("{job}",)),
        (r"rust / (test|mutants|mutants shard .+)|docs|msrv", ("rust",)),
        # The targets it builds for are those of the suite `wasm`.
        (r"alone on .+", ("rust", "wasm")),
        (r"rust / coverage", ("coverage",)),
        (r"rust / vectors", ("vectors",)),
        (r"ts / (test|mutants|mutants shard .+)|temporal", ("ts",)),
        (r"standalone(-mutants)? .+", ("standalone",)),
        (r"adapters / (?P<adapter>contract-clients|deno-kv|disks|dynamodb|jvm|postgres|spin|tuf|wasmtime|workerd)",
         ("{adapter}",)),
    ],
    "php.yml": [
        (r"php-ext ([0-9.]+|features)|extension / (coverage|mutants|mutants shard .+)|package / (coverage|mutants)",
         ("php",)),
        (r"php-ext [0-9.]+ (macos|zts)", ("php-platforms",)),
        (r"php-ext [0-9.]+ (nts|zts) sanitized", ("php-sanitized",)),
    ],
    "python.yml": [
        (r"python|python-features|python-coverage|python-mutants [0-9]+|native / (coverage|mutants|mutants shard .+)",
         ("python",)),
        (r"wheel .+", ("wheels",)),
    ],
}
# The workflows a push before leaves nothing to ask: fuzz.yml asks of what a
# push changed, and kit.yml everything on every run.
OWN = ("fuzz.yml", "kit.yml")
# The jobs of a run on a page. GitHub gives up on 100 of a run that was asked
# again in part, every time, with a 502 after ten seconds.
PAGE = 30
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


def runs(repository: str, workflow: str, event: str, commit: str) -> list[dict]:
    """The runs of `workflow` on `commit` for `event`, of this repository's
    own branches."""
    found = api(f"repos/{repository}/actions/workflows/{workflow}/runs?event={event}&head_sha={commit}&per_page=100")
    return [run for run in found["workflow_runs"]
            if run["head_sha"] == commit and (run.get("head_repository") or {}).get("full_name") == repository]


def suites(workflow: str, job: dict) -> set[str]:
    """The suites that ask `job`, which did not pass, again."""
    name, ended = job["name"], job["conclusion"]
    # Whether each commit builds is answered by a run that fails as by one
    # that passes (green-base.sh, ANSWERED), and by no other.
    if workflow == "ci.yml" and name == "commits" and ended == "failure":
        return set()
    for pattern, asked in JOBS[workflow]:
        if found := re.fullmatch(pattern, name):
            return {suite.format(job=name, **found.groupdict()) for suite in asked}
    raise Everything(f"its job {name} ended {ended}, which no suite asks again alone")


def again(repository: str, workflow: str, run: int) -> set[str]:
    """The suites a failed run of `workflow` leaves to ask again."""
    left: list[dict] = []
    page, listed = 1, PAGE
    while listed == PAGE:
        jobs = api(f"repos/{repository}/actions/runs/{run}/jobs?filter=latest&per_page={PAGE}&page={page}")["jobs"]
        left += [job for job in jobs if job["conclusion"] not in ("success", "skipped")]
        page, listed = page + 1, len(jobs)
    if not left:
        raise Everything(f"run {run} failed at no job")
    return set().union(*(suites(workflow, job) for job in left))


def unanswered(repository: str, workflow: str, before: str) -> set[str]:
    """The suites main's newest run of `workflow` on `before` leaves to ask
    again."""
    newest = max(runs(repository, workflow, "push", before), key=lambda run: run["id"], default=None)
    ended = newest and newest["conclusion"]
    if ended == "success":
        return set()
    if ended == "failure":
        return again(repository, workflow, newest["id"])
    raise Everything(f"no push run of {workflow} ended by itself on {before[:12]}, which it goes on from")


def bases(repository: str, run: int) -> list[str]:
    """The commits a pull request's run says it was checked against."""
    found = api(f"repos/{repository}/actions/runs/{run}/artifacts?per_page=100")
    names = (KEPT.fullmatch(kept["name"]) for kept in found["artifacts"])
    return [name.group(1) for name in names if name]


def landed(workflow: str) -> tuple[str, set[str]]:
    """The pushed commit, where its pull request's run answers for it, and
    the suites asked again all the same."""
    repository = os.environ.get("GITHUB_REPOSITORY", "")
    before, head = os.environ.get("BEFORE", ""), os.environ.get("GITHUB_SHA", "")
    if os.environ.get("EVENT") != "push":
        raise Everything("it is no push")
    if not (COMMIT.fullmatch(before) and COMMIT.fullmatch(head)) or not holds(head, before):
        raise Everything("it is no fast-forward")
    left = set() if workflow in OWN else unanswered(repository, workflow, before)
    for run in runs(repository, workflow, "pull_request", head):
        if run["conclusion"] == "success" and any(holds(before, base) for base in bases(repository, run["id"])):
            print(f"landed: run {run['id']} answered for {head[:12]}, and what {before[:12]} left red is asked "
                  f"again: {' '.join(sorted(left)) or 'nothing'}", file=sys.stderr)
            return head, left
    raise Everything(f"no pull request's run of {workflow} answers for {head[:12]}")


def main(arguments: list[str]) -> int:
    # The name asked with is the one written above, never the argument's own.
    asked = [workflow for workflow in (*JOBS, *OWN) if [workflow] == arguments]
    if not asked:
        print(f"usage: landed.py {' | '.join((*JOBS, *OWN))}", file=sys.stderr)
        return 2
    commit, left = "", set()
    try:
        commit, left = landed(asked[0])
    except (Everything, KeyError, TypeError) as why:
        print(f"landed: everything is run, as {why}", file=sys.stderr)
    print(f"commit={commit}\nagain={' '.join(sorted(left))}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
