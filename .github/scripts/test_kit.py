"""The scripts every tier of the kit shares, over histories and reports made
for the test: python3 -m unittest discover .github/scripts"""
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
REPOSITORY = "nightworksio/lunarlight"
# `gh api`, answered from JSON by the path it is given last. An answer held
# as {"pages": [...]} is a listing GitHub pages: `--paginate --slurp` reads
# every page, as one array of them, and a reader without both reads the first.
FAKE = """import json, os, sys
answers = json.loads(os.environ["FAKE_ANSWERS"])
answer = answers[sys.argv[-1]]
if isinstance(answer, dict) and "pages" in answer:
    answer = answer["pages"] if {"--paginate", "--slurp"} <= set(sys.argv[1:-1]) else answer["pages"][0]
print(json.dumps(answer))
"""
# The history is the test's own, so the person running it is not asked for
# what their git configuration asks of a commit.
ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


def script(name: str, *arguments: str, cwd: pathlib.Path, stdin: str = "", **env: str) -> subprocess.CompletedProcess:
    return subprocess.run(["bash", str(HERE / name), *arguments], cwd=cwd, input=stdin, capture_output=True,
                          text=True, check=False, env={**os.environ, **ISOLATED, **env})


def outputs(root: pathlib.Path) -> dict[str, str]:
    """What a script wrote to the step's outputs, `outputs` in `root`."""
    path = root / "outputs"
    lines = path.read_text().splitlines() if path.exists() else []
    return dict(line.split("=", 1) for line in lines)


class Scratch(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))


KITS = ["kit-rust.yml", "kit-ts.yml", "kit-php.yml"]


def kit_job(workflow: str) -> str:
    """The script of the `kit` job of a kit workflow, which finds where the
    kit is."""
    text = (ROOT / ".github/workflows" / workflow).read_text()
    job = text[text.index("\n  kit:\n"):]
    lines = job[job.index("        run: |\n"):].splitlines()[1:]
    return "\n".join(line[10:] for line in lines[:next(i for i, line in enumerate(lines)
                                                          if line and not line.startswith(" " * 10))])


