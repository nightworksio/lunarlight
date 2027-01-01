"""approved.py, which holds crates.io's later jobs to the approval of the
first, over a gh made here that answers from a file: python3 -m unittest
discover .github/scripts"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
# A gh that answers what ANSWERS holds for the path it is asked for.
GH = """#!/usr/bin/env python3
import json, os, sys
answers = json.loads(open(os.environ["ANSWERS"]).read())
path = sys.argv[2].removeprefix("repos/acme/app/")
if path not in answers:
    print("gh: Not Found (HTTP 404)", file=sys.stderr)
    sys.exit(1)
print(json.dumps(answers[path]))
"""
RUN, APPROVALS, ENVIRONMENT = "actions/runs/7", "actions/runs/7/approvals", "environments/crates"


def jobs(page: int) -> str:
    return f"actions/runs/7/jobs?filter=all&per_page=100&page={page}"


class Approved(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.root / "bin").mkdir()
        (self.root / "bin/gh").write_text(GH)
        (self.root / "bin/gh").chmod(0o755)
        git = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        subprocess.run([*git, "commit", "-q", "--allow-empty", "-m", "a"], cwd=self.root, check=True)
        self.head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.root, capture_output=True, text=True,
                                   check=True).stdout.strip()

    def answers(self) -> dict:
        return {
            RUN: {"path": ".github/workflows/release.yml@refs/tags/v0.1.0", "event": "workflow_dispatch",
                  "head_branch": "v0.1.0", "head_sha": self.head},
            ENVIRONMENT: {"protection_rules": [{"type": "branch_policy"}, {"type": "required_reviewers", "reviewers": [
                {"type": "User", "reviewer": {"login": "owner"}}, {"type": "Team", "reviewer": {"name": "all"}}]}]},
            APPROVALS: [{"state": "approved", "environments": [{"name": "npm"}, {"name": "crates"}],
                         "user": {"login": "owner"}}],
            jobs(1): {"jobs": [{"name": "crates-publish", "conclusion": "success"}]}}

    def held(self, answers: dict, job: str = "crates-second", asks: tuple[str, ...] = ("crates", "crates-publish"),
             **variables: str) -> subprocess.CompletedProcess:
        (self.root / "answers").write_text(json.dumps(answers))
        return subprocess.run([sys.executable, str(HERE / "approved.py"), *asks], cwd=self.root,
                              capture_output=True, text=True, check=False, env={
            **os.environ, "PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}", "GITHUB_JOB": job,
            "ANSWERS": str(self.root / "answers"), "GITHUB_REPOSITORY": "acme/app", "GITHUB_RUN_ID": "7",
            "TAG": "v0.1.0", **variables})

    def test_a_job_that_goes_on_with_an_approved_one_that_ended_well_is_let_through(self):
        ran = self.held(self.answers())
        self.assertEqual(ran.returncode, 0, ran.stdout)

    def test_the_first_is_held_to_the_approval_and_not_to_its_own_end(self):
        answers = self.answers() | {jobs(1): {"jobs": [{"name": "crates-publish", "conclusion": None}]}}
        self.assertEqual(self.held(answers, job="crates-publish").returncode, 0)
        self.assertEqual(self.held(answers).returncode, 1)
        self.assertEqual(self.held(answers | {APPROVALS: []}, job="crates-publish").returncode, 1)

    def test_a_run_nobody_who_may_approved_there_is_refused(self):
        approval = self.answers()[APPROVALS][0]
        for why, given in (("nobody", []), ("rejected", [approval | {"state": "rejected"}]),
                           ("pending", [approval | {"state": "pending"}]),
                           ("another environment", [approval | {"environments": [{"name": "npm"}]}]),
                           ("another person", [approval | {"user": {"login": "someone"}}])):
            with self.subTest(why):
                ran = self.held(self.answers() | {APPROVALS: given})
                self.assertEqual(ran.returncode, 1)
                self.assertIn("no reviewer of crates approved this run there", ran.stdout)

    def test_an_environment_that_asks_nobody_s_approval_is_refused(self):
        for rules in ([], [{"type": "branch_policy"}], [{"type": "required_reviewers", "reviewers": []}]):
            with self.subTest(rules=rules):
                ran = self.held(self.answers() | {ENVIRONMENT: {"protection_rules": rules}})
                self.assertEqual(ran.returncode, 1)
                self.assertIn("names nobody whose approval it asks", ran.stdout)

    def test_a_first_job_that_did_not_end_well_or_is_not_there_is_refused(self):
        for found in ([], [{"name": "crates-publish", "conclusion": "failure"}],
                      [{"name": "crates-publish", "conclusion": "skipped"}],
                      [{"name": "crates-second", "conclusion": "success"}]):
            with self.subTest(found=found):
                ran = self.held(self.answers() | {jobs(1): {"jobs": found}})
                self.assertEqual(ran.returncode, 1)
                self.assertIn("crates-publish did not end well in this run", ran.stdout)

    def test_the_first_job_is_found_on_a_later_page(self):
        answers = self.answers()
        answers[jobs(2)] = answers[jobs(1)]
        answers[jobs(1)] = {"jobs": [{"name": "ext", "conclusion": "success"}] * 100}
        self.assertEqual(self.held(answers).returncode, 0)

    def test_a_run_of_another_workflow_event_tag_or_commit_is_refused(self):
        for name, value in (("path", ".github/workflows/other.yml"), ("event", "push"), ("head_branch", "main"),
                            ("head_sha", "0" * 40)):
            with self.subTest(name=name):
                ran = self.held(self.answers() | {RUN: self.answers()[RUN] | {name: value}})
                self.assertEqual(ran.returncode, 1)
                self.assertIn(f"the run's {name} is {value}, not ", ran.stdout)

    def test_no_answer_or_one_that_cannot_be_read_is_a_refusal(self):
        for path in (RUN, ENVIRONMENT, APPROVALS, jobs(1)):
            with self.subTest(path=path):
                self.assertEqual(self.held({key: value for key, value in self.answers().items() if key != path})
                                 .returncode, 1)
                self.assertEqual(self.held(self.answers() | {path: ["?"]}).returncode, 1)

    def test_anything_but_an_environment_of_the_list_and_its_job_is_asked_of_nobody(self):
        every = {path.replace("environments/crates", "environments/npm"): answer
                 for path, answer in self.answers().items()} | self.answers()
        for asks in ((), ("crates",), ("npm", "crates-publish"), ("crates", "ext"), ("crates-publish", "crates"),
                     ("crates/../npm", "crates-publish"), ("crates", "crates-publish", "x")):
            with self.subTest(asks=asks):
                ran = self.held(every, asks=asks)
                self.assertEqual((ran.returncode, ran.stdout), (2, ""))
                self.assertIn("approved.py <environment> <job>", ran.stderr)


if __name__ == "__main__":
    unittest.main()
