"""Keeps one issue labelled `ci-red` while anything on next's gate or on
main is red: python3 .github/scripts/red.py   (red.yml runs it)

Each run reads the whole state from the API rather than from the issue or
from the event that started it, so two runs that overlap write the same
answer and the last one written is true. A watched workflow is red where
its latest completed run failed, timed out or never started: a run of a
push to next for the gate promote.py waits on, since a batch is pushed
there and main takes only what passed, and a run on main for the rest; a
scheduled one is red too where it had no scheduled run within its window,
which is how a schedule GitHub turned off, or one that stopped starting,
is noticed. next is red too where it does not hold main, behind it or apart
from it, which promote.py leaves for a person to set right. The issue lists
every one, red or ticked off, with each failed job, its link and the first
errors its log holds, and it is closed when all are green.

A workflow's runs are told apart where one kind cannot answer for another:
a push does not clear what a nightly run of ci found, since the nightly
runs jobs the push does not, and a night of whole is answered for only by
the same night of a later week, since each night takes a different share.

It needs GH_TOKEN with `issues: write` and `actions: read`, and
GITHUB_REPOSITORY."""
import datetime
import json
import os
import re
import sys
import urllib.error
import urllib.request
from dataclasses import dataclass

import promote

LABEL = "ci-red"
TITLE = "CI is red"
DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
# The workflows watched, by file, and red.yml's `workflow_run` names them.
WATCHED = ["ci", "php", "security", "kit", "sonar", "fuzz", "whole", "pins", "codeql", "release"]
# How long each scheduled workflow may go without a scheduled run: its
# period and two hours more, since GitHub starts a scheduled run late when
# it is busy.
WINDOWS = {
    "ci": datetime.timedelta(hours=26),
    "fuzz": datetime.timedelta(hours=26),
    "whole": datetime.timedelta(hours=26),
    "release": datetime.timedelta(hours=26),
    "pins": datetime.timedelta(days=8),
    "codeql": datetime.timedelta(days=8),
}
RED = {"failure", "timed_out", "startup_failure"}
# A run cancelled, skipped or waiting on a person says nothing either way.
ANSWERS = RED | {"success"}
EVENTS = ["push", "schedule", "workflow_dispatch"]
# A night of whole started by hand says which in its title (whole.yml's
# run-name); one started without a day takes the day it starts on.
NIGHT = re.compile(r"\bday ([0-6])\b")
ERROR = re.compile(r"^\S+Z ##\[error\](.*)$", re.M)
GENERIC = re.compile(r"^(Process completed|Failed) with exit code:? \d+\.?$")
ERRORS_PER_JOB = 5
JOBS_READ = 10
# The most jobs the API lists on a page.
PAGE = 100


@dataclass
class Entry:
    key: str
    red: bool
    line: str


def when(text: str) -> datetime.datetime:
    return datetime.datetime.fromisoformat(text.replace("Z", "+00:00"))


def branch(workflow: str, event: str) -> str:
    """The branch whose runs of `event` answer for `workflow`: next for a
    push of the gate, main for everything else."""
    if event == "push" and workflow in promote.GATE + promote.PATHS:
        return promote.NEXT
    return promote.MAIN


def part(workflow: str, run: dict) -> str:
    """Which kind of run of `workflow` this is, of those that answer only for
    their own kind."""
    if workflow == "whole":
        named = NIGHT.search(run.get("display_title") or "")
        day = int(named.group(1)) if named else (when(run["created_at"]).weekday() + 1) % 7
        return DAYS[day]
    return "push" if run["event"] == "push" else "scheduled"


def errors(log: str) -> list[str]:
    """The first errors a job's log holds, the step's own exit code only
    where nothing else was said."""
    found = [line.strip() for line in ERROR.findall(log)]
    said = [line for line in found if not GENERIC.match(line)]
    return [line[:300] for line in (said or found)[:ERRORS_PER_JOB]]


