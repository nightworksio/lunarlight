"""land.py, which moves main to a pull request's head once its checks
passed, over a remote and a clone made for the test and an API answered
from JSON: python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "land.py"
REPOSITORY = "acme/app"
ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
# `gh api`, answered from FAKE_ANSWERS by the path it is given last; a
# listing GitHub pages is answered as one page, as `--slurp` reads it.
FAKE = """import json, os, sys
answer = json.loads(os.environ["FAKE_ANSWERS"]).get(sys.argv[-1])
if answer is None:
    sys.exit(3)
print(json.dumps([answer] if "--slurp" in sys.argv else answer))
"""


class Land(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.git(self.root, "init", "-q", "--bare", "-b", "main", "remote.git")
        self.clone = self.root / "clone"
        self.git(self.root, "clone", "-q", str(self.root / "remote.git"), "clone")
        self.base = self.commit("a")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        self.head = self.commit("b")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/pull/5/head")
        self.git(self.clone, "reset", "-q", "--hard", self.base)
        (self.root / "fake.py").write_text(FAKE)

    def git(self, where: pathlib.Path, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=where, capture_output=True, text=True, check=True,
                              env={**os.environ, **ISOLATED}).stdout.strip()

    def commit(self, name: str) -> str:
        (self.clone / name).write_text(name)
        self.git(self.clone, "add", name)
        self.git(self.clone, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", name)
        return self.git(self.clone, "rev-parse", "HEAD")

    def remote_main(self) -> str:
        return self.git(self.root / "remote.git", "rev-parse", "main")

    def land(self, runs: list | None = None, statuses: list | None = None, **more) -> subprocess.CompletedProcess:
        pull = {"number": 5, "state": "open", "base": {"ref": "main"}, "head": {"sha": self.head},
                **more.pop("pull", {})}
        rules = more.pop("rules", [{"type": "deletion"}, {"type": "required_status_checks", "parameters": {
            "required_status_checks": [{"context": "test"}], "strict_required_status_checks_policy": False}}])
        answers = {
            f"repos/{REPOSITORY}/pulls?state=open&base=main&per_page=100": more.pop("pulls", [pull]),
            f"repos/{REPOSITORY}/rules/branches/main?per_page=100": rules,
            f"repos/{REPOSITORY}/commits/{self.head}/check-runs?per_page=100": {"check_runs": [
                {"name": "test", "status": "completed", "conclusion": "success"},
                {"name": "docs", "status": "completed", "conclusion": "skipped"}] if runs is None else runs},
            f"repos/{REPOSITORY}/commits/{self.head}/status": {"statuses": statuses or []},
        }
        return subprocess.run([sys.executable, str(SCRIPT), "5"], cwd=self.clone, capture_output=True, text=True,
                              check=False, env={**os.environ, **ISOLATED, "GITHUB_REPOSITORY": REPOSITORY,
                                                "LAND_API": f"{sys.executable} {self.root / 'fake.py'}",
                                                "FAKE_ANSWERS": json.dumps(answers), **more})

    def test_a_pull_request_whose_checks_passed_lands_as_its_very_head(self):
        run = self.land()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)
        self.assertIn(f"moved main from {self.base[:12]} to {self.head[:12]}, #5's head", run.stdout)

    def test_a_dry_run_moves_nothing(self):
        run = self.land(DRY_RUN="1")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("would move main", run.stdout)
        self.assertEqual(self.remote_main(), self.base)

    def test_a_check_that_has_not_passed_or_none_at_all_holds_it_back(self):
        for runs, statuses, said in [
            ([{"name": "test", "status": "completed", "conclusion": "failure"}], [], "test is failure"),
            ([{"name": "test", "status": "in_progress", "conclusion": None}], [], "test is in_progress"),
            ([], [{"context": "sonar", "state": "pending"}], "sonar is pending"),
            ([], [], "test, which main requires, has not run on it"),
            ([{"name": "docs", "status": "completed", "conclusion": "success"}], [],
             "test, which main requires, has not run on it"),
            ([{"name": "test", "status": "completed", "conclusion": "neutral"}], [], "test is neutral"),
            ([{"name": "test", "status": "completed", "conclusion": "skipped"}], [], "test is skipped"),
        ]:
            with self.subTest(said=said):
                run = self.land(runs, statuses)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_check_main_does_not_require_may_end_neutral_or_skipped(self):
        run = self.land([{"name": "test", "status": "completed", "conclusion": "success"},
                         {"name": "lint", "status": "completed", "conclusion": "neutral"},
                         {"name": "docs", "status": "completed", "conclusion": "skipped"}])
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)

    def test_the_checks_required_are_required_s_lines_where_it_is_given(self):
        run = self.land(REQUIRED="test\nreport\n")
        self.assertEqual(run.returncode, 1)
        self.assertIn("report, which main requires, has not run on it", run.stderr)
        self.assertEqual(self.remote_main(), self.base)
        run = self.land([{"name": "report", "status": "completed", "conclusion": "success"}], rules=[],
                        REQUIRED="report")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)

    def test_a_main_that_requires_no_check_lands_nothing(self):
        for rules, env in [([], {}), ([{"type": "required_status_checks", "parameters": {}}], {}),
                           ([{"type": "required_status_checks", "parameters": {
                               "required_status_checks": [{"context": "test"}]}}], {"REQUIRED": "\n"})]:
            with self.subTest(rules=rules, env=env):
                run = self.land(rules=rules, **env)
                self.assertEqual(run.returncode, 1)
                self.assertIn("main requires no check", run.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_head_that_does_not_stand_on_main_is_never_pushed(self):
        self.commit("c")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        moved = self.remote_main()
        run = self.land()
        self.assertEqual(run.returncode, 1)
        self.assertIn("does not stand on main", run.stderr)
        self.assertEqual(self.remote_main(), moved)

    def test_a_pull_request_that_is_closed_to_another_branch_or_not_listed_is_refused(self):
        for more in [{"pull": {"state": "closed"}}, {"pull": {"base": {"ref": "next"}}}, {"pull": {"number": 6}},
                     {"pull": {"number": "5"}}, {"pulls": []}]:
            with self.subTest(more=more):
                run = self.land(**more)
                self.assertEqual(run.returncode, 1)
                self.assertIn("#5 is no open pull request to main", run.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_number_that_is_no_number_is_refused(self):
        for number in ["five", "²", "1٥", "05", "-5", "5 6", ""]:
            with self.subTest(number=number):
                run = subprocess.run([sys.executable, str(SCRIPT), number], capture_output=True, text=True,
                                     check=False)
                self.assertEqual(run.returncode, 2)
                self.assertIn("usage: land.py", run.stderr)

    def test_a_remote_that_is_no_remote_s_name_is_refused_before_anything_is_fetched(self):
        for name in ["--upload-pack=touch here", "-o", "a/../b", ""]:
            with self.subTest(remote=name):
                run = self.land(REMOTE=name)
                self.assertEqual(run.returncode, 1)
                self.assertIn("is no remote's name", run.stderr)
                self.assertEqual(self.remote_main(), self.base)


if __name__ == "__main__":
    unittest.main()
