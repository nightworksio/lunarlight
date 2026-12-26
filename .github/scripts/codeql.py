"""Fails while CodeQL holds an open alert in shipped code on this run's ref:
python3 .github/scripts/codeql.py   (codeql.yml's alerts job runs it)

Shipped code is what .github/codeql/codeql-config.yml does not leave out.
CodeQL reads none of what it leaves out, and an alert found there before it
was left out is passed over here too, by the same paths. It needs GH_TOKEN
with `security-events: read`, GITHUB_REPOSITORY and REF, the ref the alerts
were found on (refs/heads/main, or refs/pull/<n>/merge)."""
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
CONFIG = ROOT / ".github/codeql/codeql-config.yml"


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


def answer(request: urllib.request.Request, pause: float = 5) -> list[dict]:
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


def fetch(token: str, repository: str, ref: str) -> list[dict]:
    alerts, page = [], 1
    while True:
        query = urllib.parse.urlencode({"ref": ref, "state": "open", "tool_name": "CodeQL",
                                        "per_page": 100, "page": page})
        request = urllib.request.Request(
            f"https://api.github.com/repos/{repository}/code-scanning/alerts?{query}",
            headers={"Authorization": f"Bearer {token}", "Accept": "application/vnd.github+json",
                     "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "lunarlight-codeql"})
        batch = answer(request)
        alerts += batch
        if len(batch) < 100:
            return alerts
        page += 1


def report(alerts: list[dict]) -> list[str]:
    return [f"::error file={alert['most_recent_instance']['location']['path']},"
            f"line={alert['most_recent_instance']['location'].get('start_line', 1)}::"
            f"{alert['rule']['id']}: {alert['most_recent_instance']['message']['text'].splitlines()[0]} "
            f"({alert['html_url']})" for alert in alerts]


def main() -> int:
    token, repository, ref = (os.environ.get(name) for name in ("GH_TOKEN", "GITHUB_REPOSITORY", "REF"))
    if not token or not repository or not ref:
        print("codeql.py: it needs GH_TOKEN, GITHUB_REPOSITORY and REF", file=sys.stderr)
        return 2
    every = fetch(token, repository, ref)
    found = shipped(every, ignored(CONFIG.read_text()))
    for line in report(found):
        print(line)
    print(f"codeql: {len(found)} open alerts in shipped code on {ref}, of {len(every)} open")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
