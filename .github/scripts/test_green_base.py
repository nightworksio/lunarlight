"""green-base.sh's choice of the commit a push's job is held against, over a
history made for the test and an API answered from JSON:
python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "green-base.sh"
REPOSITORY = "nightworksio/lunarlight"
# `gh api`, answered from JSON by the path it is given last. An answer held
# as {"pages": [...]} is a listing GitHub pages: `--paginate --slurp` reads
# every page, as one array of them, and a reader without both reads the first.
FAKE = """import json, os, pathlib, sys
down = pathlib.Path(__file__).with_name("down")
if down.exists() and (left := int(down.read_text())):
    down.write_text(str(left - 1))
    print('{"message": "Server Error"}')
    sys.exit(1)
answers = json.loads(os.environ["FAKE_ANSWERS"])
answer = answers[sys.argv[-1]]
if isinstance(answer, dict) and "pages" in answer:
    answer = answer["pages"] if {"--paginate", "--slurp"} <= set(sys.argv[1:-1]) else answer["pages"][0]
print(json.dumps(answer))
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
        """The base, with `runs` pushes to main, and `more["staging"]` pushes to staging."""
        def listing(branch: str, listed: list) -> dict:
            return {f"repos/{REPOSITORY}/actions/workflows/ci.yml/runs?branch={branch}&event=push&per_page=20": {
                "workflow_runs": [{"id": number, "head_sha": sha, "conclusion": more.get(f"ended{number}", "success"),
                                   "head_repository": {"full_name": more.get(f"repository{number}", REPOSITORY)}}
                                  for number, sha, _ in listed]}}
        answers = listing("main", runs) | listing("staging", more.get("staging", []))
        runs = runs + more.get("staging", [])
        for number, _, conclusions in runs:
            held = [{"name": name, "conclusion": conclusion} for name, conclusion in conclusions.items()]
            answers[f"repos/{REPOSITORY}/actions/runs/{number}/jobs?filter=latest&per_page=100"] = {
                "pages": [{"total_count": len(held), "jobs": held[at:at + 100]}
                          for at in range(0, max(1, len(held)), 100)]}
        env = {**os.environ, "FAKE_ANSWERS": json.dumps(answers), "GITHUB_REPOSITORY": REPOSITORY,
               "GREEN_BASE_API": f"{sys.executable} {self.root / 'fake.py'}",
               "GITHUB_RUN_ID": str(more.get("current", 0)), "ANSWERED": more.get("ANSWERED", ""),
               "SKIPPED": more.get("SKIPPED", ""), "DECIDES": more.get("DECIDES", ""),
               "BRANCHES": more.get("BRANCHES", ""), "PAUSE": "0"}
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

    def test_a_push_that_landed_an_answered_commit_is_a_base_where_its_jobs_say_so(self):
        """Run 51979504522 landed a pull request's commit, so it skipped `commits`, and the push after it asked
        each commit since the last push that ran them, though the pull requests' runs had."""
        a, b, _, _ = self.commits
        decided = {"bases": "success", "reach": "success"}
        before = (1, a, {**decided, "commits": "success", "ts / test": "success"})
        asked = {"SKIPPED": "commits", "DECIDES": "bases|reach"}
        found, said = self.base([(2, b, {**decided, "commits": "skipped"}), before], jobs="commits", **asked)
        self.assertEqual(found, b)
        self.assertIn("commits passed over as answered on", said)
        # A job whose name is another's in a run that skips it, as a called workflow's is.
        found, _ = self.base([(2, b, {**decided, "ts": "skipped"}), before], jobs="ts / test", SKIPPED="ts",
                             DECIDES="bases|reach")
        self.assertEqual(found, b)
        for name, run, more in [
            ("nothing says it may be", {**decided, "commits": "skipped"}, {}),
            ("a job that says so failed", {**decided, "reach": "failure", "commits": "skipped"}, asked),
            ("no job says so", {"commits": "skipped"}, asked),
            ("the run was cancelled", {**decided, "commits": "skipped"}, {**asked, "ended2": "cancelled"}),
            ("it failed", {**decided, "commits": "failure"}, asked),
            ("it is not there", decided, asked),
        ]:
            with self.subTest(name):
                self.assertEqual(self.base([(2, b, run), before], jobs="commits", **more)[0], a)

    def test_every_job_of_a_matrix_must_have_passed(self):
        a, b, _, _ = self.commits
        found, _ = self.base([(2, b, {"php 8.4": "success", "php 8.5": "failure", "phpx": "success"}),
                              (1, a, {"php 8.4": "success", "php 8.5": "success"})], jobs="php [0-9.]+")
        self.assertEqual(found, a)

    def test_a_job_past_the_first_page_of_a_run_s_jobs_is_read(self):
        """A run of many shards lists more jobs than a page holds, 100, and
        the job asked of may be on a later page."""
        a, b, _, _ = self.commits
        many = {f"shard {number}": "success" for number in range(100)}
        found, _ = self.base([(2, b, {**many, "mutants": "success"}), (1, a, {"mutants": "success"})])
        self.assertEqual(found, b)
        found, _ = self.base([(2, b, {**many, "mutants": "failure"}), (1, a, {"mutants": "success"})])
        self.assertEqual(found, a)

    def test_an_answer_the_api_fails_to_give_is_asked_for_three_times_at_most(self):
        a = self.commits[0]
        (self.root / "down").write_text("2")
        self.assertEqual(self.base([(1, a, {"mutants": "success"})])[0], a)
        (self.root / "down").write_text("3")
        with self.assertRaises(subprocess.CalledProcessError):
            self.base([(1, a, {"mutants": "success"})])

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

    def test_the_branch_pushed_to_and_the_default_branch_are_read_as_one_history(self):
        a, b, c, d = self.commits
        main = [(2, b, {"mutants": "success"}), (1, a, {"mutants": "success"})]
        # The newest run of either, by the order runs were made in, whatever its branch.
        found, _ = self.base(main, staging=[(4, d, {"mutants": "failure"}), (3, c, {"mutants": "success"})],
                             BRANCHES="staging main")
        self.assertEqual(found, c)
        found, _ = self.base(main, staging=[(4, d, {"mutants": "failure"})], BRANCHES="staging main")
        self.assertEqual(found, b)
        # A branch named twice, as main is when it is pushed to, is read once.
        found, _ = self.base(main, BRANCHES="main main")
        self.assertEqual(found, b)
        # Unset, main alone is read.
        found, _ = self.base(main, staging=[(3, c, {"mutants": "success"})])
        self.assertEqual(found, b)

    def test_with_no_green_run_the_fallback_is_the_base_or_else_nothing(self):
        a, b, _, _ = self.commits
        runs = [(1, b, {"mutants": "failure"})]
        self.assertEqual(self.base(runs, fallback=a)[0], a)
        found, said = self.base(runs, fallback="0" * 40)
        self.assertEqual(found, "")
        self.assertIn("everything is taken", said)