class Where(Scratch):
    """The kit's actions and scripts are checked out from the repository and
    the commit the workflow was called at, which the run says, and from no
    input: an input of a run started by hand would choose the code a job
    runs where it can write the caches the default branch restores."""

    def where(self, workflow: str, referenced: list[dict]) -> subprocess.CompletedProcess:
        bin_ = self.root / "bin"
        bin_.mkdir(exist_ok=True)
        gh = bin_ / "gh"
        gh.write_text("#!/usr/bin/env bash\n"
                      '[[ "$*" == "api repos/acme/app/actions/runs/7" ]] || exit 9\n'
                      'if [[ -s down ]]; then sed -i.old 1d down; echo "{}"; exit 1; fi\n'
                      'printf %s "$RUN_JSON"\n')
        gh.chmod(0o755)
        return subprocess.run(["bash", "-c", kit_job(workflow)], cwd=self.root, capture_output=True, text=True,
                              check=False, env={**os.environ, "PATH": f"{bin_}:{os.environ['PATH']}",
                                                "RUN_JSON": json.dumps({"referenced_workflows": referenced}),
                                                "GITHUB_REPOSITORY": "acme/app", "RUN": "7", "OWN": "c0ffee",
                                                "WORKFLOW": workflow, "PAUSE": "0", "GITHUB_OUTPUT": str(self.root / "outputs")})

    def test_a_kit_the_run_lists_is_checked_out_from_where_it_lists_it(self):
        for workflow in KITS:
            with self.subTest(workflow=workflow):
                listed = {"path": f"{REPOSITORY}/.github/workflows/{workflow}@abc123", "sha": "abc123"}
                other = {"path": "acme/app/.github/workflows/build.yml@refs/heads/main", "sha": "c0ffee"}
                run = self.where(workflow, [other, listed, listed])
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertEqual(outputs(self.root), {"repository": REPOSITORY, "revision": "abc123"})
                (self.root / "outputs").unlink()

    def test_a_kit_called_from_its_own_repository_unlisted_is_the_run_s_own(self):
        run = self.where("kit-rust.yml", [])
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(outputs(self.root), {"repository": "acme/app", "revision": "c0ffee"})

    def test_a_run_the_api_fails_to_name_is_asked_for_three_times_at_most(self):
        (self.root / "down").write_text("x\n" * 2)
        self.assertEqual(self.where("kit-rust.yml", []).returncode, 0)
        self.assertEqual(outputs(self.root), {"repository": "acme/app", "revision": "c0ffee"})
        (self.root / "down").write_text("x\n" * 3)
        self.assertEqual(self.where("kit-rust.yml", []).returncode, 1)

    def test_a_kit_called_at_two_commits_is_refused(self):
        run = self.where("kit-ts.yml", [
            {"path": f"{REPOSITORY}/.github/workflows/kit-ts.yml@{sha}", "sha": sha} for sha in ["abc", "def"]])
        self.assertEqual(run.returncode, 1)
        self.assertIn("calls kit-ts.yml at more than one commit", run.stdout)
        self.assertEqual(outputs(self.root), {})

    def test_the_three_kits_find_themselves_alike(self):
        self.assertEqual(len({kit_job(workflow) for workflow in KITS}), 1)
        for workflow in KITS:
            text = (ROOT / ".github/workflows" / workflow).read_text()
            self.assertIn(f"          WORKFLOW: {workflow}\n", text)

    def test_every_job_needs_the_kit_and_checks_it_out_from_where_it_was_found(self):
        for workflow in KITS:
            with self.subTest(workflow=workflow):
                text = (ROOT / ".github/workflows" / workflow).read_text()
                self.assertNotIn("inputs.kit-", text)
                jobs = re.findall(r"^  ([a-z-]+):\n((?:    .*\n|\n)*)", text[text.index("\njobs:\n"):], re.M)
                self.assertGreater(len(jobs), 5)
                for name, job in jobs:
                    if name != "kit":
                        self.assertRegex(job, re.compile(r"^    needs: (kit|\[kit, [a-z, -]+\])$", re.M), name)
                checkouts = text.count("path: .lunarlight-kit\n")
                self.assertEqual(text.count("          repository: ${{ needs.kit.outputs.repository }}\n"
                                            "          ref: ${{ needs.kit.outputs.revision }}\n"
                                            "          path: .lunarlight-kit\n"), checkouts)
                self.assertGreater(checkouts, 0)


class Run(Scratch):
    def run_commands(self, commands: str, **env: str) -> subprocess.CompletedProcess:
        return script("kit-run.sh", cwd=self.root, COMMANDS=commands, TITLE="smoke",
                      GITHUB_STEP_SUMMARY=str(self.root / "summary"), **env)

    def test_every_command_runs_after_one_fails_and_the_run_fails(self):
        run = self.run_commands("touch one\nfalse\n\n# a comment runs nothing\n  touch two\n")
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertTrue((self.root / "one").exists() and (self.root / "two").exists())
        self.assertIn("::error::smoke: false failed", run.stdout)
        self.assertIn("smoke: 1 of 3 commands failed", run.stdout)

    def test_the_summary_names_each_command_and_how_it_ended(self):
        self.run_commands("true\necho 'a|b' > /dev/null\nfalse")
        summary = (self.root / "summary").read_text()
        self.assertIn("### smoke", summary)
        self.assertIn("| <code>true</code> | passed |", summary)
        self.assertIn("| <code>echo 'a&#124;b' &gt; /dev/null</code> | passed |", summary)
        self.assertIn("| <code>false</code> | failed |", summary)

    def test_each_line_runs_alone_and_stops_at_its_first_failure(self):
        run = self.run_commands("false; touch after\nmkdir sub; cd sub\ntouch here")
        self.assertEqual(run.returncode, 1)
        self.assertFalse((self.root / "after").exists())
        self.assertTrue((self.root / "here").exists())

    def test_a_tier_with_no_command_has_proved_nothing(self):
        run = self.run_commands("\n# only a comment\n")
        self.assertEqual(run.returncode, 1)
        self.assertIn("names no command", run.stdout)

    def test_a_variable_is_set_as_written_and_never_run(self):
        run = self.run_commands('printf %s "$GIVEN" > given', VARIABLES="GIVEN=$(touch ran) a=b\n# note\n")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual((self.root / "given").read_text(), "$(touch ran) a=b")
        self.assertFalse((self.root / "ran").exists())

    def test_a_variable_that_is_not_name_equals_value_stops_the_run(self):
        for given in ["no-equals", "1A=b", "A B=c"]:
            with self.subTest(given=given):
                run = self.run_commands("touch ran", VARIABLES=given)
                self.assertEqual(run.returncode, 2)
                self.assertFalse((self.root / "ran").exists())

    def test_a_message_s_escapes_are_written_as_escapes(self):
        run = self.run_commands("false # 100%")
        self.assertIn("::error::smoke: false # 100%25 failed", run.stdout)


