"""Lands a pull request by fast-forward: python3 .github/scripts/land.py <number>

Work lands on main as the very commits that were signed and checked: the
pull request's branch is rebased onto main and signed again by its owner,
and once every check on its head has passed, main is moved to that head
with a plain `git push`, so GitHub marks the pull request merged and no
commit is written anew. This refuses to push where

- the pull request is not open, or its base is not main;
- a check main requires is missing from its head or has not succeeded;
- any other check run or status on its head has not passed, but a
  cancelled run that a later run of the same check replaced;
- its head is not a descendant of main as the remote has it, so the push
  would not be a fast-forward.

The checks main requires are those its rulesets name, or the lines of
REQUIRED where it is set; Lunarlight's is `report`, ci.yml's gate, which
fails where any job of it failed. Where none is required it lands
nothing, as every check that happened to run could then be all of them.

GitHub cancels a workflow's run where a newer one starts for the same
commit, and where a pull request's base is edited, and the cancelled run
stays on the commit for good. So a cancelled run is set aside where a run
of the same check, by the same app and on the same commit, started later;
that later run is judged as any other. Nothing else is ever set aside: a
run that failed holds the commit back whatever ran after it.

It asks the API through `gh api`, or the command LAND_API names, with
GITHUB_REPOSITORY (owner/name), fetches from and pushes to REMOTE (origin
by default), and with DRY_RUN=1 says what it would push. It exits 0 when
main is the pull request's head, 1 saying why where it is not, and 2 when
the number is no number."""
import json
import os
import re
import shlex
import subprocess
import sys
from typing import Any

BRANCH = "main"
# What a check main does not require may have ended as and still be green:
# a skipped job, and a neutral one, ran nothing that failed. A required one
# must have succeeded.
GREEN = {"success", "skipped", "neutral"}
# A pull request's number, and a remote's name, as git takes one: never a
# flag, and nothing a shell or a refspec reads as more than a name.
# When a check run started, as the API writes it: of one width, so that the
# later of two is the greater string. Anything else is no time to order by.
STARTED = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ", re.ASCII)
NUMBER = re.compile(r"[1-9]\d{0,9}", re.ASCII)
REMOTE = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]*")


class Stop(Exception):
    """The pull request cannot land, and why."""


def api(path: str, pages: bool = False) -> Any:
    """The JSON the API answers for `path`, every page of it where `pages`
    is set."""
    command = [*shlex.split(os.environ.get("LAND_API", "gh api")), *(["--paginate", "--slurp"] if pages else []), path]
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise Stop(f"the API answered {path} with: {done.stderr.strip() or done.stdout.strip()}")
    return json.loads(done.stdout)


