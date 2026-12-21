"""landed.py's answer to whether a push brings what a pull request's run has
answered, over a history made for the test and an API answered from JSON:
python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".github/scripts/landed.py"
REPOSITORY = "nightworksio/lunarlight"
FAKE = """import json, os, sys
answers = json.loads(os.environ["FAKE_ANSWERS"])
if sys.argv[-1] not in answers:
    sys.exit("HTTP 500")
print(json.dumps(answers[sys.argv[-1]]))
"""


class Landed(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.git("init", "-q", "-b", "main")
        self.old, self.before, self.head = (self.commit(name) for name in ("a", "b", "c"))
        self.git("checkout", "-q", "-b", "aside", self.before)
        self.aside = self.commit("d")
        (self.root / "fake.py").write_text(FAKE)

    def git(self, *arguments: str) -> str:
        isolated = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True,
                              check=True, env=isolated).stdout.strip()

    def commit(self, name: str) -> str:
        (self.root / name).write_text(name)
        self.git("add", name)
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", name)
        return self.git("rev-parse", "HEAD")

    def answer(self, *, main="success", pull="success", against=None, owner=REPOSITORY, event="push",
               before=None, head=None, answers=None) -> str:
        before, head = before or self.before, head or self.head

        def runs(kind: str, commit: str, number: int, conclusion, repository: str) -> dict:
            path = f"repos/{REPOSITORY}/actions/workflows/ci.yml/runs?event={kind}&head_sha={commit}&per_page=100"
            return {path: {"workflow_runs": [{"id": number, "conclusion": conclusion, "head_sha": commit,
                                              "head_repository": {"full_name": repository}}]}}
        held = {**runs("push", before, 1, main, REPOSITORY), **runs("pull_request", head, 2, pull, owner),
                f"repos/{REPOSITORY}/actions/runs/2/artifacts?per_page=100": {"artifacts": [
                    {"name": "ci-report"}, {"name": f"checked-against-{against or self.before}"}]}}
        env = {**os.environ, "LANDED_API": f"{sys.executable} {self.root / 'fake.py'}", "EVENT": event,
               "FAKE_ANSWERS": json.dumps(held if answers is None else answers), "BEFORE": before,
               "GITHUB_SHA": head, "GITHUB_REPOSITORY": REPOSITORY}
        run = subprocess.run([sys.executable, str(SCRIPT), "ci.yml"], cwd=self.root, env=env,
                             capture_output=True, text=True, check=True)
        self.assertTrue(run.stderr.startswith("landed: "), run.stderr)
        return run.stdout.strip()

    def test_the_head_a_pull_request_was_checked_at_is_answered(self):
        self.assertEqual(self.answer(), self.head)

    def test_a_base_older_than_the_commit_pushed_over_answers_for_more(self):
        self.assertEqual(self.answer(against=self.old), self.head)

    def test_a_base_main_does_not_hold_answers_for_nothing(self):
        self.assertEqual(self.answer(against=self.aside), "")
        self.assertEqual(self.answer(against=self.head), "")
        self.assertEqual(self.answer(against="0" * 40), "")

    def test_what_main_left_unanswered_is_asked_of_the_push(self):
        for conclusion in ("failure", "cancelled", None):
            with self.subTest(conclusion=conclusion):
                self.assertEqual(self.answer(main=conclusion), "")

    def test_a_pull_request_whose_run_did_not_pass_answers_for_nothing(self):
        for conclusion in ("failure", "cancelled", None):
            with self.subTest(conclusion=conclusion):
                self.assertEqual(self.answer(pull=conclusion), "")

    def test_a_run_of_another_repository_s_branch_answers_for_nothing(self):
        self.assertEqual(self.answer(owner="someone/lunarlight"), "")

    def test_a_push_that_is_no_fast_forward_runs_everything(self):
        self.assertEqual(self.answer(before=self.aside), "")
        self.assertEqual(self.answer(before="0" * 40), "")

    def test_any_event_but_a_push_runs_everything(self):
        for event in ("schedule", "workflow_dispatch", "pull_request"):
            with self.subTest(event=event):
                self.assertEqual(self.answer(event=event), "")

    def test_an_api_that_does_not_answer_runs_everything(self):
        self.assertEqual(self.answer(answers={}), "")

    def test_anything_but_a_workflow_it_answers_for_is_refused(self):
        for arguments in ([], ["ci"], ["../ci.yml"], ["kit.yml"], ["ci.yml", "x"]):
            with self.subTest(arguments=arguments):
                run = subprocess.run([sys.executable, str(SCRIPT), *arguments], capture_output=True, check=False)
                self.assertEqual(run.returncode, 2)


class Workflows(unittest.TestCase):
    def test_each_workflow_asks_of_itself_and_keeps_what_it_was_checked_against(self):
        for name in ("ci", "php", "python"):
            text = (ROOT / f".github/workflows/{name}.yml").read_text()
            with self.subTest(workflow=name):
                self.assertEqual(re.findall(r"scripts/landed\.py ([\w.-]+)", text), [f"{name}.yml"])
                self.assertIn("name: checked-against-${{ steps.against.outputs.base }}\n", text)
                self.assertIn('if [ "$(git rev-parse HEAD^1)" = "$BASE" ]; then echo "base=${BASE}"', text)
                # What a landed push does not ask again, a night does.
                self.assertRegex(text, r"(?m)^  schedule:$")


if __name__ == "__main__":
    unittest.main()