class Verdict(Scratch):
    def verdict(self, steps: dict, soft: str = "false", **env: str) -> subprocess.CompletedProcess:
        return script("kit-verdict.sh", cwd=self.root, STEPS=json.dumps(steps), SOFT=soft,
                      GITHUB_OUTPUT=str(self.root / "outputs"), **env)

    def test_a_tier_whose_checks_all_passed_or_were_skipped_passes(self):
        run = self.verdict({"checks": {"outcome": "success"}, "run": {"outcome": "skipped"}})
        self.assertEqual(run.returncode, 0)
        self.assertEqual(outputs(self.root), {"outcome": "success", "failed": ""})

    def test_a_tier_with_a_failed_check_fails_naming_it(self):
        run = self.verdict({"run": {"outcome": "failure"}, "checks": {"outcome": "failure"}})
        self.assertEqual(run.returncode, 1)
        self.assertIn("::error::kit: checks run failed", run.stdout)
        self.assertEqual(outputs(self.root), {"outcome": "failure", "failed": "checks run"})

    def test_a_soft_tier_passes_and_says_which_checks_failed_and_why(self):
        run = self.verdict({"run": {"outcome": "failure"}}, soft="true", DETAIL="missed+carried")
        self.assertEqual(run.returncode, 0)
        self.assertEqual(outputs(self.root), {"outcome": "failure", "failed": "run:missed+carried"})

    def test_a_step_that_is_no_check_fails_even_a_soft_tier(self):
        run = self.verdict({"run": {"outcome": "failure"}, "setup": {"outcome": "failure"}}, soft="true")
        self.assertEqual(run.returncode, 1)
        self.assertIn("::error::kit: setup failed, which is no check of the tier", run.stdout)
        self.assertEqual(outputs(self.root), {"outcome": "failure", "failed": "run setup"})
        self.assertEqual(self.verdict({"setup": {"outcome": "failure"}}, soft="true", CHECKS="setup").returncode, 0)


class History(Scratch):
    def setUp(self):
        super().setUp()
        self.git("init", "-q", "-b", "main")
        self.commits = [self.commit(name) for name in ["a", "b", "c"]]

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True, check=True,
                              env={**os.environ, **ISOLATED}).stdout.strip()

    def commit(self, name: str, text: str = "", path: str = "") -> str:
        file = self.root / (path or name)
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text or f"{name}\n")
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", name)
        return self.git("rev-parse", "HEAD")