class Api:
    """The few REST calls red.py makes, over urllib."""

    def __init__(self, token: str, repository: str):
        self.token = token
        self.repository = repository

    def call(self, method: str, path: str, body: dict | None = None, raw: bool = False):
        request = urllib.request.Request(
            f"https://api.github.com/repos/{self.repository}/{path}",
            method=method,
            data=None if body is None else json.dumps(body).encode(),
            headers={"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28",
                     "User-Agent": "lunarlight-red", "Content-Type": "application/json"},
        )
        # A log is a redirect to storage that refuses the token, so the token
        # goes to GitHub alone.
        request.add_unredirected_header("Authorization", f"Bearer {self.token}")
        with urllib.request.urlopen(request, timeout=60) as answer:
            text = answer.read().decode("utf-8", "replace")
        if raw:
            return text
        return json.loads(text) if text else None

    def get(self, path: str):
        return self.call("GET", path)

    def log(self, job: int) -> str:
        return self.call("GET", f"actions/jobs/{job}/logs", raw=True)

    def missing(self, path: str) -> bool:
        try:
            self.call("GET", path)
        except urllib.error.HTTPError as refused:
            if refused.code == 404:
                return True
            raise
        return False


def runs(api, workflow: str) -> list[dict]:
    """The completed runs of `workflow` on the branch each event answers on
    (branch()) that this repository's own commits started, newest first: a
    pull request from a fork's branch of the same name is not one of them."""
    found = []
    for event in EVENTS:
        answer = api.get(f"actions/workflows/{workflow}.yml/runs"
                         f"?branch={branch(workflow, event)}&event={event}&status=completed&per_page=10")
        found += [run for run in answer["workflow_runs"] if run.get("conclusion") in ANSWERS
                  and (run.get("head_repository") or {}).get("full_name") == api.repository]
    return sorted(found, key=lambda run: run["created_at"], reverse=True)


def jobs_of(api, run: dict) -> list[dict]:
    """Every job of `run`, page after page: a run of many shards lists more
    than the 100 a page holds, and a page with fewer is the last."""
    found: list[dict] = []
    page = 1
    while True:
        listed = api.get(f"actions/runs/{run['id']}/jobs?filter=latest&per_page={PAGE}&page={page}")["jobs"]
        found += listed
        if len(listed) < PAGE:
            return found
        page += 1


def failed(api, run: dict) -> list[str]:
    """Each failed job of `run`, its link, and the first errors of its log."""
    # A job cancelled inside a run that went on, as when its runner was shut
    # down, is named with the jobs that failed.
    jobs = [job for job in jobs_of(api, run) if job.get("conclusion") in RED | {"cancelled"}]
    lines = []
    for index, job in enumerate(jobs):
        lines.append(f"  - [`{job['name']}`]({job['html_url']}) ended {job['conclusion']}")
        if index >= JOBS_READ:
            continue
        try:
            said = errors(api.log(job["id"]))
        except urllib.error.URLError:
            said = ["(its log could not be read)"]
        lines += [f"    - `{line.replace('`', chr(39))}`" for line in said]
    if not jobs:
        lines.append("  - no job ended red: the workflow did not start, or its file was refused")
    return lines


def entries(api, now: datetime.datetime) -> list[Entry]:
    found = []
    for workflow in WATCHED:
        every = runs(api, workflow)
        found += latest(api, workflow, every)
        if workflow in WINDOWS:
            found.append(on_time(workflow, every, now))
    found.append(standing(api))
    return found


def latest(api, workflow: str, every: list[dict]) -> list[Entry]:
    """An entry for each part of `workflow` (part()), by its newest of
    `every`, its runs newest first: red with its failed jobs, or green."""
    newest: dict[str, dict] = {}
    for run in every:
        newest.setdefault(part(workflow, run), run)
    found = []
    for name, run in sorted(newest.items()):
        key = f"{workflow} {name}"
        title = f"[run {run['run_number']}]({run['html_url']}) of `{run['head_sha'][:8]}`"
        if run["conclusion"] in RED:
            lines = [f"- [ ] **{key}**: {run['conclusion']} in {title}", *failed(api, run)]
            found.append(Entry(key, True, "\n".join(lines)))
        else:
            found.append(Entry(key, False, f"- [x] **{key}**: {run['conclusion']} in {title}"))
    return found