def git(*arguments: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", *arguments], capture_output=True, text=True, check=False)


def required(repository: str) -> list[str]:
    """The checks main requires: REQUIRED's lines, or its rulesets'."""
    given = os.environ.get("REQUIRED")
    if given is not None:
        return sorted({line.strip() for line in given.splitlines() if line.strip()})
    pages = api(f"repos/{repository}/rules/branches/{BRANCH}?per_page=100", pages=True)
    rules = [rule for page in pages for rule in page if rule.get("type") == "required_status_checks"]
    return sorted({check["context"] for rule in rules
                   for check in rule.get("parameters", {}).get("required_status_checks", [])})


def check(run: dict) -> tuple:
    """The check `run` is a run of: its name and the app that made it, so
    that one app's run never stands in for another's of the same name."""
    return run["name"], (run.get("app") or {}).get("id")


def replaced(run: dict, runs: list[dict]) -> bool:
    """Whether a run of `run`'s check among `runs` started after it. The
    order is the API's times alone, never the order of its list. Nothing
    replaced it where a run of the check tells no time, and nothing where
    none started later: of two that started in the same second neither is
    the later one."""
    starts = [other.get("started_at") for other in runs if check(other) == check(run)]
    if not all(isinstance(start, str) and STARTED.fullmatch(start) for start in starts):
        return False
    return max(starts) > run["started_at"]


def unchecked(repository: str, head: str, wanted: list[str]) -> list[str]:
    """Each check `head` lacks of `wanted`, and each check run or status on
    it that has not passed. A run counts only where it names `head` as its
    commit, so one of another commit neither passes for it nor replaces a
    cancelled run of it."""
    pages = api(f"repos/{repository}/commits/{head}/check-runs?per_page=100", pages=True)
    listed = [run for page in pages for run in page.get("check_runs", [])]
    runs = [run for run in listed if run.get("head_sha") == head]
    status = api(f"repos/{repository}/commits/{head}/status")
    statuses = status.get("statuses", [])
    ran = {run["name"] for run in runs} | {item["context"] for item in statuses}
    found = [f"{name}, which main requires, has not run on it" for name in wanted if name not in ran]
    found += [f"{run['name']} ran on another commit" for run in listed if run.get("head_sha") != head]
    for run in runs:
        ended = run.get("conclusion") or run.get("status")
        if run.get("status") == "completed" and ended == "cancelled":
            if not replaced(run, runs):
                found.append(f"{run['name']} is cancelled and no run of it started later; run it again")
        elif run.get("status") != "completed" or ended not in ({"success"} if run["name"] in wanted else GREEN):
            found.append(f"{run['name']} is {ended}")
    found += [f"{item['context']} is {item.get('state')}" for item in statuses if item.get("state") != "success"]
    return found


def remote_name() -> str:
    """The remote fetched from and pushed to, REMOTE or origin."""
    name = os.environ.get("REMOTE", "origin")
    if not REMOTE.fullmatch(name):
        raise Stop(f"{name!r} is no remote's name")
    return name


def open_pull(repository: str, number: int) -> dict:
    """The open pull request to BRANCH that `number` names, found among
    those the API lists. The number given is only compared, so what is
    fetched and pushed is named by the API's answer, never by the caller."""
    pages = api(f"repos/{repository}/pulls?state=open&base={BRANCH}&per_page=100", pages=True)
    for pull in (pull for page in pages for pull in page):
        if (type(pull.get("number")) is int and pull["number"] == number and pull.get("state") == "open"
                and pull.get("base", {}).get("ref") == BRANCH):
            return pull
    raise Stop(f"#{number} is no open pull request to {BRANCH}")


def land(number: int) -> str:
    repository = os.environ.get("GITHUB_REPOSITORY", "")
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repository):
        raise Stop("GITHUB_REPOSITORY names no repository")
    remote = remote_name()
    pull = open_pull(repository, number)
    head = pull["head"]["sha"]
    if not re.fullmatch(r"[0-9a-f]{40}", head):
        raise Stop(f"#{number} names no head commit")
    wanted = required(repository)
    if not wanted:
        raise Stop(f"{BRANCH} requires no check, so nothing says #{number} passed; "
                   "name them in its ruleset, or in REQUIRED")
    failed = unchecked(repository, head, wanted)
    if failed:
        raise Stop(f"the checks on {head[:12]} have not all passed: {'; '.join(failed)}")
    for ref in [f"refs/heads/{BRANCH}", f"refs/pull/{pull['number']}/head"]:
        fetched = git("fetch", "--quiet", remote, ref)
        if fetched.returncode != 0:
            raise Stop(f"{ref} could not be fetched from {remote}: {fetched.stderr.strip()}")
    main = git("rev-parse", "--verify", f"refs/remotes/{remote}/{BRANCH}^{{commit}}").stdout.strip()
    if git("cat-file", "-e", f"{head}^{{commit}}").returncode != 0:
        raise Stop(f"{head[:12]} is not in this clone after the fetch")
    if git("merge-base", "--is-ancestor", main, head).returncode != 0:
        raise Stop(f"{head[:12]} does not stand on {BRANCH} ({main[:12]}); rebase it onto {BRANCH} and sign it again")
    if os.environ.get("DRY_RUN") == "1":
        return f"would move {BRANCH} from {main[:12]} to {head[:12]}, #{number}'s head"
    pushed = git("push", "--quiet", remote, f"{head}:refs/heads/{BRANCH}")
    if pushed.returncode != 0:
        raise Stop(f"{BRANCH} could not be moved to {head[:12]}: {pushed.stderr.strip()}")
    return f"moved {BRANCH} from {main[:12]} to {head[:12]}, #{number}'s head"


def main(arguments: list[str]) -> int:
    if len(arguments) != 1 or not NUMBER.fullmatch(arguments[0]):
        print("usage: land.py <pull request number>", file=sys.stderr)
        return 2
    try:
        print(f"land: {land(int(arguments[0]))}")
    except Stop as stop:
        print(f"land: {stop}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
