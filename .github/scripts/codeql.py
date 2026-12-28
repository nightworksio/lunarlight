"""Fails while CodeQL holds an open alert in shipped code on this run's ref:
python3 .github/scripts/codeql.py   (codeql.yml's alerts job runs it)

Shipped code is what .github/codeql/codeql-config.yml does not leave out.
CodeQL reads none of what it leaves out, and an alert found there before it
was left out is passed over here too, by the same paths.

A pull request and a push fail for an alert in a file the change touches, or
of a query its base was asked, and any other run for every one. A query
GitHub adds on a day of its own finds what it finds in code the change leaves
alone, so that is named in the log and the summary, and the weekly run fails
for it. The queries an analysis asked are the rules its SARIF lists. Where
the base has no analysis that asked a query of the alert's language, which
queries are new cannot be told, and the change fails for the alert.

A push fails for the alerts it opened alone:

- an alert of a query that can be raised on the default branch alone
  (DEFAULT_BRANCH_ALONE) is on no pull request, so no push could have known
  of it. It is named in a push's log and summary, and the weekly run fails
  for it;
- so is one that was open at BASE already, the last push where this job
  passed: one that someone opened again, or that the weekly run found on it
  first. An alert was there where an analysis of that very commit holds its number.
  One that no analysis can place counts as opened since, and so does every
  one where BASE is empty. Held against the last push that passed, an alert
  a push opened fails each push after it until it is gone.

It needs GH_TOKEN with `security-events: read`, GITHUB_REPOSITORY, REF, the
ref the alerts were found on (refs/heads/main, or refs/pull/<n>/merge),
EVENT, the event's name, on a push and a pull request BASE, the commit the
change is read against, and on a pull request BASE_REF, the ref BASE was
analysed on. It is run in a checkout whose history holds BASE."""
import json
import os
import pathlib
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[2]
CONFIG = ROOT / ".github/codeql/codeql-config.yml"
# The queries of CodeQL that ask what a job does to the default branch's
# cache: the three that import CachePoisoningQuery.qll, in CWE-349 of its
# queries for Actions. One it adds is no name of this list, and fails a push.
DEFAULT_BRANCH_ALONE = frozenset({
    "actions/cache-poisoning/code-injection",
    "actions/cache-poisoning/direct-cache",
    "actions/cache-poisoning/poisonable-step",
})
JSON = "application/vnd.github+json"
SARIF = "application/sarif+json"
# The pages of analyses read for those of a commit, a hundred to a page.
PAGES = 5


def ignored(config: str) -> list[str]:
    """The paths-ignore of a CodeQL configuration, each a glob."""
    listed = re.search(r"^paths-ignore:\n((?: {2}- .*\n)+)", config, re.M)
    if listed is None:
        raise ValueError("the CodeQL configuration has no paths-ignore list")
    return [line.strip()[2:].strip().strip('"') for line in listed.group(1).splitlines()]


def pattern(glob: str) -> re.Pattern:
    """A glob as CodeQL reads one: `**` any number of directories, `*` any
    characters within one."""
    text = re.escape(glob).replace(r"\*\*/", "(?:.*/)?").replace(r"/\*\*", "(?:/.*)?")
    return re.compile(text.replace(r"\*\*", ".*").replace(r"\*", "[^/]*") + "$")


def shipped(alerts: list[dict], globs: list[str]) -> list[dict]:
    patterns = [pattern(glob) for glob in globs]
    return [alert for alert in alerts
            if not any(p.match(alert["most_recent_instance"]["location"]["path"]) for p in patterns)]


TRIES = 3


def answer(request: urllib.request.Request, pause: float = 5) -> Any:
    """What the API answers, asked TRIES times at most, `pause` seconds apart:
    an answer it fails to give once is no alert."""
    for left in range(TRIES - 1, -1, -1):
        try:
            with urllib.request.urlopen(request, timeout=60) as given:
                return json.loads(given.read())
        except (urllib.error.URLError, TimeoutError, ValueError):
            if not left:
                raise
            time.sleep(pause)
    return []