class Base(History):
    def base(self, event: str, **env: str) -> subprocess.CompletedProcess:
        return script("kit-base.sh", "mutants", "rust / mutants", cwd=self.root, EVENT=event,
                      GITHUB_OUTPUT=str(self.root / "outputs"), **env)

    def test_a_pull_request_is_held_against_its_base(self):
        self.base("pull_request", BASE=self.commits[0])
        self.assertEqual(outputs(self.root), {"mutants": self.commits[0]})

    def test_any_other_run_and_one_asked_for_everything_take_everything(self):
        self.base("schedule", BASE=self.commits[0])
        self.assertEqual(outputs(self.root), {"mutants": ""})
        (self.root / "outputs").unlink()
        self.base("pull_request", BASE=self.commits[0], EVERYTHING="true")
        self.assertEqual(outputs(self.root), {"mutants": ""})

    def test_a_push_is_held_against_the_green_run_of_its_caller_s_workflow(self):
        a, b, _ = self.commits
        (self.root / "fake.py").write_text(FAKE)
        answers = {
            f"repos/{REPOSITORY}/actions/workflows/ci.yml/runs?branch=main&event=push&per_page=20": {
                "workflow_runs": [{"id": 2, "head_sha": b, "head_repository": {"full_name": REPOSITORY}},
                                  {"id": 1, "head_sha": a, "head_repository": {"full_name": REPOSITORY}}]},
            f"repos/{REPOSITORY}/actions/runs/2/jobs?filter=latest&per_page=100": {"pages": [{
                "jobs": [{"name": "rust / mutants", "conclusion": "failure"},
                         {"name": "ts / mutants", "conclusion": "success"}]}]},
            f"repos/{REPOSITORY}/actions/runs/1/jobs?filter=latest&per_page=100": {"pages": [{
                "jobs": [{"name": "rust / mutants", "conclusion": "success"}]}]},
        }
        run = self.base("push", BEFORE=b, GITHUB_REPOSITORY=REPOSITORY, FAKE_ANSWERS=json.dumps(answers),
                        GREEN_BASE_API=f"{sys.executable} {self.root / 'fake.py'}",
                        WORKFLOW_REF=f"{REPOSITORY}/.github/workflows/ci.yml@refs/heads/main")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(outputs(self.root), {"mutants": a})


class Diff(History):
    def diff(self, *arguments: str, cwd: pathlib.Path | None = None, **env: str) -> subprocess.CompletedProcess:
        return script("kit-diff.sh", *arguments, cwd=cwd or self.root, RUNNER_TEMP=str(self.root), **env)

    def test_a_pull_request_s_change_starts_where_it_parts_from_its_base(self):
        a, b, _ = self.commits
        self.git("checkout", "-q", "-b", "side", a)
        self.commit("d")
        run = self.diff("from", EVENT="pull_request", BASE=b)
        self.assertEqual(run.stdout.strip(), a)

    def test_a_push_s_change_starts_at_its_base_where_the_history_holds_it(self):
        self.assertEqual(self.diff("from", EVENT="push", BASE=self.commits[1]).stdout.strip(), self.commits[1])
        gone = self.diff("from", EVENT="push", BASE="0" * 40)
        self.assertEqual(gone.stdout, "")
        self.assertIn("everything is taken", gone.stderr)
        self.assertEqual(self.diff("from", EVENT="schedule", BASE=self.commits[1]).stdout, "")

    def test_a_pull_request_without_its_base_is_refused(self):
        self.assertNotEqual(self.diff("from", EVENT="pull_request").returncode, 0)

    def test_a_base_that_starts_with_a_dash_is_never_an_option_of_git(self):
        # `git merge-base --octopus HEAD` names HEAD and passes, so a base
        # read as an option would be taken for the start of the change.
        run = self.diff("from", EVENT="pull_request", BASE="--octopus")
        self.assertNotEqual(run.returncode, 0)
        self.assertEqual(run.stdout, "")
        pushed = self.diff("in-diff", EVENT="push", BASE="--octopus")
        self.assertEqual(pushed.stdout, "")
        self.assertIn("everything is taken", pushed.stderr)

    def test_cargo_mutants_is_handed_the_diff_of_the_change(self):
        run = self.diff("in-diff", EVENT="push", BASE=self.commits[1])
        self.assertEqual(run.stdout.strip(), f"--in-diff {self.root}/kit-change.diff")
        self.assertIn("+c", (self.root / "kit-change.diff").read_text())
        self.assertEqual(self.diff("in-diff", EVENT="schedule").stdout, "")

    def test_a_project_in_a_directory_is_handed_its_own_change_named_from_there(self):
        base = self.commit("lib", "one\n", "ext/src/lib.rs")
        self.commit("lib", "one\ntwo\n", "ext/src/lib.rs")
        self.commit("other", "x\n", "other/src/lib.rs")
        run = self.diff("in-diff", cwd=self.root / "ext", EVENT="push", BASE=base)
        self.assertEqual(run.returncode, 0, run.stderr)
        diff = (self.root / "kit-change.diff").read_text()
        self.assertIn("+++ b/src/lib.rs\n", diff)
        self.assertIn("+two\n", diff)
        self.assertNotIn("other", diff)

    def test_stryker_is_handed_the_lines_each_matching_file_gains_below_this_directory(self):
        base = self.commit("lib", "one\ntwo\nthree\n", "web/src/lib.ts")
        self.commit("lib", "one\nTWO\nthree\nfour\n", "web/src/lib.ts")
        self.commit("test", "x\n", "web/test/lib.test.ts")
        run = self.diff("ranges", "^src/.*[.]ts$", cwd=self.root / "web", EVENT="push", BASE=base)
        self.assertEqual(run.stdout.strip(), "src/lib.ts:2-2,src/lib.ts:4-4")
        head = self.git("rev-parse", "HEAD")
        self.assertEqual(self.diff("ranges", "^src/", cwd=self.root / "web", EVENT="push", BASE=head).stdout.strip(),
                         "none")
        self.assertEqual(self.diff("ranges", "^src/", cwd=self.root / "web", EVENT="schedule").stdout, "")

    def test_a_diff_on_stdin_is_read_with_its_prefix_taken_off(self):
        diff = ("+++ b/web/src/a.ts\n@@ -1 +1,2 @@\n+a\n"
                "+++ b/other/src/b.ts\n@@ -1 +1 @@\n+b\n"
                "+++ b/web/src/c.ts\n@@ -3,2 +3,0 @@\n")
        run = self.diff("--ranges", "web/", "^src/.*[.]ts$", stdin=diff)
        self.assertEqual(run.stdout, "web/src/a.ts:1-2".removeprefix("web/"))


