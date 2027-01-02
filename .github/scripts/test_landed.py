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
sys.path.insert(0, str(ROOT / ".github/scripts"))
import affected  # noqa: E402
import landed  # noqa: E402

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
               before=None, head=None, answers=None, jobs=(), workflow="ci.yml", more=()) -> str:
        """The commit answered for, or `<commit> <suites asked again>`, where main's run ended `main` with
        `jobs`, each a name and how it ended, on a page of a hundred each."""
        before, head = before or self.before, head or self.head

        def runs(kind: str, commit: str, number: int, conclusion, repository: str) -> dict:
            path = f"repos/{REPOSITORY}/actions/workflows/{workflow}/runs?event={kind}&head_sha={commit}&per_page=100"
            return {path: {"workflow_runs": [{"id": number, "conclusion": conclusion, "head_sha": commit,
                                              "head_repository": {"full_name": repository}}]}}
        held = {**runs("push", before, 1, main, REPOSITORY), **runs("pull_request", head, 2, pull, owner),
                f"repos/{REPOSITORY}/actions/runs/2/artifacts?per_page=100": {"artifacts": [
                    {"name": "ci-report"}, {"name": f"checked-against-{against or self.before}"}]}}
        ran = next(iter(held.values()))["workflow_runs"]
        ran += [{**ran[0], "id": number, "conclusion": conclusion} for number, conclusion in more]
        listed = [{"name": name, "conclusion": conclusion} for name, conclusion in jobs]
        for page in range(1, len(listed) // 30 + 2):
            held[f"repos/{REPOSITORY}/actions/runs/{max(run['id'] for run in ran)}/jobs"
                 f"?filter=latest&per_page=30&page={page}"] = {"jobs": listed[(page - 1) * 30:page * 30]}
        env = {**os.environ, "LANDED_API": f"{sys.executable} {self.root / 'fake.py'}", "EVENT": event,
               "FAKE_ANSWERS": json.dumps(held if answers is None else answers), "BEFORE": before,
               "GITHUB_SHA": head, "GITHUB_REPOSITORY": REPOSITORY}
        run = subprocess.run([sys.executable, str(SCRIPT), workflow], cwd=self.root, env=env,
                             capture_output=True, text=True, check=True)
        self.assertTrue(run.stderr.startswith("landed: "), run.stderr)
        found = re.fullmatch(r"commit=(.*)\nagain=(.*)\n", run.stdout)
        return " ".join(filter(None, found.groups()))

    def test_the_head_a_pull_request_was_checked_at_is_answered(self):
        self.assertEqual(self.answer(), self.head)

    def test_a_base_older_than_the_commit_pushed_over_answers_for_more(self):
        self.assertEqual(self.answer(against=self.old), self.head)

    def test_a_base_main_does_not_hold_answers_for_nothing(self):
        self.assertEqual(self.answer(against=self.aside), "")
        self.assertEqual(self.answer(against=self.head), "")
        self.assertEqual(self.answer(against="0" * 40), "")

    def test_what_main_left_unanswered_is_asked_of_the_push(self):
        for conclusion in ("failure", "cancelled", "timed_out", None):
            with self.subTest(conclusion=conclusion):
                self.assertEqual(self.answer(main=conclusion), "")

    def test_a_red_run_before_leaves_the_suites_of_its_red_jobs_alone(self):
        passed = [("bases", "success"), ("reach", "success"), ("clippy", "success"), ("wasm", "skipped")]
        for red, asked in [
            # Run 51979504522, and 51991295045 after it, which asked everything.
            ([("rust / supply-chain", "failure"), ("report", "failure")], ""),
            ([("rust / mutants", "failure"), ("report", "failure")], " rust"),
            ([("rust / mutants shard 3", "cancelled"), ("adapters / spin", "failure")], " rust spin"),
            ([("alone on wasm32-wasip2", "timed_out")], " rust wasm"),
            ([("ts / test", "failure"), ("standalone-mutants lunarlight-moth-fastly", "failure")], " standalone ts"),
            ([("commits", "failure")], ""),
            ([("go", "failure"), ("c", "failure")], " c go"),
        ]:
            with self.subTest(red=red):
                self.assertEqual(self.answer(main="failure", jobs=[*passed, *red]), self.head + asked)

    def test_a_job_the_others_wait_for_or_that_did_not_answer_leaves_everything(self):
        for red in [("reach", "failure"), ("bases", "failure"), ("rust / kit", "failure"), ("rust / bases", "failure"),
                    ("commits", "cancelled"), ("commits", "timed_out"), ("a job of no table", "failure")]:
            with self.subTest(red=red):
                self.assertEqual(self.answer(main="failure", jobs=[("clippy", "failure"), red]), "")

    def test_a_red_job_past_the_first_page_is_read(self):
        many = [(f"rust / mutants shard {number}", "success") for number in range(30)]
        self.assertEqual(self.answer(main="failure", jobs=[*many, ("windows", "failure")]), f"{self.head} windows")

    def test_the_newest_run_of_the_commit_pushed_over_is_the_one_that_counts(self):
        self.assertEqual(self.answer(main="failure", more=[(7, "success")]), self.head)
        self.assertEqual(self.answer(main="success", more=[(7, "cancelled")]), "")

    def test_a_workflow_that_asks_of_its_own_change_alone_is_not_asked_of_the_push_before(self):
        """Run 51109222457: a push fuzzed again what its pull request had, and found an input by chance."""
        for main in ("success", "failure", None):
            with self.subTest(main=main):
                self.assertEqual(self.answer(main=main, workflow="fuzz.yml"), self.head)
        self.assertEqual(self.answer(pull="failure", workflow="fuzz.yml"), "")
        self.assertEqual(self.answer(against=self.aside, workflow="fuzz.yml"), "")

    def test_the_kit_s_run_asks_everything_so_the_one_that_passed_on_the_head_is_enough(self):
        for main in ("success", "failure", "cancelled", None):
            with self.subTest(main=main):
                self.assertEqual(self.answer(main=main, workflow="kit.yml"), self.head)

    def test_a_kit_no_pull_request_s_run_passed_on_is_run_by_the_push(self):
        """What is broken and lands all the same is asked, and fails, on main."""
        for conclusion in ("failure", "cancelled", None):
            with self.subTest(conclusion=conclusion):
                self.assertEqual(self.answer(pull=conclusion, workflow="kit.yml"), "")
        self.assertEqual(self.answer(against=self.aside, workflow="kit.yml"), "")
        self.assertEqual(self.answer(owner="someone/lunarlight", workflow="kit.yml"), "")
        self.assertEqual(self.answer(before=self.aside, workflow="kit.yml"), "")
        self.assertEqual(self.answer(answers={}, workflow="kit.yml"), "")
        for event in ("schedule", "workflow_dispatch", "pull_request"):
            with self.subTest(event=event):
                self.assertEqual(self.answer(event=event, workflow="kit.yml"), "")

    def test_the_jobs_of_the_other_workflows_are_theirs(self):
        for workflow, job, asked in [
            ("php.yml", "php-ext 8.4", " php"), ("php.yml", "php-ext features", " php"),
            ("php.yml", "extension / mutants", " php"), ("php.yml", "package / mutants", " php"),
            ("php.yml", "php-ext 8.5 zts", " php-platforms"),
            ("php.yml", "php-ext 8.5 zts sanitized", " php-sanitized"),
            ("python.yml", "python-features", " python"), ("python.yml", "native / mutants", " python"),
            ("python.yml", "python-mutants 3", " python"), ("python.yml", "python-coverage", " python"),
            ("python.yml", "wheel macos-arm64", " wheels"),
        ]:
            with self.subTest(job=job):
                self.assertEqual(self.answer(main="failure", workflow=workflow, jobs=[(job, "failure")]),
                                 self.head + asked)
        for workflow, job in [("php.yml", "clippy"), ("python.yml", "reach"), ("php.yml", "commits")]:
            with self.subTest(job=job):
                self.assertEqual(self.answer(main="failure", workflow=workflow, jobs=[(job, "failure")]), "")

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
        for arguments in ([], ["ci"], ["../ci.yml"], ["codeql.yml"], ["ci.yml", "x"]):
            with self.subTest(arguments=arguments):
                run = subprocess.run([sys.executable, str(SCRIPT), *arguments], capture_output=True, check=False)
                self.assertEqual(run.returncode, 2)


class Table(unittest.TestCase):
    # What a job's name is in a run, where its key is not it, and what is no
    # job of a push or one the others wait for.
    NAMES = {"standalone": "standalone lunarlight-moth-fastly",
             "standalone-mutants": "standalone-mutants lunarlight-moth-fastly", "alone": "alone on host",
             "php-ext": "php-ext 8.4", "php-ext-macos": "php-ext 8.4 macos", "php-ext-zts": "php-ext 8.4 zts",
             "php-ext-sanitized": "php-ext 8.4 nts sanitized", "php-ext-features": "php-ext features", "wheels": "wheel windows-x64",
             "python-mutants": "python-mutants 0"}
    CALLS = {"rust": ["smoke", "supply-chain", "test", "coverage", "mutants", "vectors"], "ts": ["test", "mutants"],
             "extension": ["coverage", "mutants"], "package": ["coverage", "mutants"],
             "native": ["coverage", "mutants"],
             "adapters": sorted(affected.WORKFLOWS["adapters"])}
    NONE = {"bases", "reach", "commits", "bench", "compile"}

    def test_every_job_of_a_workflow_is_listed_with_the_suite_its_if_names(self):
        for workflow, listed in landed.JOBS.items():
            text = (ROOT / ".github/workflows" / workflow).read_text().split("\njobs:\n", 1)[1]
            for name, body in re.findall(r"(?m)^  ([\w-]+):\n((?:    .*\n|\n)*)", text):
                if name in self.NONE:
                    continue
                named = re.search(r"^    if: .*suites\), '([\w-]+)'\) \}\}$", body, re.M)
                names = [f"{name} / {tier}" for tier in self.CALLS.get(name, [])] or [self.NAMES.get(name, name)]
                for job in names:
                    with self.subTest(workflow=workflow, job=job):
                        self.assertEqual(sum(bool(re.fullmatch(pattern, job)) for pattern, _ in listed), 1)
                        asked = landed.suites(workflow, {"name": job, "conclusion": "failure"})
                        self.assertLessEqual(asked, {*affected.SUITES, "standalone"})
                        if named:
                            self.assertIn(named.group(1), asked)

    def test_the_kit_s_tiers_ask_the_suites_their_calls_name(self):
        rust = (ROOT / ".github/workflows/ci.yml").read_text()
        for tier, suite in re.findall(r"suites\), '([\w-]+)'\) && '([\w-]+)' \|\| ''", rust):
            with self.subTest(tier=suite):
                self.assertEqual(landed.suites("ci.yml", {"name": f"rust / {suite}", "conclusion": "failure"}), {tier})


class Workflows(unittest.TestCase):
    def test_a_landed_push_fuzzes_nothing_and_a_night_fuzzes_everything(self):
        text = (ROOT / ".github/workflows/fuzz.yml").read_text()
        changed = text[text.index("\n  changed:\n"):]
        self.assertIn('run: python3 .github/scripts/landed.py fuzz.yml >> "$GITHUB_OUTPUT"\n', changed)
        self.assertIn("      - id: reached\n        if: ${{ steps.landed.outputs.commit == '' }}\n", changed)
        self.assertIn("name: checked-against-${{ steps.against.outputs.base }}\n", changed)
        # Every step after it runs only where a target was reached, or a step failed.
        for step in changed[changed.index("      - id: reached\n"):].split("\n      - ")[1:]:
            with self.subTest(step=step.splitlines()[0]):
                self.assertRegex(step, r"^if: (steps\.reached\.outputs\.any == 'yes'|failure\(\))\n")
        self.assertRegex(text, r"(?m)^  schedule:$")

    def test_a_landed_push_calls_no_kit_and_every_other_run_calls_each_with_everything(self):
        text = (ROOT / ".github/workflows/kit.yml").read_text()
        jobs = dict(re.findall(r"(?m)^  ([\w-]+):\n((?:    .*\n|\n)*)", text.split("\njobs:\n", 1)[1]))
        first = jobs.pop("landed")
        self.assertIn('run: python3 .github/scripts/landed.py kit.yml >> "$GITHUB_OUTPUT"\n', first)
        self.assertIn("      commit: ${{ steps.landed.outputs.commit }}\n", first)
        self.assertIn("name: checked-against-${{ steps.against.outputs.base }}\n", first)
        self.assertIn('if [ "$(git rev-parse HEAD^1)" = "$BASE" ]; then echo "base=${BASE}"', first)
        self.assertNotIn("continue-on-error", first)
        for name, body in jobs.items():
            with self.subTest(job=name):
                if name.endswith("outcomes"):
                    # It says so where a call did not run, and is passed over only where all of them are.
                    self.assertRegex(body, r"^    needs: \[landed, ")
                    self.assertIn("    if: ${{ !cancelled() && needs.landed.outputs.commit == '' }}\n", body)
                    continue
                self.assertTrue(body.startswith("    needs: landed\n"
                                                "    if: ${{ needs.landed.outputs.commit == '' }}\n"))
                # Whatever main left red, the run that passed on the head asked it.
                self.assertIn("      dry-run: true\n" if name.startswith("train-") else "      everything: true\n", body)
        self.assertRegex(text, r"(?m)^  schedule:$")

    def test_each_workflow_asks_of_itself_and_keeps_what_it_was_checked_against(self):
        for name in ("ci", "php", "python"):
            text = (ROOT / f".github/workflows/{name}.yml").read_text()
            with self.subTest(workflow=name):
                self.assertEqual(re.findall(r"scripts/landed\.py ([\w.-]+)", text), [f"{name}.yml"])
                self.assertIn(f'run: python3 .github/scripts/landed.py {name}.yml >> "$GITHUB_OUTPUT"\n', text)
                self.assertRegex(text, r"\n          AGAIN: \$\{\{ (steps\.landed|needs\.bases)\.outputs\.again( \|\| [^}]+)? \}\}\n"
                                       r"          BASE: .*\n        run: \.github/scripts/affected\.py run ")
                self.assertIn("name: checked-against-${{ steps.against.outputs.base }}\n", text)
                self.assertIn('if [ "$(git rev-parse HEAD^1)" = "$BASE" ]; then echo "base=${BASE}"', text)
                # What a landed push does not ask again, a night does.
                self.assertRegex(text, r"(?m)^  schedule:$")


if __name__ == "__main__":
    unittest.main()
