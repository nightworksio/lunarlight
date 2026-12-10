"""The commit main is moved to: python3 .github/scripts/promote.py

promote.yml runs it when a gate workflow ends on `next`, and by hand. It
reads origin/main and origin/next from the checkout, and the runs of pushes
to `next` from the API. main moves only forward, to a commit on `next`
that descends from it, and only to one where the latest run of every
workflow in GATE passed and where every workflow in PATHS, which runs only
on a push that changes its paths, passed at its latest run on a commit
since main. Of those it takes the newest, so a promote that is cancelled,
or that ran for an older commit, is made good by the next one. It writes
`target=<that commit>`, or `target=` where main stays, to GITHUB_OUTPUT.

A `next` behind main, or apart from it, is no state a promote makes right
by itself: it says how the two stand and what to do, and exits 1, so its
run is red; red.py reports the same from the API. It needs GH_TOKEN with
`actions: read` and GITHUB_REPOSITORY."""
import json
import os
import pathlib
import subprocess
import sys
import urllib.request

# The workflows whose every job a commit passes before main takes it, each
# run on every push to next.
GATE = ["ci", "php", "security"]
# The workflows that run on a push to next only where it changes their
# paths: one that ran on a commit main does not hold yet passes before main
# takes that commit or a later one.
PATHS = ["kit"]
# The branch the gate runs on, and the one it moves.
NEXT, MAIN = "next", "main"


def verdict(runs: list[dict]) -> str | None:
    """Why the commit `runs` are of is not ready by GATE, or None where it is."""
    latest: dict[str, dict] = {}
    for run in sorted(runs, key=lambda run: run["created_at"]):
        if run.get("event") == "push":
            latest[run["name"]] = run
    waiting = []
    for name in GATE:
        run = latest.get(name)
        if run is None:
            waiting.append(f"{name} has not run")
        else:
            waiting += ended(name, run)
    return "; ".join(waiting) or None


def ended(name: str, run: dict) -> list[str]:
    """Why a run holds its commit, or nothing where it passed."""
    if run.get("status") != "completed":
        return [f"{name} is still running"]
    if run.get("conclusion") != "success":
        return [f"{name} ended {run.get('conclusion')}"]
    return []


def paths_verdict(runs: list[dict], since: set[str]) -> str | None:
    """Why PATHS hold a commit whose own and earlier commits since main are
    `since`, or None where they do not."""
    latest: dict[str, dict] = {}
    for run in sorted(runs, key=lambda run: run["created_at"]):
        if run.get("event") == "push" and run["name"] in PATHS and run["head_sha"] in since:
            latest[run["name"]] = run
    waiting = []
    for name in PATHS:
        if name in latest:
            waiting += [f"{why} on {latest[name]['head_sha'][:8]}" for why in ended(name, latest[name])]
    return "; ".join(waiting) or None


def choose(commits: list[str], runs: list[dict]) -> tuple[str | None, str]:
    """The newest of `commits` (main's descendants on next, the newest
    first) that main may take, and what was found."""
    by: dict[str, list[dict]] = {}
    for run in runs:
        by.setdefault(run["head_sha"], []).append(run)
    pushed = [commit for commit in commits if commit in by]
    if not pushed:
        return None, f"no gate workflow has run on the {len(commits)} commits next holds past main"
    first = None
    for index, commit in enumerate(commits):
        if commit not in by:
            continue
        why = verdict(by[commit]) or paths_verdict(runs, set(commits[index:]))
        if why is None:
            return commit, f"{commit} passed every gate workflow"
        first = first or f"{commit[:8]}, the newest commit pushed, waits: {why}"
    return None, f"{first}; no earlier commit pushed past main passed either"


def git(root: pathlib.Path, *arguments: str) -> str:
    return subprocess.run(["git", *arguments], cwd=root, capture_output=True, text=True, check=True).stdout.strip()


def ancestor(root: pathlib.Path, older: str, newer: str) -> bool:
    return subprocess.run(["git", "merge-base", "--is-ancestor", older, newer], cwd=root,
                          capture_output=True, check=False).returncode == 0


def standing(root: pathlib.Path, main: str, next_: str) -> str:
    """How next stands to main: same, ahead, behind or apart."""
    if main == next_:
        return "same"
    if ancestor(root, main, next_):
        return "ahead"
    return "behind" if ancestor(root, next_, main) else "apart"


# What to do where next does not hold main, which NEXT.md in the
# orchestrator's notes says at more length.
ADVICE = {
    "behind": "main took commits next does not hold, which only a push past the promote makes: "
              "move next up to it, `git push origin origin/main:refs/heads/next`, and push the batch again on top",
    "apart": "main took commits next does not hold, and next holds commits main does not: rebase next's own "
             "commits onto origin/main, check them, and push them with `git push --force-with-lease=next:<old next> "
             "origin <new>:refs/heads/next`; main is never forced",
}


def decide(root: pathlib.Path, runs: list[dict]) -> tuple[int, str | None, list[str]]:
    """The exit code, the commit main moves to, and what to say, from the
    checkout at `root` and the runs of pushes to next."""
    main = git(root, "rev-parse", f"origin/{MAIN}")
    next_ = git(root, "rev-parse", f"origin/{NEXT}")
    stands = standing(root, main, next_)
    if stands == "same":
        return 0, None, [f"main is next, {main}"]
    if stands != "ahead":
        said = f"next ({next_[:8]}) is {'behind' if stands == 'behind' else 'apart from'} main ({main[:8]})"
        return 1, None, [f"::error::{said}, so main is not moved: {ADVICE[stands]}"]
    commits = git(root, "rev-list", "--topo-order", "--ancestry-path", f"{main}..{next_}").split()
    target, said = choose(commits, runs)
    return 0, target, [said]


def runs(token: str, repository: str) -> list[dict]:
    """The runs of the latest pushes to next made from this repository."""
    request = urllib.request.Request(
        f"https://api.github.com/repos/{repository}/actions/runs?branch={NEXT}&event=push&per_page=100",
        headers={"Authorization": f"Bearer {token}", "Accept": "application/vnd.github+json",
                 "User-Agent": "lunarlight-promote"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        found = json.loads(answer.read())["workflow_runs"]
    return [run for run in found if (run.get("head_repository") or {}).get("full_name") == repository]


def main(argv: list[str]) -> int:
    token, repository = os.environ.get("GH_TOKEN"), os.environ.get("GITHUB_REPOSITORY")
    if len(argv) != 1 or not token or not repository:
        print("usage: promote.py, with GH_TOKEN and GITHUB_REPOSITORY", file=sys.stderr)
        return 2
    code, target, said = decide(pathlib.Path.cwd(), runs(token, repository))
    for line in said:
        print(line if line.startswith("::") else f"promote: {line}")
    with open(os.environ.get("GITHUB_OUTPUT", os.devnull), "a", encoding="utf-8") as output:
        output.write(f"target={target or ''}\n")
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv))
