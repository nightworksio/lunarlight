"""green-base.sh's choice of the commit a push's job is held against, over a
history made for the test and an API answered from JSON:
python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "green-base.sh"
REPOSITORY = "nightworksio/lunarlight"
FAKE = """import json, os, sys
answers = json.loads(os.environ["FAKE_ANSWERS"])
print(json.dumps(answers[sys.argv[1]]))
"""


class GreenBase(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.git("init", "-q", "-b", "main")
        self.commits = []
        for name in ["a", "b", "c", "d"]:
            (self.root / name).write_text(name)
            self.git("add", name)
            self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", name)
            self.commits.append(self.git("rev-parse", "HEAD"))
        (self.root / "fake.py").write_text(FAKE)

    def git(self, *arguments: str) -> str:
        # The history is the test's own, so the person running it is not asked
        # for what their git configuration asks of a commit.
        isolated = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True,
                              check=True, env=isolated).stdout.strip()

    def base(self, runs: list[tuple[int, str, dict[str, str]]], jobs: str = "mutants",
             fallback: str = "", **more) -> tuple[str, str]:
        answers = {f"repos/{REPOSITORY}/actions/workflows/ci.yml/runs?branch=main&event=push&per_page=20": {
            "workflow_runs": [{"id": number, "head_sha": sha,
                               "head_repository": {"full_name": more.get(f"repository{number}", REPOSITORY)}}
                              for number, sha, _ in runs]}}
        for number, _, conclusions in runs:
            answers[f"repos/{REPOSITORY}/actions/runs/{number}/jobs?filter=latest&per_page=100"] = {
                "jobs": [{"name": name, "conclusion": conclusion} for name, conclusion in conclusions.items()]}
        env = {**os.environ, "FAKE_ANSWERS": json.dumps(answers), "GITHUB_REPOSITORY": REPOSITORY,
               "GREEN_BASE_API": f"{sys.executable} {self.root / 'fake.py'}",
               "GITHUB_RUN_ID": str(more.get("current", 0)), "ANSWERED": more.get("ANSWERED", "")}
        run = subprocess.run(["bash", str(SCRIPT), jobs, fallback], cwd=self.root, env=env,
                             capture_output=True, text=True, check=True)
        return run.stdout.strip(), run.stderr

    def test_the_newest_run_where_the_job_passed_is_the_base(self):
        a, b, c, _ = self.commits
        found, _ = self.base([(3, c, {"mutants": "failure"}), (2, b, {"mutants": "success"}),
                              (1, a, {"mutants": "success"})])
        self.assertEqual(found, b)

    def test_where_an_answer_is_asked_for_a_failed_run_counts_and_one_that_did_not_answer_does_not(self):
        a, b, c, d = self.commits
        runs = [(4, d, {"commits": "cancelled"}), (3, c, {"commits": "failure"}), (2, b, {"commits": "success"}),
                (1, a, {"commits": "success"})]
        found, said = self.base(runs, jobs="commits", ANSWERED="yes")
        self.assertEqual(found, c)
        self.assertIn("commits answered on", said)
        found, said = self.base(runs, jobs="commits")
        self.assertEqual(found, b)
        self.assertIn("commits passed on", said)
        found, said = self.base([(3, c, {"commits": "timed_out"})], jobs="commits", fallback=a, ANSWERED="yes")
        self.assertEqual(found, a)
        self.assertIn("commits answered in none of the last 20 pushes", said)

    def test_every_job_of_a_matrix_must_have_passed(self):
        a, b, _, _ = self.commits
        found, _ = self.base([(2, b, {"php 8.4": "success", "php 8.5": "failure", "phpx": "success"}),
                              (1, a, {"php 8.4": "success", "php 8.5": "success"})], jobs="php [0-9.]+")
        self.assertEqual(found, a)

    def test_a_run_without_the_job_did_not_pass_it(self):
        a, b, _, _ = self.commits
        found, _ = self.base([(2, b, {"other": "success"}), (1, a, {"mutants": "success"})])
        self.assertEqual(found, a)

    def test_the_asking_run_a_fork_and_a_commit_not_in_the_history_are_passed_over(self):
        a, b, c, _ = self.commits
        found, _ = self.base([(4, "f" * 40, {"mutants": "success"}), (3, c, {"mutants": "success"}),
                              (2, b, {"mutants": "success"}), (1, a, {"mutants": "success"})],
                             current=3, repository2="someone/fork")
        self.assertEqual(found, a)

    def test_a_base_off_the_history_of_head_is_where_they_part(self):
        _, b, _, _ = self.commits
        self.git("checkout", "-q", "-b", "side", b)
        (self.root / "e").write_text("e")
        self.git("add", "e")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "e")
        side = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "main")
        found, _ = self.base([(1, side, {"mutants": "success"})])
        self.assertEqual(found, b)

    def test_with_no_green_run_the_fallback_is_the_base_or_else_nothing(self):
        a, b, _, _ = self.commits
        runs = [(1, b, {"mutants": "failure"})]
        self.assertEqual(self.base(runs, fallback=a)[0], a)
        found, said = self.base(runs, fallback="0" * 40)
        self.assertEqual(found, "")
        self.assertIn("everything is taken", said)


if __name__ == "__main__":
    unittest.main()
