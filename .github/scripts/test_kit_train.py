"""kit-train.py, the release train's steps, over histories made for the test,
git-cliff as .github/tools.json pins it, and an API answered from JSON:
python3 -m unittest discover .github/scripts"""
import base64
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
    log.write(json.dumps({"method": method, "path": path, "body": body}) + "\\n")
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

    def outputs(self) -> dict[str, str]:
        path = self.root / "outputs"
        return dict(line.split("=", 1) for line in path.read_text().splitlines()) if path.exists() else {}

    def calls(self) -> list[dict]:
        return [json.loads(line) for line in self.log.read_text().splitlines()]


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


class Pick(Train):
    def setUp(self):
        super().setUp()
        self.a, self.b, self.c = (self.commit(f"fix: {name}") for name in "abc")

    def night(self, name: str, runs: dict, by_hand: dict | None = None) -> dict:
        return swept(name, runs, by_hand)

    def push(self, commit: str, runs: dict[str, str]) -> dict:
        return {f"GET repos/{REPOSITORY}/actions/runs?head_sha={commit}&event=push&per_page=100": pushes(runs)}

    def test_the_newest_commit_every_night_and_push_passed_is_taken_and_checked_out(self):
        done = ("completed", "success")
        answers = {**self.night("ci.yml", {self.c: ("completed", "failure"), self.b: done, self.a: done}),
                   **self.night("fuzz.yml", {self.c: done, self.b: done}),
                   **self.push(self.b, {"ci.yml": "success", "php.yml": "skipped"})}
        run = self.train("pick", answers, SWEEPS="ci.yml fuzz.yml")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.outputs(), {"sha": self.b})
        self.assertEqual(self.git("rev-parse", "HEAD"), self.b)
        self.assertIn(f"{self.c[:12]} is not green: its night of ci.yml ended failure", run.stdout)

    def test_a_night_still_running_or_missing_is_not_green(self):
        answers = {**self.night("ci.yml", {self.c: ("in_progress", None)})}
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 1)
        self.assertIn("its night of ci.yml ended in_progress", run.stdout)
        self.assertIn(f"{self.b[:12]} is not green: no night of ci.yml ran it", run.stdout)
        self.assertIn("no commit of the newest 3 on main passed every gate, so no train leaves", run.stdout)

    def test_every_push_run_must_have_passed_and_one_must_have_run(self):
        for runs, said in [({"ci.yml": "success", "php.yml": "failure"}, "its push run of php.yml ended failure"),
                           ({}, "no push ran it")]:
            with self.subTest(runs=runs):
                run = self.train("pick", self.push(self.c, runs), SWEEPS="none", SHA=self.c)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)

    def test_the_newest_push_run_of_a_workflow_answers_for_it(self):
        answer = {"workflow_runs": [
            {"id": 1, "path": ".github/workflows/ci.yml", "status": "completed", "conclusion": "failure"},
            {"id": 2, "path": ".github/workflows/ci.yml", "status": "completed", "conclusion": "success"}]}
        run = self.train("pick", {f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.c}&event=push&per_page=100":
                                  answer}, SWEEPS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(self.outputs(), {"sha": self.c})

    def test_the_push_runs_named_must_each_have_passed(self):
        run = self.train("pick", self.push(self.c, {"ci.yml": "success"}), SWEEPS="none", PUSH_RUNS="ci.yml php.yml")
        self.assertEqual(run.returncode, 1)
        self.assertIn("no push run of php.yml", run.stdout)

    def test_with_no_gate_the_head_is_taken(self):
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(self.outputs(), {"sha": self.c})
        self.assertEqual(self.calls(), [])

    def test_the_sweeps_by_default_are_the_workflows_with_a_schedule(self):
        workflows = self.repo / ".github/workflows"
        workflows.mkdir(parents=True)
        (workflows / "nightly.yml").write_text("on:\n  schedule:\n    - cron: '0 3 * * *'\n")
        (workflows / "pushed.yml").write_text("on:\n  push:\n")
        run = self.train("pick", self.night("nightly.yml", {self.c: ("completed", "success")}), PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual([call["path"] for call in self.calls()],
                         [f"repos/{REPOSITORY}/actions/workflows/nightly.yml/runs?event={event}&branch=main"
                          "&per_page=100" for event in ["schedule", "workflow_dispatch"]])

    def test_a_sweep_started_by_hand_answers_for_its_commit_as_a_night_does(self):
        done = ("completed", "success")
        answers = self.night("ci.yml", {self.b: done}, by_hand={self.c: done})
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(self.outputs(), {"sha": self.c})
        answers = self.night("ci.yml", {self.c: done}, by_hand={self.c: ("completed", "failure")})
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none", SHA=self.c)
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("its night of ci.yml ended failure", run.stdout)

    def test_a_commit_asked_for_must_be_on_the_branch_and_green(self):
        self.git("checkout", "-q", "-b", "side", self.a)
        side = self.commit("fix: side", "b.txt")
        self.git("checkout", "-q", "main")
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", SHA=side)
        self.assertEqual(run.returncode, 1)
        self.assertIn(f"{side} is not on main", run.stdout)
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", SHA=self.a)
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(self.outputs(), {"sha": self.a})
        self.assertEqual(self.train("pick", {}, SWEEPS="none", SHA="--all").returncode, 1)

    def test_a_train_leaves_from_the_default_branch_alone_unless_it_is_a_dry_run(self):
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", REF_NAME="feature")
        self.assertEqual(run.returncode, 1)
        self.assertIn("a train leaves from main, and this run is on feature", run.stdout)
        self.assertEqual(self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", REF_NAME="feature",
                                    DRY_RUN="true").returncode, 0)

    def shards(self, name: str, runs: list[tuple[str, str, str, str]]) -> dict:
        """A sharded sweep's runs, each its event, its name, its commit and
        its conclusion, the newest first."""
        found = {}
        for event in ["schedule", "workflow_dispatch"]:
            found[f"GET repos/{REPOSITORY}/actions/workflows/{name}/runs?event={event}&branch=main&per_page=100"] = {
                "workflow_runs": [{"id": 100 - at, "display_title": title, "head_sha": commit, "status": "completed",
                                   "conclusion": conclusion}
                                  for at, (kind, title, commit, conclusion) in enumerate(runs) if kind == event]}
        return found

    def test_a_sharded_sweep_is_green_where_the_newest_run_of_every_shard_passed(self):
        runs = [("workflow_dispatch", "whole, day 2", self.c, "success"),
                ("workflow_dispatch", "whole, day 1", self.c, "success"),
                ("schedule", "whole, day 0", self.c, "success"),
                ("schedule", "whole, day 1", self.c, "failure"),
                ("schedule", "whole, day 2", self.b, "success")]
        run = self.train("pick", self.shards("whole.yml", runs), SWEEPS="whole.yml[day=0..2]", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.outputs(), {"sha": self.c})

    def test_a_sharded_sweep_with_a_shard_missing_or_red_is_not_green(self):
        runs = [("schedule", "whole, day 1", self.c, "failure"),
                ("workflow_dispatch", "whole, day 1", self.c, "success"),
                ("schedule", "whole, day 0", self.c, "success"),
                ("schedule", "whole", self.c, "success"),
                ("schedule", "whole, day 12", self.c, "success")]
        answers = {**self.shards("whole.yml", runs), **self.night("ci.yml", {})}
        run = self.train("pick", answers, SWEEPS="ci.yml whole.yml[day=0,1,2]",
                         PUSH_RUNS="none", SHA=self.c)
        self.assertEqual(run.returncode, 1)
        self.assertIn("no night of ci.yml ran it", run.stdout)
        self.assertIn("its night of whole.yml[day=1] ended failure", run.stdout)
        self.assertIn("no night of whole.yml[day=2] ran it", run.stdout)
        self.assertNotIn("whole.yml[day=0]", run.stdout)

    def test_a_sharded_sweep_that_names_no_shards_is_refused(self):
        for given in ["whole.yml[day=]", "whole.yml[day=6..0]", "whole.yml[day=a..b]", "whole.yml[=1]",
                      "whole.yml[day=1;2]"]:
            with self.subTest(sweeps=given):
                run = self.train("pick", {}, SWEEPS=given, PUSH_RUNS="none")
                self.assertEqual(run.returncode, 1)
                self.assertEqual(self.calls(), [])

    def test_a_dry_run_with_sweeps_running_on_the_head_ends_well_and_says_what_it_waits_for(self):
        summary = self.root / "summary"
        answers = self.night("ci.yml", {})
        waiting = {"WAITING": "2", "FILLED": "whole.yml[day=1]", "FILL_SHA": self.c}
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none", DRY_RUN="true",
                         GITHUB_STEP_SUMMARY=str(summary), **waiting)
        self.assertEqual(run.returncode, 0, run.stdout)
        said = f"filled: whole.yml[day=1]; waiting for 2 runs on {self.c}"
        self.assertIn(f"no commit of the newest 3 on main is green yet; {said}", run.stdout)
        self.assertIn(said, summary.read_text())
        self.assertEqual(self.outputs(), {"sha": ""})
        self.assertEqual(self.git("rev-parse", "HEAD"), self.c)

    def test_a_run_with_no_green_commit_fails_unless_it_is_a_dry_run_that_waits(self):
        answers = self.night("ci.yml", {})
        for env in [{"WAITING": "2"}, {"WAITING": "0", "DRY_RUN": "true"}, {"DRY_RUN": "true"}]:
            with self.subTest(env=env):
                run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none", **env)
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn("passed every gate, so no train leaves", run.stdout)

    def test_a_gate_that_names_no_workflow_file_is_refused(self):
        run = self.train("pick", {}, SWEEPS="ci", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 1)
        self.assertIn("ci is no workflow's file", run.stdout)


