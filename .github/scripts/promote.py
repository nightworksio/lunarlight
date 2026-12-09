"""Whether a commit on `next` may become `main`: python3 .github/scripts/promote.py <sha>

promote.yml asks it when a gate workflow ends on `next`. The commit is ready
when the latest run of every workflow in GATE for it, started by a push, has
passed. It prints `ready` or why not, and exits 0 when ready, 1 otherwise.
It needs GH_TOKEN with `actions: read` and GITHUB_REPOSITORY."""
import json
import os
import sys
import urllib.request

# The workflows whose every job a commit passes before main takes it.
GATE = ["ci", "php", "security"]


def verdict(runs: list[dict]) -> str | None:
    """Why the commit `runs` are of is not ready, or None where it is."""
    latest: dict[str, dict] = {}
    for run in sorted(runs, key=lambda run: run["created_at"]):
        if run.get("event") == "push":
            latest[run["name"]] = run
    waiting = []
    for name in GATE:
        run = latest.get(name)
        if run is None:
            waiting.append(f"{name} has not run")
        elif run.get("status") != "completed":
            waiting.append(f"{name} is still running")
        elif run.get("conclusion") != "success":
            waiting.append(f"{name} ended {run.get('conclusion')}")
    return "; ".join(waiting) or None


def runs(token: str, repository: str, sha: str) -> list[dict]:
    request = urllib.request.Request(
        f"https://api.github.com/repos/{repository}/actions/runs?head_sha={sha}&per_page=100",
        headers={"Authorization": f"Bearer {token}", "Accept": "application/vnd.github+json",
                 "User-Agent": "lunarlight-promote"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.loads(answer.read())["workflow_runs"]


def main(argv: list[str]) -> int:
    token, repository = os.environ.get("GH_TOKEN"), os.environ.get("GITHUB_REPOSITORY")
    if len(argv) != 2 or not token or not repository:
        print("usage: promote.py <sha>, with GH_TOKEN and GITHUB_REPOSITORY", file=sys.stderr)
        return 2
    why = verdict(runs(token, repository, argv[1]))
    print(f"promote: {why}" if why else "ready")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
