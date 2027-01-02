"""What the release train's tests share: a history made for each test,
kit-train.py run over it, and an API answered from JSON. The tests are
test_kit_train.py (fill, pick, version, changelogs and collect),
test_kit_train_release.py (propose and tag) and
test_kit_train_workflows.py (kit-train.yml and those that call it)."""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SCRIPT = HERE / "kit-train.py"
REPOSITORY = "acme/app"
# The history is the test's own, so the person running it is not asked for
# what their git configuration asks of a commit.
ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
# `gh api`, answered from FAKE_ANSWERS by `<method> <path>`, each call and
# the body it sent kept in FAKE_LOG. An answer of {"missing": true} is the
# API's 404.
FAKE = """import json, os, sys
arguments = sys.argv[1:]
method, path = arguments[arguments.index("--method") + 1], arguments[-1] if "--input" not in arguments else arguments[-3]
body = json.loads(sys.stdin.read()) if "--input" in arguments else None
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write(json.dumps({"method": method, "path": path, "body": body, "token": os.environ.get("GH_TOKEN", "")}) + "\\n")
answers = json.loads(os.environ["FAKE_ANSWERS"])
answer = answers.get(f"{method} {path}", answers.get(f"{method} *"))
if isinstance(answer, dict) and answer.get("missing"):
    print("gh: Not Found (HTTP 404)", file=sys.stderr)
    sys.exit(1)
if answer is None:
    print(f"no answer for {method} {path}", file=sys.stderr)
    sys.exit(3)
print(json.dumps(answer))
"""
CLIFF = shutil.which("git-cliff")


def sha(number: int) -> str:
    return f"{number:040x}"


class Train(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.git("init", "-q", "-b", "main")
        (self.root / "fake.py").write_text(FAKE)
        self.log = self.root / "log"
        self.log.touch()

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.repo, capture_output=True, text=True, check=True,
                              env={**os.environ, **ISOLATED}).stdout.strip()

    def commit(self, subject: str, path: str = "a.txt") -> str:
        file = self.repo / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(file.read_text() + subject + "\n" if file.exists() else subject + "\n")
        self.git("add", "--all")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", subject)
        return self.git("rev-parse", "HEAD")

    def train(self, command: str, answers: dict | None = None, **env: str) -> subprocess.CompletedProcess:
        environment = {**os.environ, **ISOLATED, "GITHUB_REPOSITORY": REPOSITORY,
                       "TRAIN_API": f"{sys.executable} {self.root / 'fake.py'}",
                       "FAKE_ANSWERS": json.dumps(answers or {}), "FAKE_LOG": str(self.log),
                       "GITHUB_OUTPUT": str(self.root / "outputs"), "KIT": str(ROOT), **env}
        for name in ["GH_TOKEN", "SHA", "VERSION", "TAG", "REF_NAME", "DRY_RUN", "APP_SLUG"]:
            if name not in env:
                environment.pop(name, None)
        return subprocess.run([sys.executable, str(SCRIPT), command], cwd=env.get("CWD", self.repo),
                              capture_output=True, text=True, check=False, env=environment)


def nights(runs: dict[str, tuple[str, str]]) -> dict:
    """The scheduled runs of a workflow, a commit to its status and conclusion."""
    return {"workflow_runs": [{"id": 100 - at, "head_sha": commit, "status": status, "conclusion": conclusion}
                              for at, (commit, (status, conclusion)) in enumerate(runs.items())]}


def swept(name: str, runs: dict, by_hand: dict | None = None) -> dict:
    """A sweep's runs on main as the API lists them: `runs` on a schedule
    and `by_hand` started by hand, each a commit to its status and
    conclusion."""
    path = f"GET repos/{REPOSITORY}/actions/workflows/{name}/runs?event={{}}&branch=main&per_page=100"
    found = {path.format("schedule"): nights(runs), path.format("workflow_dispatch"): nights(by_hand or {})}
    for item in found[path.format("workflow_dispatch")]["workflow_runs"]:
        item["id"] += 1000
    return found


def pushes(runs: dict[str, str]) -> dict:
    """The push runs of a commit, a workflow file to its conclusion."""
    return {"workflow_runs": [{"id": at, "path": f".github/workflows/{name}", "status": "completed",
                               "conclusion": conclusion} for at, (name, conclusion) in enumerate(runs.items())]}


def outputs(root: pathlib.Path) -> dict[str, str]:
    """What a step wrote to GITHUB_OUTPUT in the test's directory `root`."""
    path = root / "outputs"
    if not path.exists():
        return {}
    read: dict[str, str] = {}
    for line in path.read_text().splitlines():
        key, value = line.split("=", 1)
        read[key] = value
    return read


def api_calls(log: pathlib.Path) -> list[dict]:
    """Each call the fake API was asked, with the body it was sent."""
    return [json.loads(line) for line in log.read_text().splitlines()]


def workflow(name: str) -> str:
    return (ROOT / ".github/workflows" / name).read_text()


def job(text: str, name: str) -> str:
    found = re.search(rf"(?ms)^  {name}:\n(.*?)(?=^  [a-z-]+:\n|\Z)", text.split("\njobs:\n", 1)[1])
    assert found, name
    return found.group(1)