def on_time(workflow: str, every: list[dict], now: datetime.datetime) -> Entry:
    """Whether `workflow`, whose runs newest first are `every`, ran on its
    schedule within its window (WINDOWS) before `now`."""
    window = WINDOWS[workflow]
    scheduled = [run for run in every if run["event"] == "schedule"]
    key = f"{workflow} on time"
    hours = int(window.total_seconds() // 3600)
    if scheduled and now - when(scheduled[0]["created_at"]) <= window:
        return Entry(key, False, f"- [x] **{key}**: a scheduled run within {hours} h")
    last = f"since {scheduled[0]['created_at']}" if scheduled else "at all"
    return Entry(key, True, f"- [ ] **{key}**: no scheduled run {last}, and its window is {hours} h")


def standing(api) -> Entry:
    """Whether next holds main, as promote.py needs it to move main."""
    key = "next holds main"
    try:
        answer = api.get(f"compare/{promote.MAIN}...{promote.NEXT}")
    except urllib.error.HTTPError as refused:
        if refused.code != 404:
            raise
        return Entry(key, True, f"- [ ] **{key}**: there is no branch {promote.NEXT}")
    status = answer["status"]
    if status in ("identical", "ahead"):
        return Entry(key, False, f"- [x] **{key}**: next is {answer['ahead_by']} commits past main")
    stands = "behind" if status == "behind" else "apart"
    said = (f"next is {answer['behind_by']} commits behind main" if stands == "behind" else
            f"next and main are apart, {answer['ahead_by']} commits on next and {answer['behind_by']} on main "
            f"that the other does not hold")
    return Entry(key, True, f"- [ ] **{key}**: {said}, so main is not moved: {promote.ADVICE[stands]}")


def body(found: list[Entry]) -> str:
    return "\n".join([
        "Written by `.github/scripts/red.py` each time a watched workflow ends on next or main, and "
        "hourly. A box is ticked when that workflow is green again, and the issue is closed "
        "when all are.",
        "",
        *[entry.line for entry in found],
        "",
    ])


def open_red(text: str) -> set[str]:
    """The keys an issue's body holds as red."""
    return set(re.findall(r"^- \[ \] \*\*(.+?)\*\*", text, re.M))


def report(api, now: datetime.datetime) -> str:
    """Opens, updates or closes the issue, and says which it did."""
    found = entries(api, now)
    red = {entry.key for entry in found if entry.red}
    issues = api.get(f"issues?labels={LABEL}&state=open&per_page=10")
    issue = next((item for item in issues if "pull_request" not in item), None)
    text = body(found)
    if issue is None:
        if not red:
            return "every watched workflow is green"
        if api.missing(f"labels/{LABEL}"):
            api.call("POST", "labels", {"name": LABEL, "color": "b60205",
                                        "description": "A workflow on next or main is red; red.py keeps it"})
        made = api.call("POST", "issues", {"title": TITLE, "body": text, "labels": [LABEL]})
        return f"opened #{made['number']}: {', '.join(sorted(red))}"
    number = issue["number"]
    if not red:
        api.call("PATCH", f"issues/{number}", {"body": text, "state": "closed", "state_reason": "completed"})
        return f"closed #{number}"
    new = red - open_red(issue.get("body") or "")
    api.call("PATCH", f"issues/{number}", {"body": text})
    if new:
        api.call("POST", f"issues/{number}/comments", {"body": f"Red: {', '.join(sorted(new))}."})
    return f"updated #{number}: {', '.join(sorted(red))}"


def main() -> int:
    token, repository = os.environ.get("GH_TOKEN"), os.environ.get("GITHUB_REPOSITORY")
    if not token or not repository:
        print("red.py: it needs GH_TOKEN and GITHUB_REPOSITORY", file=sys.stderr)
        return 2
    print(f"red.py: {report(Api(token, repository), datetime.datetime.now(datetime.UTC))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