def ask(token: str, repository: str, path: str, accept: str = JSON) -> Any:
    """What the code scanning API answers for `path`."""
    return answer(urllib.request.Request(
        f"https://api.github.com/repos/{repository}/code-scanning/{path}",
        headers={"Authorization": f"Bearer {token}", "Accept": accept,
                 "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "lunarlight-codeql"}))


def fetch(token: str, repository: str, ref: str) -> list[dict]:
    alerts, page = [], 1
    while True:
        query = urllib.parse.urlencode({"ref": ref, "state": "open", "tool_name": "CodeQL",
                                        "per_page": 100, "page": page})
        batch = ask(token, repository, f"alerts?{query}")
        alerts += batch
        if len(batch) < 100:
            return alerts
        page += 1


def analyses(token: str, repository: str, ref: str, commit: str) -> list[dict]:
    """CodeQL's analyses of `commit` on `ref` that ended without an error."""
    for page in range(1, PAGES + 1):
        query = urllib.parse.urlencode({"ref": ref, "tool_name": "CodeQL", "per_page": 100, "page": page})
        batch = ask(token, repository, f"analyses?{query}")
        found = [each for each in batch if each["commit_sha"] == commit and not each.get("error")]
        # The analyses of a commit are made together, and may still lie on
        # two pages. The part of them on the next is not read, and an alert
        # it holds then counts as opened since.
        if found or len(batch) < 100:
            return found
    return []


def numbers(sarif: dict) -> set[int]:
    """The numbers of the alerts an analysis holds, which GitHub writes into
    the SARIF it answers."""
    held = (result.get("properties", {}).get("github/alertNumber")
            for run in sarif.get("runs", []) for result in run.get("results", []))
    return {number for number in held if number is not None}


def asked(sarif: dict) -> set[str]:
    """The queries an analysis asked, by id. CodeQL lists the rules of each
    pack of queries it ran as an extension of the tool."""
    return {rule["id"] for run in sarif.get("runs", [])
            for part in [run.get("tool", {}).get("driver", {}), *run.get("tool", {}).get("extensions", [])]
            for rule in part.get("rules") or []}


def touched(base: str) -> set[str]:
    """The files that differ between `base` and the commit checked out, a
    file renamed by both its names."""
    listed = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", base, "HEAD"], cwd=ROOT,
                            capture_output=True, text=True, check=True).stdout
    return {path for path in listed.split("\0") if path}


def answered(alerts: list[dict], files: set[str], queries: set[str]) -> list[dict]:
    """The alerts a change answers for: those in one of the `files` it
    touches, and those of a query that is not known to be new, the base
    having been asked `queries`."""
    languages = {query.split("/")[0] for query in queries}
    return [alert for alert in alerts
            if alert["most_recent_instance"]["location"]["path"] in files
            or alert["rule"]["id"] in queries or alert["rule"]["id"].split("/")[0] not in languages]


def opened(alerts: list[dict], before: set[int]) -> list[dict]:
    """The alerts a push fails for: those it could have known of, and that
    were not open `before` it."""
    return [alert for alert in alerts
            if alert["rule"]["id"] not in DEFAULT_BRANCH_ALONE and alert["number"] not in before]


def tell(alerts: list[dict]) -> None:
    """Names the alerts a change does not answer for, in the log and the summary."""
    if not alerts:
        return
    lines = [f"- {alert['rule']['id']} in `{alert['most_recent_instance']['location']['path']}`: {alert['html_url']}"
             for alert in alerts]
    text = "\n".join(["Open here, and not brought by this change. The weekly run fails for them:", "", *lines, ""])
    print(text)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as file:
            file.write(f"### CodeQL\n\n{text}\n")


def report(alerts: list[dict]) -> list[str]:
    return [f"::error file={alert['most_recent_instance']['location']['path']},"
            f"line={alert['most_recent_instance']['location'].get('start_line', 1)}::"
            f"{alert['rule']['id']}: {alert['most_recent_instance']['message']['text'].splitlines()[0]} "
            f"({alert['html_url']})" for alert in alerts]


def answers_for(found: list, ask_as: tuple[str, str], event: str, ref: str) -> list:
    """Those of `found` a push or a pull request fails for: in a file it
    touches or of a query its base was asked, and on a push opened by it."""
    pushed, base = event == "push", os.environ.get("BASE")
    held = opened(found, set()) if pushed else found
    # The analyses are read only where they could answer for an alert.
    if not base or not held:
        return held
    before, queries = set(), set()
    for analysis in analyses(*ask_as, ref if pushed else os.environ.get("BASE_REF", ""), base):
        sarif = ask(*ask_as, f"analyses/{analysis['id']}", SARIF)
        before |= numbers(sarif)
        queries |= asked(sarif)
    return answered(opened(held, before) if pushed else held, touched(base), queries)


def main() -> int:
    token, repository, ref = (os.environ.get(name) for name in ("GH_TOKEN", "GITHUB_REPOSITORY", "REF"))
    if not token or not repository or not ref:
        print("codeql.py: it needs GH_TOKEN, GITHUB_REPOSITORY and REF", file=sys.stderr)
        return 2
    every = fetch(token, repository, ref)
    found = shipped(every, ignored(CONFIG.read_text()))
    held = found
    event = os.environ.get("EVENT")
    if event in ("push", "pull_request"):
        held = answers_for(found, (token, repository), event, ref)
        tell([alert for alert in found if alert not in held])
    for line in report(held):
        print(line)
    print(f"codeql: {len(found)} open alerts in shipped code on {ref}, of {len(every)} open, "
          f"and this run fails for {len(held)}")
    return 1 if held else 0


if __name__ == "__main__":
    sys.exit(main())