class Vectors(Scratch):
    def held(self, runner: str, component: str = "backoff", directory: pathlib.Path = ROOT / "vectors"):
        return subprocess.run([sys.executable, str(HERE / "kit-vectors.py")], capture_output=True, text=True,
                              check=False, env={**os.environ, "VECTORS_RUNNER": runner,
                                                "VECTORS_DIRECTORY": str(directory),
                                                "VECTORS_COMPONENTS": component})

    def test_a_runner_that_answers_every_case_holds(self):
        run = self.held(f"{sys.executable} {HERE / 'vector_runner.py'}")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertIn("kit-vectors: backoff: held", run.stdout)

    def test_a_runner_that_passes_over_a_case_fails_though_it_exits_with_nought(self):
        shutil.copytree(ROOT / "vectors/backoff", self.root / "backoff")
        skipping = self.root / "skipping.py"
        skipping.write_text(
            "import json, pathlib, sys\n"
            "root = pathlib.Path(sys.argv[1]) / sys.argv[2]\n"
            "for path in sorted(root.rglob('*.json'))[1:]:\n"
            "    case = path.relative_to(root).with_suffix('').as_posix()\n"
            "    print(json.dumps({'component': sys.argv[2], 'case': case, 'outcome': 'pass'}))\n")
        run = self.held(f"{sys.executable} {skipping}", directory=self.root)
        self.assertEqual(run.returncode, 1)
        self.assertIn("is not reported", run.stdout)

    def test_a_runner_that_fails_is_named_with_its_exit_status(self):
        run = self.held("false")
        self.assertEqual(run.returncode, 1)
        self.assertIn("the runner exited with 1", run.stdout)

    def test_a_run_that_names_no_runner_cannot_start(self):
        self.assertEqual(self.held("").returncode, 2)