class Fill(Train):
    HEAD, OLD = sha(11), sha(12)

    def answers(self, **more) -> dict:
        done = ("completed", "success")
        return {f"GET repos/{REPOSITORY}/branches/main": {"commit": {"sha": self.HEAD}},
                f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.HEAD}&event=push&per_page=100":
                    pushes({"ci.yml": "success"}),
                **swept("ci.yml", {self.OLD: done}),
                **swept("fuzz.yml", {self.HEAD: ("completed", "failure")}),
                **swept("whole.yml", {}),
                f"POST repos/{REPOSITORY}/actions/workflows/ci.yml/dispatches": {},
                f"POST repos/{REPOSITORY}/actions/workflows/whole.yml/dispatches": {}, **more}

    def whole(self, runs: list[tuple[str, str, str]]) -> dict:
        """whole's runs, each its event, its name and its conclusion, all on
        the head, the newest first."""
        found = {}
        for event in ["schedule", "workflow_dispatch"]:
            found[f"GET repos/{REPOSITORY}/actions/workflows/whole.yml/runs?event={event}&branch=main&per_page=100"] = {
                "workflow_runs": [{"id": 100 - at, "display_title": title, "head_sha": self.HEAD,
                                   "status": "completed" if conclusion else "in_progress", "conclusion": conclusion}
                                  for at, (kind, title, conclusion) in enumerate(runs) if kind == event]}
        return found

    def dispatched(self) -> list[tuple[str, dict]]:
        return [(call["path"].split("/")[-2], call["body"]) for call in self.calls() if call["method"] == "POST"]

    def test_the_head_is_given_exactly_the_sweeps_and_shares_it_lacks(self):
        runs = [("schedule", "whole, day 3", "success"), ("workflow_dispatch", "whole, day 1", "failure"),
                ("workflow_dispatch", "whole, day 0", None), ("workflow_dispatch", "whole, day 2", "cancelled")]
        run = self.train("fill", self.answers(**self.whole(runs)), SWEEPS="ci.yml fuzz.yml whole.yml[day=0..4]")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.dispatched(), [
            ("ci.yml", {"ref": "main"}),
            ("whole.yml", {"ref": "main", "inputs": {"day": "2"}}),
            ("whole.yml", {"ref": "main", "inputs": {"day": "4"}})])
        self.assertEqual(self.outputs(), {"sha": self.HEAD, "filled": "3",
                                          "started": "ci.yml whole.yml[day=2] whole.yml[day=4]", "waiting": "4"})

    def test_a_head_whose_push_runs_did_not_pass_is_given_nothing(self):
        answers = self.answers(**{f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.HEAD}&event=push&per_page=100":
                                  pushes({"ci.yml": "failure"})})
        run = self.train("fill", answers, SWEEPS="ci.yml")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("is not green on push, so no sweep is started on it", run.stdout)
        self.assertEqual(self.dispatched(), [])
        self.assertEqual(self.outputs(), {"sha": self.HEAD, "filled": "0", "started": "", "waiting": "0"})

    def test_a_head_every_sweep_ran_on_is_given_nothing(self):
        answers = self.answers(**swept("ci.yml", {}, by_hand={self.HEAD: ("in_progress", None)}))
        run = self.train("fill", answers, SWEEPS="ci.yml fuzz.yml", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("no sweep is missing on", run.stdout)
        self.assertEqual(self.dispatched(), [])
        self.assertEqual(self.outputs()["waiting"], "1")

    def test_the_sweeps_by_default_are_the_head_s_scheduled_workflows(self):
        listing = f"GET repos/{REPOSITORY}/contents/.github/workflows?ref={self.HEAD}"
        nightly = base64.b64encode(b"on:\n  schedule:\n    - cron: '0 3 * * *'\n").decode()
        answers = self.answers(**{listing: [{"name": "nightly.yml", "type": "file"}],
                                  f"GET repos/{REPOSITORY}/contents/.github/workflows/nightly.yml?ref={self.HEAD}":
                                      {"content": nightly},
                                  **swept("nightly.yml", {}),
                                  f"POST repos/{REPOSITORY}/actions/workflows/nightly.yml/dispatches": {}})
        run = self.train("fill", answers, PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.dispatched(), [("nightly.yml", {"ref": "main"})])


@unittest.skipIf(CLIFF is None, "git-cliff, which install-tool.sh installs, works out the version")
class Version(Train):
    def version(self, **env: str) -> tuple[subprocess.CompletedProcess, dict[str, str]]:
        run = self.train("version", **env)
        return run, self.outputs()

    def test_the_first_release_is_the_first_version(self):
        self.commit("feat: a start")
        run, found = self.version()
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(found, {"version": "0.1.0", "tag": "v0.1.0", "last": ""})

    def test_below_one_a_breaking_change_bumps_the_minor_and_anything_else_the_patch(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        for subject, wanted in [("fix(a): a slip", "0.1.1"), ("feat(a): more", "0.1.1"),
                                ("feat(a)!: another shape", "0.2.0")]:
            with self.subTest(subject=subject):
                self.commit(subject)
                (self.root / "outputs").unlink(missing_ok=True)
                run, found = self.version()
                self.assertEqual(run.returncode, 0, run.stdout)
                self.assertEqual(found, {"version": wanted, "tag": f"v{wanted}", "last": "v0.1.0"})

    def test_semver_bumps_the_minor_for_a_feature_and_the_major_for_a_breaking_change(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("feat(a): more")
        self.assertEqual(self.version(VERSION_RULE="semver")[1]["version"], "0.2.0")
        self.commit("fix(a)!: another shape")
        (self.root / "outputs").unlink()
        self.assertEqual(self.version(VERSION_RULE="semver")[1]["version"], "1.0.0")

    def test_a_version_below_the_first_after_tags_made_by_hand_is_the_first(self):
        self.commit("feat: a start")
        self.git("tag", "v0.0.2")
        self.commit("fix(a)!: another shape")
        run, found = self.version()
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(found, {"version": "0.1.0", "tag": "v0.1.0", "last": "v0.0.2"})
        self.assertIn("before the first version, 0.1.0", run.stdout)
        (self.root / "outputs").unlink()
        self.assertEqual(self.version(VERSION="0.0.3")[1]["version"], "0.0.3", "a version asked for is taken")

    def test_another_tag_is_no_release(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("fix(a): a slip")
        self.git("tag", "check-v0.9.0")
        self.commit("fix(a): another")
        self.git("tag", "v0.1.0-rc.1")
        self.assertEqual(self.version()[1], {"version": "0.1.1", "tag": "v0.1.1", "last": "v0.1.0"})

    def test_a_prefix_of_its_own_names_the_tags(self):
        self.commit("feat: a start")
        self.git("tag", "release-0.3.0")
        self.commit("fix: a slip")
        self.assertEqual(self.version(TAG_PREFIX="release-")[1],
                         {"version": "0.3.1", "tag": "release-0.3.1", "last": "release-0.3.0"})

    def test_nothing_git_cliff_keeps_since_the_last_tag_is_nothing_to_release(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("test(a): one more case")
        self.commit("ci: a faster job")
        run, found = self.version()
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(found, {"version": "", "tag": "", "last": "v0.1.0"})
        self.assertIn("nothing git-cliff keeps has landed since v0.1.0", run.stdout)

    def test_a_version_asked_for_is_taken_where_it_comes_after_the_last(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("test(a): one more case")
        self.assertEqual(self.version(VERSION="v0.3.0")[1]["version"], "0.3.0")
        for asked, said in [("0.1.0", "0.1.0 is not after v0.1.0"), ("0.3", "0.3 is no version X.Y.Z"),
                            ("01.2.3", "01.2.3 is no version X.Y.Z")]:
            with self.subTest(asked=asked):
                run, _ = self.version(VERSION=asked)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)

    def test_the_configuration_is_the_project_s_own_named_from_its_directory(self):
        project = self.repo / "app"
        project.mkdir()
        self.commit("feat: a start", "app/a.txt")
        self.git("tag", "v0.1.0")
        self.commit("feat(a): more", "app/a.txt")
        rules = '[git]\nconventional_commits = true\n\n[bump]\nfeatures_always_bump_minor = false\n'
        (project / "cliff.toml").write_text(rules)
        (project / "other.toml").write_text(rules)
        for config in ["", "other.toml"]:
            with self.subTest(config=config):
                (self.root / "outputs").unlink(missing_ok=True)
                run = self.train("version", CWD=str(project), VERSION_RULE="cliff", CLIFF_CONFIG=config)
                self.assertEqual(run.returncode, 0, run.stdout)
                self.assertEqual(self.outputs()["version"], "0.1.1")
        (project / "cliff.toml").unlink()
        (self.root / "outputs").unlink()
        self.assertEqual(self.train("version", CWD=str(project), VERSION_RULE="cliff").returncode, 0)
        self.assertEqual(self.outputs()["version"], "0.2.0", "git-cliff's own rule, by the kit's configuration")

    def test_an_unknown_rule_a_bad_first_version_or_a_missing_configuration_is_refused(self):
        self.commit("feat: a start")
        for env, said in [({"VERSION_RULE": "calver"}, "calver is no version rule"),
                          ({"FIRST_VERSION": "1"}, "1 is no first version"),
                          ({"CLIFF_CONFIG": "nowhere.toml"}, "there is no git-cliff configuration nowhere.toml")]:
            with self.subTest(env=env):
                run, _ = self.version(**env)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)


@unittest.skipIf(CLIFF is None, "git-cliff, which install-tool.sh installs, writes each CHANGELOG")
class Changelogs(Train):
    def setUp(self):
        super().setUp()
        self.commit("feat(one): the first", "crates/one/src.rs")
        self.commit("fix(two): the second", "crates/two/src.rs")
        self.commit("fix(tool): the third", "crates/tool/src.rs")

    def changelogs(self, **env: str) -> subprocess.CompletedProcess:
        return self.train("changelogs", PLAN=str(self.root / "plan"), **env)

    def test_each_directory_s_changelog_holds_the_commits_that_touched_it(self):
        run = self.changelogs(TAG="v0.1.0", CHANGELOGS="crates/*\n!crates/tool")
        self.assertEqual(run.returncode, 0, run.stdout)
        one = (self.repo / "crates/one/CHANGELOG.md").read_text()
        two = (self.repo / "crates/two/CHANGELOG.md").read_text()
        self.assertIn("## [0.1.0]", one)
        self.assertIn("The first", one)
        self.assertNotIn("The second", one)
        self.assertIn("The second", two)
        self.assertFalse((self.repo / "crates/tool/CHANGELOG.md").exists())
        self.assertIn("Keep a Changelog", one)
        self.assertNotIn("\n\n\n", one)
        self.assertTrue(one.endswith("The first\n"))
        self.assertRegex(one, r"\.\n\n## \[0\.1\.0\] - ")

    def test_the_release_notes_are_the_release_s_commits_without_the_header(self):
        self.git("tag", "v0.1.0")
        self.commit("feat(two)!: another shape", "crates/two/src.rs")
        run = self.changelogs(TAG="v0.2.0", CHANGELOGS="crates/*")
        self.assertEqual(run.returncode, 0, run.stdout)
        notes = (self.root / "plan/notes.md").read_text()
        self.assertTrue(notes.startswith("## [0.2.0] - "), notes)
        self.assertIn("Another shape", notes)
        self.assertNotIn("The first", notes)
        self.assertNotIn("# Changelog", notes)
        two = (self.repo / "crates/two/CHANGELOG.md").read_text()
        self.assertLess(two.index("## [0.2.0]"), two.index("## [0.1.0]"))
        self.assertNotIn("## [0.2.0]", (self.repo / "crates/one/CHANGELOG.md").read_text())

    def test_the_whole_repository_s_is_written_at_its_top(self):
        run = self.changelogs(TAG="v0.1.0")
        self.assertEqual(run.returncode, 0, run.stdout)
        text = (self.repo / "CHANGELOG.md").read_text()
        for said in ["The first", "The second", "The third"]:
            self.assertIn(said, text)

    def test_a_directory_outside_the_project_or_none_at_all_is_refused(self):
        for lines, said in [("../elsewhere", "is not below the project"), ("nothing/*", "names no directory")]:
            with self.subTest(lines=lines):
                run = self.changelogs(TAG="v0.1.0", CHANGELOGS=lines)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)
        self.assertIn("is no tag of the train's", self.changelogs(TAG="0.1.0").stdout)

    def test_a_plan_with_no_directory_is_refused_and_nothing_is_written_in_the_checkout(self):
        run = self.train("changelogs", TAG="v0.1.0", PLAN="")
        self.assertEqual(run.returncode, 1)
        self.assertIn("PLAN names no directory", run.stdout)
        self.assertEqual(self.git("status", "--porcelain"), "")


class Collect(Train):
    def test_the_files_written_and_deleted_the_message_and_the_notes_are_kept(self):
        self.commit("feat(one): the first", "one/a.txt")
        self.commit("fix: gone soon", "gone.txt")
        gated = self.git("rev-parse", "HEAD")
        (self.repo / "one/CHANGELOG.md").write_text("changes\n")
        (self.repo / "one/a.txt").write_text("0.1.0\n")
        (self.repo / "gone.txt").unlink()
        plan = self.root / "plan"
        run = self.train("collect", PLAN=str(plan), TAG="v0.1.0", GATED=gated)
        self.assertEqual(run.returncode, 0, run.stdout)
        kept = json.loads((plan / "plan.json").read_text())
        self.assertEqual(kept, {"tag": "v0.1.0", "sha": gated, "written": ["one/CHANGELOG.md", "one/a.txt"],
                                "deleted": ["gone.txt"]})
        self.assertEqual((plan / "files/one/a.txt").read_text(), "0.1.0\n")
        message = (plan / "message").read_text()
        self.assertTrue(message.startswith("chore(release): v0.1.0\n\n"))
        self.assertTrue(message.endswith(f"\nTrain-Gated: {gated}\nTrain-Writes: one/CHANGELOG.md\n"
                                         "Train-Writes: one/a.txt\nTrain-Writes: gone.txt\n"))
        self.assertEqual(self.outputs(), {"files": "3"})

    def test_a_release_that_would_change_github_s_directory_is_refused(self):
        gated = self.commit("feat: a start")
        (self.repo / ".github").mkdir()
        (self.repo / ".github/new.yml").write_text("on: push\n")
        run = self.train("collect", PLAN=str(self.root / "plan"), TAG="v0.1.0", GATED=gated)
        self.assertEqual(run.returncode, 1)
        self.assertIn("the release would change .github/new.yml, under .github/", run.stdout)

    def test_a_release_that_changes_nothing_is_refused(self):
        gated = self.commit("feat: a start")
        run = self.train("collect", PLAN=str(self.root / "plan"), TAG="v0.1.0", GATED=gated)
        self.assertEqual(run.returncode, 1)
        self.assertIn("the release changes no file", run.stdout)


class Propose(Train):
    GATED = sha(7)

    def setUp(self):
        super().setUp()
        self.plan = self.root / "plan"
        (self.plan / "files/crates/one").mkdir(parents=True)
        (self.plan / "files/crates/one/CHANGELOG.md").write_text("## [0.2.0]\n")
        (self.plan / "plan.json").write_text(json.dumps({"tag": "v0.2.0", "sha": self.GATED,
                                                         "written": ["crates/one/CHANGELOG.md"],
                                                         "deleted": ["old.txt"]}))
        (self.plan / "message").write_text(f"chore(release): v0.2.0\n\nEvery package.\n\nTrain-Gated: {self.GATED}\n")
        (self.plan / "notes.md").write_text("### Added\n\n- **one:** More\n")

    def answers(self, branch: bool = False, pull: bool = False, **more) -> dict:
        return {f"GET repos/{REPOSITORY}/git/matching-refs/heads/release":
                [{"ref": "refs/heads/release"}] if branch else [{"ref": "refs/heads/release-notes"}],
                f"POST repos/{REPOSITORY}/git/refs": {}, f"PATCH repos/{REPOSITORY}/git/refs/heads/release": {},
                "POST graphql": {"data": {"createCommitOnBranch": {"commit": {"oid": sha(8)}}}},
                f"GET repos/{REPOSITORY}/pulls?head=acme:release&state=open": [{"number": 5}] if pull else [],
                f"POST repos/{REPOSITORY}/pulls": {"number": 6}, f"PATCH repos/{REPOSITORY}/pulls/5": {}, **more}

    def test_the_branch_is_made_at_the_gated_commit_and_the_release_commit_and_pull_request_on_it(self):
        run = self.train("propose", self.answers(), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = self.calls()
        self.assertEqual([(call["method"], call["path"]) for call in calls], [
            ("GET", f"repos/{REPOSITORY}/git/matching-refs/heads/release"),
            ("POST", f"repos/{REPOSITORY}/git/refs"), ("POST", "graphql"),
            ("GET", f"repos/{REPOSITORY}/pulls?head=acme:release&state=open"), ("POST", f"repos/{REPOSITORY}/pulls")])
        self.assertEqual(calls[1]["body"], {"ref": "refs/heads/release", "sha": self.GATED})
        given = calls[2]["body"]["variables"]["input"]
        self.assertEqual(given["expectedHeadOid"], self.GATED)
        self.assertEqual(given["branch"], {"repositoryNameWithOwner": REPOSITORY, "branchName": "release"})
        self.assertEqual(given["message"]["headline"], "chore(release): v0.2.0")
        self.assertTrue(given["message"]["body"].endswith(
            f"Train-Gated: {self.GATED}\nSigned-off-by: github-actions[bot] "
            "<41898282+github-actions[bot]@users.noreply.github.com>\n"))
        self.assertEqual(given["fileChanges"], {
            "additions": [{"path": "crates/one/CHANGELOG.md", "contents": base64.b64encode(b"## [0.2.0]\n").decode()}],
            "deletions": [{"path": "old.txt"}]})
        pull = calls[4]["body"]
        self.assertEqual((pull["title"], pull["head"], pull["base"]), ("chore(release): v0.2.0", "release", "main"))
        self.assertIn("<!-- notes -->\n### Added\n\n- **one:** More\n<!-- /notes -->", pull["body"])
        self.assertIn("close and reopen it to start its checks", pull["body"])
        self.assertEqual(self.outputs(), {"commit": sha(8), "pull": "6"})

    def test_a_branch_and_a_pull_request_there_already_are_brought_up_to_date(self):
        run = self.train("propose", self.answers(branch=True, pull=True), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = self.calls()
        self.assertEqual((calls[1]["method"], calls[1]["body"]), ("PATCH", {"sha": self.GATED, "force": True}))
        self.assertEqual((calls[-1]["method"], calls[-1]["path"]), ("PATCH", f"repos/{REPOSITORY}/pulls/5"))
        self.assertEqual(self.outputs()["pull"], "5")

    def test_an_app_signs_off_as_its_bot_and_its_pull_request_needs_no_reopening(self):
        answers = self.answers(**{"GET users/train-app[bot]": {"id": 99}})
        run = self.train("propose", answers, PLAN=str(self.plan), APP_SLUG="train-app")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = self.calls()
        commit = next(call for call in calls if call["path"] == "graphql")
        self.assertTrue(commit["body"]["variables"]["input"]["message"]["body"].endswith(
            "Signed-off-by: train-app[bot] <99+train-app[bot]@users.noreply.github.com>\n"))
        self.assertNotIn("reopen", calls[-1]["body"]["body"])

    def test_a_commit_the_api_refused_stops_the_train(self):
        run = self.train("propose", self.answers(**{"POST graphql": {"errors": [{"message": "expected head"}]}}),
                         PLAN=str(self.plan))
        self.assertEqual(run.returncode, 1)
        self.assertIn("the release commit was not made", run.stdout)

    def test_the_default_branch_is_never_the_release_branch(self):
        run = self.train("propose", self.answers(), PLAN=str(self.plan), BRANCH="main")
        self.assertEqual(run.returncode, 1)
        self.assertIn("main cannot be the release branch", run.stdout)
        self.assertEqual(self.calls(), [])

    def test_a_path_that_leaves_the_repository_stops_the_train_before_any_call(self):
        for path in ["/etc/passwd", "../outside", "crates/../../outside", "./crates/one", "crates//one", ""]:
            for key in ["written", "deleted"]:
                with self.subTest(path=path, key=key):
                    plan = {"tag": "v0.2.0", "sha": self.GATED, "written": [], "deleted": [], key: [path]}
                    (self.plan / "plan.json").write_text(json.dumps(plan))
                    self.log.write_text("")
                    run = self.train("propose", self.answers(), PLAN=str(self.plan))
                    self.assertEqual(run.returncode, 1)
                    self.assertIn("the plan names", run.stdout)
                    self.assertEqual(self.calls(), [])

    def test_a_copy_linked_out_of_the_plan_stops_the_train(self):
        (self.plan / "files/crates/one/CHANGELOG.md").unlink()
        (self.plan / "files/crates/one/CHANGELOG.md").symlink_to(self.root / "secret")
        (self.root / "secret").write_text("key")
        run = self.train("propose", self.answers(), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 1)
        self.assertIn("leaves its files", run.stdout)
        self.assertEqual(self.calls(), [])

    def test_notes_too_long_for_a_pull_request_are_cut_short(self):
        (self.plan / "notes.md").write_text("x" * 70000)
        run = self.train("propose", self.answers(), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        body = self.calls()[-1]["body"]["body"]
        self.assertLessEqual(len(body), 65536)
        self.assertIn("The notes are cut short here", body)


class Tag(Train):
    GATED, MADE, LANDED, TREE = sha(1), sha(2), sha(3), sha(4)
    MESSAGE = (f"chore(release): v0.2.0\n\nEvery package.\n\nTrain-Gated: {sha(1)}\n"
               "Train-Writes: one/CHANGELOG.md\nTrain-Writes: Cargo.toml\nSigned-off-by: bot <b@b>")

    def event(self, **pull) -> str:
        given = {"number": 5, "merged": True, "merge_commit_sha": self.LANDED,
                 "head": {"ref": "release", "repo": {"full_name": REPOSITORY}}, "base": {"ref": "main"},
                 "body": "Release.\n\n<!-- notes -->\n### Fixed\n\n- A slip\n<!-- /notes -->\n", **pull}
        path = self.root / "event.json"
        path.write_text(json.dumps({"action": "closed", "pull_request": given}))
        return str(path)

    def answers(self, commits: list | None = None, landed: dict | None = None, **more) -> dict:
        return {f"GET repos/{REPOSITORY}/pulls/5/commits?per_page=100": [self.made()] if commits is None else commits,
                f"GET repos/{REPOSITORY}/git/commits/{self.LANDED}": landed or {
                    "tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": self.MESSAGE},
                f"GET repos/{REPOSITORY}/git/matching-refs/tags/v0.2.0": [],
                f"GET repos/{REPOSITORY}/releases/tags/v0.2.0": {"missing": True},
                f"POST repos/{REPOSITORY}/releases": {}, f"POST repos/{REPOSITORY}/git/refs": {},
                f"POST repos/{REPOSITORY}/actions/workflows/release.yml/dispatches": {},
                f"GET repos/{REPOSITORY}/compare/{self.GATED}...{self.MADE}": self.compared(
                    "one/CHANGELOG.md", "Cargo.toml"), **more}

    def compared(self, *paths: str, renamed: dict[str, str] | None = None) -> dict:
        """What GitHub's compare answers of a release commit that changes `paths`."""
        return {"files": [{"filename": path, "status": "modified"} for path in paths]
                + [{"filename": new, "previous_filename": old, "status": "renamed"}
                   for old, new in (renamed or {}).items()]}

    def made(self, **more) -> dict:
        return {"sha": self.MADE, "parents": [{"sha": self.GATED}], "author": {"login": "github-actions[bot]"},
                "committer": {"login": "web-flow"},
                "commit": {"message": self.MESSAGE, "tree": {"sha": self.TREE}, "verification": {"verified": True},
                           "committer": {"name": "GitHub", "email": "noreply@github.com"}},
                **more}

    def train(self, command: str, answers: dict | None = None, **env: str) -> subprocess.CompletedProcess:
        """A tag job held to no gate unless `env` names one."""
        return super().train(command, answers, **{"SWEEPS": "none", "PUSH_RUNS": "none", **env})

    def tag(self, answers: dict, **env: str) -> subprocess.CompletedProcess:
        """The tag job over a pull request merged by a commit of its own,
        as every merge but a fast-forward lands one; rebase unless `env`
        says another."""
        return self.train("tag", answers, GITHUB_EVENT_PATH=self.event(),
                          **{"RELEASE_WORKFLOW": "release.yml", "MERGE": "rebase", **env})

    def test_a_fast_forward_by_default_lands_the_release_commit_itself(self):
        landed = {"sha": self.MADE, "tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}],
                  "message": self.MESSAGE}
        answers = self.answers(**{f"GET repos/{REPOSITORY}/git/commits/{self.MADE}": landed})
        run = self.train("tag", answers, GITHUB_EVENT_PATH=self.event(merge_commit_sha=self.MADE),
                         RELEASE_WORKFLOW="")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        released = next(call for call in self.calls() if call["path"] == f"repos/{REPOSITORY}/releases")
        self.assertEqual(released["body"]["target_commitish"], self.MADE)
        self.assertEqual(self.outputs(), {"tag": "v0.2.0", "sha": self.MADE})

    def test_a_fast_forward_that_landed_another_commit_is_refused(self):
        self.log.write_text("")
        run = self.train("tag", self.answers(), GITHUB_EVENT_PATH=self.event(), RELEASE_WORKFLOW="")
        self.assertEqual(run.returncode, 1)
        self.assertIn("expected to be fast-forwarded, and the merged commit is not the release commit", run.stdout)
        self.assertFalse([call for call in self.calls() if call["method"] == "POST"])

    def test_the_merged_commit_is_released_with_the_notes_and_the_release_workflow_started(self):
        run = self.tag(self.answers(), REGISTRIES="")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = {(call["method"], call["path"]): call["body"] for call in self.calls()}
        self.assertEqual(calls[("POST", f"repos/{REPOSITORY}/releases")], {
            "tag_name": "v0.2.0", "target_commitish": self.LANDED, "name": "v0.2.0",
            "body": "### Fixed\n\n- A slip", "make_latest": "true"})
        self.assertEqual(calls[("POST", f"repos/{REPOSITORY}/actions/workflows/release.yml/dispatches")], {
            "ref": "v0.2.0", "inputs": {"tag": "v0.2.0", "registries": "", "credentials": "oidc"}})
        self.assertNotIn(("POST", f"repos/{REPOSITORY}/git/refs"), calls)
        self.assertEqual(self.outputs(), {"tag": "v0.2.0", "sha": self.LANDED})

    def test_notes_edited_on_github_s_page_are_read_as_written(self):
        edited = "Release.\r\n\r\n<!-- notes -->\r\n### Fixed\r\n\r\n- A slip, said better\r\n<!-- /notes -->\r\n"
        run = self.train("tag", self.answers(), GITHUB_EVENT_PATH=self.event(body=edited), RELEASE_WORKFLOW="",
                         MERGE="rebase")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        released = next(call for call in self.calls() if call["path"] == f"repos/{REPOSITORY}/releases")
        self.assertEqual(released["body"]["body"], "### Fixed\n\n- A slip, said better")

    def test_without_a_github_release_the_tag_alone_is_made(self):
        run = self.tag(self.answers(), GITHUB_RELEASE="false", RELEASE_WORKFLOW="")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = {(call["method"], call["path"]): call["body"] for call in self.calls()}
        self.assertEqual(calls[("POST", f"repos/{REPOSITORY}/git/refs")],
                         {"ref": "refs/tags/v0.2.0", "sha": self.LANDED})
        self.assertNotIn(("POST", f"repos/{REPOSITORY}/releases"), calls)
        self.assertFalse(any("dispatches" in path for _, path in calls))

    def test_a_train_tagged_and_released_already_only_starts_the_release_again(self):
        answers = self.answers(**{
            f"GET repos/{REPOSITORY}/git/matching-refs/tags/v0.2.0":
                [{"ref": "refs/tags/v0.2.0", "object": {"sha": self.LANDED}}],
            f"GET repos/{REPOSITORY}/releases/tags/v0.2.0": {"id": 1}})
        run = self.tag(answers)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        posted = [call["path"] for call in self.calls() if call["method"] == "POST"]
        self.assertEqual(posted, [f"repos/{REPOSITORY}/actions/workflows/release.yml/dispatches"])

    def test_a_tag_of_another_commit_is_never_moved(self):
        answers = self.answers(**{f"GET repos/{REPOSITORY}/git/matching-refs/tags/v0.2.0":
                                  [{"ref": "refs/tags/v0.2.0", "object": {"sha": sha(9)}}]})
        run = self.tag(answers)
        self.assertEqual(run.returncode, 1)
        self.assertIn(f"v0.2.0 is a tag of {sha(9)} already", run.stdout)
        self.assertFalse([call for call in self.calls() if call["method"] == "POST"])

    def test_what_landed_must_be_the_release_commit_on_the_gated_commit_merged_as_expected(self):
        made = self.made()
        landed = {"tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": self.MESSAGE}
        cases = [
            ({"commits": [made, made]}, {}, "holds 2 commits, and the train makes one"),
            ({"commits": [dict(made, parents=[{"sha": sha(9)}])]}, {}, "does not stand on the commit the train gated"),
            ({"commits": [dict(made, commit=dict(made["commit"], message="fix: x"))]}, {},
             "names no tag of the train's"),
            ({"commits": [dict(made, author={"login": "someone"})]}, {},
             "the release commit was not made by github-actions[bot]"),
            ({"commits": [dict(made, author=None)]}, {}, "the release commit was not made by github-actions[bot]"),
            ({}, {"APP_SLUG": "train-app"}, "the release commit was not made by train-app[bot]"),
            ({"commits": [dict(made, commit=dict(made["commit"], verification={"verified": False}))]}, {},
             "carries no signature GitHub verified"),
            ({"commits": [dict(made, commit={"message": self.MESSAGE, "tree": {"sha": self.TREE}})]}, {},
             "carries no signature GitHub verified"),
            ({"landed": dict(landed, tree={"sha": sha(9)})}, {}, "holds another tree than the release commit"),
            ({"landed": dict(landed, parents=[{"sha": "a"}, {"sha": "b"}])}, {}, "merged by rebase, and the merged"),
            ({"landed": dict(landed, message="squashed (#5)")}, {}, "another message than the release commit"),
            ({}, {"MERGE": "merge"}, "expected to be merged by a merge commit, and the merged commit has 1 parents"),
            ({}, {"MERGE": "fast"}, "fast is no merge; name one of fast-forward, merge, rebase, squash"),
        ]
        for given, env, said in cases:
            with self.subTest(said=said):
                self.log.write_text("")
                run = self.tag(self.answers(**given), **env)
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn(said, run.stdout)
                self.assertFalse([call for call in self.calls() if call["method"] == "POST"])

    def test_a_squash_or_a_merge_is_taken_where_it_is_expected(self):
        landed = {"tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": "squashed (#5)"}
        self.assertEqual(self.tag(self.answers(landed=landed), MERGE="squash").returncode, 0)
        landed = dict(landed, parents=[{"sha": self.GATED}, {"sha": self.MADE}])
        self.assertEqual(self.tag(self.answers(landed=landed), MERGE="merge").returncode, 0)

    def test_a_commit_forged_as_the_train_s_is_refused_before_anything_is_written(self):
        made = self.made()
        compare = f"GET repos/{REPOSITORY}/compare/{self.GATED}...{self.MADE}"
        cases = [
            # Authored as the bot and signed with a person's own key.
            ({"commits": [dict(made, committer={"login": "someone"},
                               commit=dict(made["commit"], committer={"name": "s", "email": "s@s"}))]},
             "was not committed by GitHub"),
            ({"commits": [dict(made, committer={"login": "web-flow"},
                               commit=dict(made["commit"], committer={"name": "s", "email": "s@s"}))]},
             "was not committed by GitHub"),
            ({"commits": [dict(made, committer=None)]}, "was not committed by GitHub"),
            ({compare: self.compared("one/CHANGELOG.md", "Cargo.toml", "src/lib.rs")},
             "changes src/lib.rs, which its plan does not write"),
            ({compare: self.compared("one/CHANGELOG.md", renamed={"src/lib.rs": "Cargo.toml"})},
             "changes src/lib.rs, which its plan does not write"),
            ({compare: self.compared(".github/workflows/release.yml")}, "changes .github/workflows/release.yml, under"),
            ({compare: {"files": []}}, "changes 0 files, which the train cannot check whole"),
            ({compare: self.compared(*[f"f{n}" for n in range(300)])}, "changes 300 files"),
        ]
        for given, said in cases:
            with self.subTest(said=said):
                self.log.write_text("")
                run = self.tag(self.answers(**given))
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn(said, run.stdout)
                self.assertFalse([call for call in self.calls() if call["method"] == "POST"])

    def test_a_listed_path_under_github_s_directory_is_refused_too(self):
        message = self.MESSAGE.replace("Train-Writes: Cargo.toml", "Train-Writes: .github/x.yml")
        made = self.made(commit=dict(self.made()["commit"], message=message))
        compare = f"GET repos/{REPOSITORY}/compare/{self.GATED}...{self.MADE}"
        landed = {"tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": message}
        run = self.tag(self.answers(commits=[made], landed=landed,
                                    **{compare: self.compared("one/CHANGELOG.md", ".github/x.yml")}))
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("changes .github/x.yml, under .github/", run.stdout)

    def test_the_app_s_bot_makes_the_release_commit_where_an_app_is_given(self):
        answers = self.answers(commits=[self.made(author={"login": "train-app[bot]"})])
        run = self.tag(answers, APP_SLUG="train-app")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_the_gated_commit_is_held_to_every_gate_again_before_anything_is_written(self):
        night = f"GET repos/{REPOSITORY}/actions/workflows/ci.yml/runs?event=schedule&branch=main&per_page=100"
        pushed = f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.GATED}&event=push&per_page=100"
        green = {**swept("ci.yml", {self.GATED: ("completed", "success")}), pushed: pushes({"ci.yml": "success"})}
        for more, said in [({}, ""),
                           ({night: nights({self.GATED: ("completed", "failure")})}, "its night of ci.yml ended failure"),
                           ({night: nights({})}, "no night of ci.yml ran it"),
                           ({pushed: pushes({"ci.yml": "failure"})}, "its push run of ci.yml ended failure")]:
            with self.subTest(said=said):
                self.log.write_text("")
                run = self.tag(self.answers(**{**green, **more}), SWEEPS="ci.yml", PUSH_RUNS="all")
                if not said:
                    self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                    continue
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn(f"the gated commit {self.GATED} did not pass every gate: {said}", run.stdout)
                self.assertFalse([call for call in self.calls() if call["method"] == "POST"])

    def test_the_sweeps_by_default_are_the_gated_commit_s_scheduled_workflows(self):
        listing = f"GET repos/{REPOSITORY}/contents/.github/workflows?ref={self.GATED}"
        content = {name: base64.b64encode(text.encode()).decode() for name, text in [
            ("nightly.yml", "on:\n  schedule:\n    - cron: '0 3 * * *'\n"), ("pushed.yml", "on:\n  push:\n")]}
        answers = self.answers(**{
            listing: [{"name": "pushed.yml", "type": "file"}, {"name": "nightly.yml", "type": "file"},
                      {"name": "README.md", "type": "file"}, {"name": "parts", "type": "dir"}],
            **{f"GET repos/{REPOSITORY}/contents/.github/workflows/{name}?ref={self.GATED}": {"content": text}
               for name, text in content.items()},
            **swept("nightly.yml", {self.GATED: ("completed", "failure")})})
        run = self.tag(answers, SWEEPS="")
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("its night of nightly.yml ended failure", run.stdout)
        self.assertNotIn("pushed.yml", " ".join(call["path"] for call in self.calls() if "runs" in call["path"]))

    def test_an_event_that_is_no_merged_release_pull_request_is_refused(self):
        for pull in [{"merged": False}, {"head": {"ref": "feature", "repo": {"full_name": REPOSITORY}}},
                     {"head": {"ref": "release", "repo": {"full_name": "fork/app"}}}, {"base": {"ref": "next"}}]:
            with self.subTest(pull=pull):
                run = self.train("tag", self.answers(), GITHUB_EVENT_PATH=self.event(**pull))
                self.assertEqual(run.returncode, 1)
                self.assertIn("no release pull request from release merged into the default branch", run.stdout)
                self.assertEqual(self.calls(), [])


class Usage(Train):
    def test_a_command_it_does_not_know_is_refused(self):
        run = self.train("depart")
        self.assertEqual(run.returncode, 2)
        self.assertIn("usage: kit-train.py <fill|pick|version|changelogs|collect|propose|tag>", run.stderr)


def workflow(name: str) -> str:
    return (ROOT / ".github/workflows" / name).read_text()


def job(text: str, name: str) -> str:
    found = re.search(rf"(?ms)^  {name}:\n(.*?)(?=^  [a-z-]+:\n|\Z)", text.split("\njobs:\n", 1)[1])
    assert found, name
    return found.group(1)


class Workflows(unittest.TestCase):
    def test_the_train_finds_the_kit_as_every_kit_workflow_does(self):
        from test_kit import kit_job
        self.assertEqual(kit_job("kit-train.yml"), kit_job("kit-rust.yml"))
        self.assertIn("          WORKFLOW: kit-train.yml\n", workflow("kit-train.yml"))

    def test_each_job_holds_only_the_permissions_it_uses(self):
        text = workflow("kit-train.yml")
        wanted = {"kit": {"actions": "read"}, "plan": {"contents": "read", "actions": "read"},
                  "fill": {"contents": "read", "actions": "write"},
                  "propose": {"contents": "write", "pull-requests": "write"},
                  "tag": {"contents": "write", "actions": "write", "pull-requests": "read"}}
        for name, permissions in wanted.items():
            with self.subTest(job=name):
                block = re.search(r"(?m)^    permissions:\n((?:      .*\n)+)", job(text, name)).group(1)
                self.assertEqual(dict(re.findall(r"^      ([a-z-]+): (\w+)$", block, re.M)), permissions)

    def test_the_tag_job_holds_the_gated_commit_to_the_gate_the_plan_held_it_to(self):
        text = workflow("kit-train.yml")
        for name in ["SWEEPS: ${{ inputs.sweeps }}", "PUSH_RUNS: ${{ inputs.push-runs }}"]:
            for held in ["plan", "fill", "tag"]:
                with self.subTest(env=name, job=held):
                    self.assertIn(f"          {name}\n", job(text, held))
        self.assertIn("          APP_SLUG: ${{ steps.app.outputs.app-slug }}\n", job(text, "tag"))

    def test_only_the_plan_runs_the_project_s_commands(self):
        text = workflow("kit-train.yml")
        for name in ["fill", "propose", "tag"]:
            with self.subTest(job=name):
                self.assertNotIn("inputs.before", job(text, name))
                self.assertNotIn("inputs.set-version", job(text, name))
                self.assertNotIn("ref: ${{ github.sha }}", job(text, name))

    def test_every_input_the_guide_names_is_the_workflow_s_with_its_default(self):
        text = workflow("kit-train.yml")
        inputs = dict(re.findall(r"(?m)^      ([a-z-]+):\n        description: .*\n        type: \w+\n"
                                 r"        default: (.*)$", text))
        guide = (ROOT / ".docs/guides/release-train.md").read_text()
        rows = re.findall(r"(?m)^\| `([a-z-]+)` \| (.*?) \|", guide)
        self.assertTrue(rows)
        for name, default in rows:
            with self.subTest(input=name):
                self.assertIn(name, inputs)
                self.assertEqual("" if default == "none" else default.strip("`"), inputs[name].strip('"'))
        self.assertEqual({name for name, _ in rows}, set(inputs))

    def test_lunarlight_s_train_grants_what_the_jobs_ask_and_runs_for_a_release_pull_request_alone(self):
        text = workflow("train.yml")
        self.assertIn("uses: ./.github/workflows/kit-train.yml", text)
        block = re.search(r"(?m)^    permissions:\n((?:      .*\n)+)", text).group(1)
        self.assertEqual(dict(re.findall(r"^      ([a-z-]+): (\w+)$", block, re.M)),
                         {"contents": "write", "pull-requests": "write", "actions": "write"})
        self.assertRegex(text, r"(?m)^    types: \[closed\]$")

    def test_lunarlight_s_train_fills_only_when_someone_starts_it(self):
        # The owner's choice: sweeps are started for a train asked for,
        # never on a schedule of the train's.
        text = workflow("train.yml")
        self.assertNotRegex(text, r"(?m)^  schedule:")
        self.assertIn("      dry-run: ${{ inputs.dry-run || false }}\n", text)
        self.assertNotIn("      fill:", text)

    def test_the_plan_waits_for_fill_and_hears_what_it_waits_for(self):
        text = workflow("kit-train.yml")
        plan = job(text, "plan")
        self.assertIn("    needs: [kit, fill]\n", plan)
        self.assertIn("(needs.fill.result == 'success' || needs.fill.result == 'skipped')", plan)
        for name in ["FILL_SHA: ${{ needs.fill.outputs.sha }}", "FILLED: ${{ needs.fill.outputs.started }}",
                     "WAITING: ${{ needs.fill.outputs.waiting }}"]:
            self.assertIn(f"          {name}\n", plan)
        self.assertIn("      - id: version\n        if: steps.pick.outputs.sha != ''\n", plan)

    def test_no_run_can_cancel_the_run_that_tags_a_release(self):
        # A run waiting in a group is cancelled by the next to join it, so
        # only runs started by hand share one.
        text = workflow("train.yml")
        group = re.search(r"(?m)^concurrency:\n  group: (.*)\n  cancel-in-progress: false$", text).group(1)
        self.assertEqual(group, "${{ github.event_name == 'workflow_dispatch' && github.workflow || "
                                "format('{0}-{1}', github.workflow, github.run_id) }}")
        for name in ["kit-train.yml", "train.yml"]:
            with self.subTest(workflow=name):
                self.assertEqual(workflow(name).count("concurrency:"), 0 if name == "kit-train.yml" else 1)

    def test_the_release_workflow_takes_the_inputs_the_train_hands_it(self):
        text = workflow("release.yml")
        dispatch = re.search(r"(?ms)^  workflow_dispatch:\n    inputs:\n(.*?)(?=^  \S|^\S)", text).group(1)
        self.assertEqual(re.findall(r"(?m)^      ([a-z-]+):$", dispatch), ["tag", "registries", "credentials"])

    def test_a_release_run_for_a_tag_runs_that_tag_s_workflow_before_it_builds(self):
        text = workflow("release.yml")
        guard = job(text, "ref")
        self.assertIn("      - if: inputs.tag != '' && github.ref != format('refs/tags/{0}', inputs.tag)\n", guard)
        self.assertIn("          exit 1\n", guard)
        names = re.findall(r"(?m)^  ([a-z-]+):\n    (?:if|runs-on|name|needs):", text)
        for name in names:
            if name == "ref":
                continue
            with self.subTest(job=name):
                needs = re.search(r"(?m)^    needs: (.*)$", job(text, name))
                self.assertIsNotNone(needs, f"{name} builds before the ref is checked")
                first = needs.group(1).strip("[]").split(", ")
                self.assertTrue("ref" in first or all("needs: ref\n" in job(text, need) for need in first),
                                f"{name} builds before the ref is checked")

    def test_kit_yml_holds_the_train_to_each_history_train_sh_makes(self):
        text = workflow("kit.yml")
        usage = re.search(r"usage: train\.sh <([a-z|]+)>", (ROOT / "examples/ci/train.sh").read_text()).group(1)
        cases = usage.split("|")
        calls = re.findall(r"(?m)^  (train-[a-z]+):\n(?:    .*\n)*?    uses: \./\.github/workflows/kit-train\.yml", text)
        self.assertEqual(calls, [f"train-{case}" for case in cases])
        for case in cases:
            with self.subTest(case=case):
                called = job(text, f"train-{case}")
                self.assertIn(f"        ../prepare.sh\n        ../train.sh {case}\n", called)
                self.assertIn("      dry-run: true\n", called)
                self.assertIn("      push-runs: none\n      sweeps: none\n      fill: false\n", called)
        outcomes = job(text, "train-outcomes")
        self.assertIn(f"    needs: [{', '.join(calls)}]\n", outcomes)
        expected = re.search(r"EXPECTED: \|\n((?:            .*\n)+)", outcomes).group(1).split("\n")
        self.assertEqual([line.split()[0] for line in expected if line.strip()], calls)

    def test_every_step_that_keeps_the_plan_keeps_it_in_one_directory_outside_the_checkout(self):
        plan = job(workflow("kit-train.yml"), "plan")
        steps = re.findall(r"(?ms)^      - (.*?)(?=^      - |\Z)", plan)
        for command in ["changelogs", "collect"]:
            with self.subTest(command=command):
                step = next(step for step in steps if f'kit-train.py" {command}\n' in step)
                self.assertIn("          PLAN: ${{ runner.temp }}/train-plan\n", step)

    def test_git_cliff_is_pinned(self):
        tools = json.loads((ROOT / ".github/tools.json").read_text())["tools"]
        self.assertIn("git-cliff", tools)
        self.assertIn("tools: git-cliff ${{ inputs.tools }}", workflow("kit-train.yml"))


if __name__ == "__main__":
    unittest.main()