class Tiers(unittest.TestCase):
    def test_each_tier_of_the_gate_reads_a_job_a_run_names(self):
        """A job that calls a workflow is no name of a run's that ran it: `ts` alone matched none."""
        text = (SCRIPT.parents[1] / "workflows/ci.yml").read_text()
        tiers = [tier.split("=") for tier in re.findall(r'"([^"]+)"', re.search(r"for tier in (.*); do", text)[1])]
        self.assertEqual(tiers, [["standalone", "standalone-mutants .+", "standalone-mutants .+"],
                                 ["commits", "commits", "commits"], ["ts", "ts / test", "ts"],
                                 ["links", "links", "links"],
                                 ["age", "package-age", ""]])
        self.assertIn('SKIPPED="$skipped" DECIDES="bases|reach" .github/scripts/green-base.sh "$jobs" "$BEFORE"', text)


class Callers(unittest.TestCase):
    BRANCHES = "BRANCHES: ${{ github.ref_name }} ${{ github.event.repository.default_branch }}"

    def test_every_step_that_reads_a_green_base_or_a_ledger_reads_both_branches(self):
        found = 0
        for workflow in sorted((SCRIPT.parents[1] / "workflows").glob("*.yml")):
            lines = workflow.read_text().splitlines()
            for number, line in enumerate(lines):
                if not re.search(r"(green-base|kit-base|kit-ledger)\.sh\b", line) or line.lstrip().startswith("#") \
                        or line.lstrip().startswith("- .github"):
                    continue
                start = max(index for index in range(number + 1) if re.match(r"\s+- ", lines[index]))
                with self.subTest(workflow=workflow.name, line=number + 1):
                    self.assertIn(self.BRANCHES, [step.strip() for step in lines[start:number]])
                found += 1
        self.assertGreaterEqual(found, 5)


if __name__ == "__main__":
    unittest.main()
