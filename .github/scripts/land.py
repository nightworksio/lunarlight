"""Lands a pull request by fast-forward:

    python3 .github/scripts/land.py <number>
    python3 .github/scripts/land.py <number> --repairs <what of main it repairs>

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
  would not be a fast-forward;
- main is not steady: the newest run a push to main started, of any of its
  workflows, is red or has not ended, or no push run of main's own head has
  started yet. Each is named.

Once main is moved, the head branch it landed is deleted from REMOTE, so
landed branches do not pile up there, and a stale `preflight/*` head
pushed again does not start its workflows. Only a branch of this
repository goes, only while it still points at the head that landed, and
never main itself; a branch that is kept is named with why, and the
landing stands either way.

So one pull request lands at a time, each on a main whose answer is known,
and a red main is mended before more lands on it. The landing that mends it
says so with --repairs, and what it repairs, which is printed with what was
passed over; everything else is asked of it as of any other. It is refused
where main is steady, as there is nothing to repair. Main's nightly runs hold
nothing back here: what a night finds by chance or by the day's date is the
ci-red issue's to tell and the release train's to wait for.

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


# What a push run of main may have ended as and leave it steady.
STEADY = {"success", "skipped", "neutral"}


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


def unsteady(repository: str, main: str) -> list[str]:
    """Each workflow whose newest push run on BRANCH is red or has not
    ended. A workflow that a push starts only for some paths is held to the
    last push that started it. GitHub starts a push's runs a while after it,
    so where none is of `main`, the head, they have yet to start."""
    pages = api(f"repos/{repository}/actions/workflows?per_page=100", pages=True)
    found, heads = [], set()
    for workflow in (each for page in pages for each in page["workflows"] if each["state"] == "active"):
        runs = api(f"repos/{repository}/actions/workflows/{workflow['id']}/runs"
                   f"?branch={BRANCH}&event=push&per_page=10")["workflow_runs"]
        if not runs:
            continue
        newest = max(runs, key=lambda run: run["id"])
        heads.add(newest["head_sha"])
        ended = newest.get("conclusion") if newest.get("status") == "completed" else None
        if ended not in STEADY:
            found.append(f"{workflow['name']} {'is ' + ended if ended else 'has not finished'} on "
                         f"{newest['head_sha'][:12]} ({newest['html_url']})")
    if main not in heads:
        found.append(f"no run of {main[:12]}, its head, has started")
    return found


def steady(repository: str, main: str, repairs: str | None) -> str:
    """What is said of a landing that repairs main, or nothing; a Stop where
    main is not steady and the landing does not say it repairs it."""
    found = unsteady(repository, main)
    if repairs is None:
        if found:
            raise Stop(f"{BRANCH} is not steady: {'; '.join(found)}. Wait for it, or, where this pull request "
                       "is what mends it, say so with --repairs and what it repairs")
        return ""
    if not found:
        raise Stop(f"{BRANCH} is steady, so there is nothing for --repairs to repair; land it without")
    return f", which repairs {repairs}, over: {'; '.join(found)}"


def branch(pull: dict, repository: str) -> tuple[str | None, str]:
    """The head branch of `pull` that landing it may delete, or None and
    why it stays: one of another repository (a fork's) is not ours to
    delete, main is never deleted, and a name git would not take as a
    branch's, or would read as a flag, is not handed to it."""
    head = pull.get("head") or {}
    name = head.get("ref")
    if (head.get("repo") or {}).get("full_name") != repository:
        return None, "it is not a branch of this repository"
    if not isinstance(name, str) or name == BRANCH:
        return None, f"it is {BRANCH}" if name == BRANCH else "the pull request names no branch"
    if name.startswith("-") or git("check-ref-format", f"refs/heads/{name}").returncode != 0:
        return None, f"{name!r} is no branch's name"
    return name, ""


def delete(remote: str, name: str, head: str) -> str:
    """Deletes branch `name` from `remote` where it still points at `head`,
    and says what was done. A branch pushed to since it landed is kept, as
    what it holds has not landed."""
    ref = f"refs/heads/{name}"
    deleted = git("push", "--quiet", f"--force-with-lease={ref}:{head}", remote, f":{ref}")
    if deleted.returncode != 0:
        return f"; kept {name}, which could not be deleted: {deleted.stderr.strip()}"
    return f"; deleted {name}"


def land(number: int, repairs: str | None = None) -> str:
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
    over = steady(repository, main, repairs)
    name, kept = branch(pull, repository)
    if os.environ.get("DRY_RUN") == "1":
        then = f"; would delete {name}" if name else f"; would keep its branch, as {kept}"
        return f"would move {BRANCH} from {main[:12]} to {head[:12]}, #{number}'s head{over}{then}"
    pushed = git("push", "--quiet", remote, f"{head}:refs/heads/{BRANCH}")
    if pushed.returncode != 0:
        raise Stop(f"{BRANCH} could not be moved to {head[:12]}: {pushed.stderr.strip()}")
    then = delete(remote, name, head) if name else f"; kept its branch, as {kept}"
    return f"moved {BRANCH} from {main[:12]} to {head[:12]}, #{number}'s head{over}{then}"


def main(arguments: list[str]) -> int:
    match arguments:
        case [number]:
            repairs = None
        case [number, "--repairs", what] if what.strip():
            repairs = " ".join(what.split())
        case _:
            number, repairs = "", None
    if not NUMBER.fullmatch(number):
        print("usage: land.py <pull request number> [--repairs <what of main it repairs>]", file=sys.stderr)
        return 2
    try:
        print(f"land: {land(int(number), repairs)}")
    except Stop as stop:
        print(f"land: {stop}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