class Coverage(Scratch):
    REPORT = """<?xml version="1.0"?><coverage><project>
<file name="src/Add.php"><line num="5" type="method" count="1"/><line num="7" type="stmt" count="3"/>
<line num="9" type="stmt" count="{count}"/></file></project></coverage>"""

    def floor(self, count: int, floor: str = "100", report: str = "") -> subprocess.CompletedProcess:
        path = self.root / "clover.xml"
        path.write_text(report or self.REPORT.format(count=count))
        return subprocess.run([sys.executable, str(HERE / "kit-coverage.py"), path.name, floor],
                              capture_output=True, text=True, check=False, cwd=self.root)

    def test_every_statement_run_meets_the_floor(self):
        run = self.floor(1)
        self.assertEqual(run.returncode, 0)
        self.assertIn("2 of 2 statements run", run.stdout)

    def test_a_statement_no_test_ran_is_named_under_the_floor(self):
        run = self.floor(0)
        self.assertEqual(run.returncode, 1)
        self.assertIn("src/Add.php:9", run.stdout)
        self.assertEqual(self.floor(0, "50").returncode, 0)

    def test_a_report_with_no_statement_proves_nothing(self):
        self.assertEqual(self.floor(0, report="<coverage><project/></coverage>").returncode, 1)

    def test_an_lcov_line_is_run_when_any_instance_runs_it(self):
        # As cargo llvm-cov names a file: from the working directory's own
        # path, which on macOS is below /private/var where the scratch's is
        # below /var.
        root = self.root.resolve()
        report = (f"SF:{root}/src/lib.rs\nDA:1,0\nDA:2,4\nDA:3,0\nend_of_record\n"
                  f"SF:{root}/src/lib.rs\nDA:1,2\nDA:3,0\nend_of_record\n")
        path = self.root / "lcov.info"
        path.write_text(report)
        run = subprocess.run([sys.executable, str(HERE / "kit-coverage.py"), str(path), "100"],
                             capture_output=True, text=True, check=False, cwd=self.root)
        self.assertEqual(run.returncode, 1)
        self.assertIn("2 of 3 lines run", run.stdout)
        self.assertIn("  src/lib.rs:3\n", run.stdout)
        self.assertNotIn("src/lib.rs:1", run.stdout)
        run = subprocess.run([sys.executable, str(HERE / "kit-coverage.py"), str(path), "66"],
                             capture_output=True, text=True, check=False, cwd=self.root)
        self.assertEqual(run.returncode, 0)

    def test_an_lcov_file_outside_the_directory_is_named_as_written(self):
        report = "SF:src/../src/lib.rs\nDA:1,0\nend_of_record\nSF:/elsewhere/lib.rs\nDA:2,0\nend_of_record\n"
        path = self.root / "lcov.info"
        path.write_text(report)
        run = subprocess.run([sys.executable, str(HERE / "kit-coverage.py"), str(path), "100"],
                             capture_output=True, text=True, check=False, cwd=self.root)
        self.assertIn("  src/lib.rs:1\n", run.stdout)
        self.assertIn("  /elsewhere/lib.rs:2\n", run.stdout)

    def test_a_report_is_read_below_the_working_directory_alone(self):
        (self.root / "reports").mkdir()
        (self.root / "reports/clover.xml").write_text(self.REPORT.format(count=1))
        (self.root / "here").mkdir()
        (self.root / "here/inside").symlink_to(self.root / "reports")
        for given in ["../reports/clover.xml", str(self.root / "reports/clover.xml"), "inside/clover.xml",
                      "reports/../../reports/clover.xml"]:
            with self.subTest(given=given):
                run = subprocess.run([sys.executable, str(HERE / "kit-coverage.py"), given, "100"],
                                     capture_output=True, text=True, check=False, cwd=self.root / "here")
                self.assertEqual(run.returncode, 2, run.stdout)
                self.assertIn("is not below the working directory", run.stderr)
        run = subprocess.run([sys.executable, str(HERE / "kit-coverage.py"), "reports/clover.xml", "100"],
                             capture_output=True, text=True, check=False, cwd=self.root)
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_an_lcov_report_with_no_line_proves_nothing(self):
        run = self.floor(0, report="TN:\nend_of_record\n")
        self.assertEqual(run.returncode, 1)
        self.assertIn("the report holds no line", run.stdout)


if __name__ == "__main__":
    unittest.main()
