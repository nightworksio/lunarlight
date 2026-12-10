"""A week of the workflows' runs on next and main, summed:
python3 .github/scripts/trend.py

trend.yml runs it weekly. For each workflow it writes how many runs ended in
the last seven days, how many of them failed, and their time in all and at
the median, as a table in the step summary, so a workflow that grows slower
or redder week by week is seen. The gate's pushes run on next and the rest
on main, so both are read. It needs GH_TOKEN with `actions: read` and
GITHUB_REPOSITORY."""
import datetime
import json
import os
import statistics
import sys
import urllib.request

import promote

DAYS = 7
BRANCHES = [promote.NEXT, promote.MAIN]


def when(text: str) -> datetime.datetime:
    return datetime.datetime.fromisoformat(text.replace("Z", "+00:00"))


def summed(runs: list[dict], now: datetime.datetime) -> list[dict]:
    """Each workflow's runs that ended in the last week, summed, by name: a
    cancelled run is no failure, and a run's time is from its start to its
    end."""
    by: dict[str, list[dict]] = {}
    for run in runs:
        # Dependabot's runs are named for each update, and are no workflow of
        # the repository's.
        ours = str(run.get("path", "")).startswith(".github/workflows/")
        if not ours or run.get("status") != "completed" or now - when(run["updated_at"]) > datetime.timedelta(days=DAYS):
            continue
        by.setdefault(run["name"], []).append(run)
    rows = []
    for name, found in sorted(by.items()):
        minutes = [(when(run["updated_at"]) - when(run["run_started_at"])).total_seconds() / 60 for run in found]
        rows.append({"workflow": name, "runs": len(found),
                     "failed": sum(run.get("conclusion") not in ("success", "skipped", "cancelled") for run in found),
                     "minutes": round(sum(minutes)), "median": round(statistics.median(minutes))})
    return rows


def table(rows: list[dict]) -> str:
    lines = ["| workflow | runs | failed | minutes | median |", "| --- | --- | --- | --- | --- |"]
    lines += [f"| {row['workflow']} | {row['runs']} | {row['failed']} | {row['minutes']} | {row['median']} |"
              for row in rows]
    return "\n".join([f"## The last {DAYS} days on {' and '.join(BRANCHES)}", "", *lines, ""])


def runs(token: str, repository: str, since: datetime.datetime) -> list[dict]:
    return [run for branch in BRANCHES for run in branch_runs(token, repository, since, branch)]


def branch_runs(token: str, repository: str, since: datetime.datetime, branch: str) -> list[dict]:
    found, page = [], 1
    while True:
        request = urllib.request.Request(
            f"https://api.github.com/repos/{repository}/actions/runs?branch={branch}&per_page=100&page={page}"
            f"&created=>={since.date().isoformat()}",
            headers={"Authorization": f"Bearer {token}", "Accept": "application/vnd.github+json",
                     "User-Agent": "lunarlight-trend"})
        with urllib.request.urlopen(request, timeout=60) as answer:
            batch = json.loads(answer.read())["workflow_runs"]
        found += batch
        if len(batch) < 100 or page >= 20:
            return found
        page += 1


def main() -> int:
    token, repository = os.environ.get("GH_TOKEN"), os.environ.get("GITHUB_REPOSITORY")
    if not token or not repository:
        print("trend.py: it needs GH_TOKEN and GITHUB_REPOSITORY", file=sys.stderr)
        return 2
    now = datetime.datetime.now(datetime.UTC)
    text = table(summed(runs(token, repository, now - datetime.timedelta(days=DAYS)), now))
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as file:
            file.write(text)
    print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
