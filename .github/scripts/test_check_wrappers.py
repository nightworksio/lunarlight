"""What check-wrappers.py renders of lunarlight-check's wrappers: a job for
each tier of both, in each case, the released command's install left out
of each, GitLab's rules read as GitLab reads them, and an expression or a
rule it cannot read refused rather than run as something else; and each
twin of the project laid over it, run in the jobs of the tiers it breaks
and passes, each job held to how it must end:
python3 -m unittest discover .github/scripts"""
import contextlib
import importlib.util
import io
import json
import os
import subprocess
import pathlib
import re
import tempfile
import time
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("check_wrappers", HERE / "check-wrappers.py")
check_wrappers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_wrappers)

TIERS = ["smoke", "test", "coverage", "mutants", "supply-chain", "secrets"]


def scripts(steps):
    """The text of a job's scripts, whichever wrapper it is of."""
    return "\n".join(step if isinstance(step, str) else step[1] for step in steps)


class Project(unittest.TestCase):
    def test_each_file_of_a_job_s_copy_is_written_as_a_checkout_writes_it(self):
        """Every job builds into the one target. cargo-mutants --in-place
        leaves a mutant's build there, and cargo holds a source no newer
        than a build to be what was built, so a copy that kept the
        project's times would run the next job's tests on that mutant."""
        with tempfile.TemporaryDirectory() as made:
            source = pathlib.Path(made) / "source"
            (source / "src").mkdir(parents=True)
            (source / "src/lib.rs").write_text("pub fn one() -> i64 { 1 }\n")
            os.utime(source / "src/lib.rs", (1, 1))
            before = time.time() - 1
            scratch = pathlib.Path(made) / "scratch"
            scratch.mkdir()
            with mock.patch.object(check_wrappers, "PROJECT", source):
                checked = check_wrappers.project(scratch)
            self.assertGreater((checked / "src/lib.rs").stat().st_mtime, before)
            self.assertEqual((checked / "src/lib.rs").read_text(), "pub fn one() -> i64 { 1 }\n")


class Wrappers(unittest.TestCase):
    def test_each_wrapper_has_a_job_for_each_tier_without_the_release_s_install(self):
        for reader in (check_wrappers.gitlab, check_wrappers.forgejo):
            jobs = reader()
            with self.subTest(wrapper=reader.__name__):
                self.assertEqual([tier for tier, _, _, _ in jobs], TIERS)
                for _, _, _, steps in jobs:
                    text = scripts(steps)
                    self.assertNotIn("releases/download", text)
                    self.assertIn("lunarlight-check install", text)

    def test_each_job_installs_jq_before_the_tools_the_install_reads_the_pins_with(self):
        """The image both wrappers run in, rust:1, has no jq, and
        install-tool.sh reads the manifest with it."""
        for reader in (check_wrappers.gitlab, check_wrappers.forgejo):
            for tier, _, _, steps in reader():
                with self.subTest(wrapper=reader.__name__, tier=tier):
                    text = scripts(steps)
                    installs = re.search(r"apt-get install --yes jq\b", text)
                    self.assertIsNotNone(installs)
                    self.assertLess(installs.start(), text.index("lunarlight-check install"))

    def test_each_job_runs_as_a_branch_s_first_push(self):
        _, _, variables, _ = check_wrappers.gitlab()[TIERS.index("mutants")]
        self.assertEqual((variables["CI_COMMIT_BEFORE_SHA"], variables["DEFAULT_BRANCH"]), (check_wrappers.ZEROS, "main"))
        _, _, _, steps = check_wrappers.forgejo()[TIERS.index("mutants")]
        self.assertEqual({key: steps[-1][0][key] for key in ("TIER", "BASE", "DEFAULT_BRANCH")},
                         {"TIER": "mutants", "BASE": check_wrappers.ZEROS, "DEFAULT_BRANCH": "main"})

    def test_each_case_has_a_job_for_each_tier(self):
        for reader, cases in ((check_wrappers.gitlab, check_wrappers.GITLAB_CASES),
                              (check_wrappers.forgejo, check_wrappers.FORGEJO_CASES)):
            self.assertEqual(len(cases), 2)
            for case in cases:
                with self.subTest(wrapper=reader.__name__, case=case):
                    self.assertEqual([tier for tier, _, _, _ in reader(case)], TIERS)

    def test_a_change_asked_to_be_merged_is_held_against_the_default_branch_s_commit(self):
        _, _, variables, _ = check_wrappers.gitlab("a merge request")[TIERS.index("mutants")]
        self.assertEqual((variables["CI_PIPELINE_SOURCE"], variables["CI_MERGE_REQUEST_DIFF_BASE_SHA"]),
                         ("merge_request_event", check_wrappers.PARENT))
        _, _, _, steps = check_wrappers.forgejo("a pull request")[TIERS.index("mutants")]
        self.assertEqual(steps[-1][0]["BASE"], check_wrappers.PARENT)

    def test_no_job_but_mutants_reads_the_event(self):
        """So the other jobs are run in the first push alone."""
        self.assertEqual(check_wrappers.EVENTFUL, ["mutants"])
        for reader, cases in ((check_wrappers.gitlab, check_wrappers.GITLAB_CASES),
                              (check_wrappers.forgejo, check_wrappers.FORGEJO_CASES)):
            first, *others = [reader(case) for case in cases]
            for index, (tier, _, _, steps) in enumerate(first):
                if tier in check_wrappers.EVENTFUL:
                    continue
                with self.subTest(wrapper=reader.__name__, tier=tier):
                    # Forgejo's one script for every tier reads the base in
                    # the mutants tier's branch alone.
                    text = re.sub(r'(?ms)^if \[ "\$TIER" = mutants \]; then\n.*?^fi\n', "", scripts(steps))
                    self.assertNotRegex(text, r"BASE|CI_MERGE_REQUEST|CI_COMMIT_BEFORE_SHA|github\.event")
                    for other in others:
                        self.assertEqual(scripts(other[index][3]), scripts(steps))

    def test_gitlab_runs_a_merge_request_s_pipeline_and_a_branch_s_with_none_open(self):
        rules = check_wrappers.yaml.safe_load((check_wrappers.WRAPPERS / "gitlab.yml").read_text())["workflow"]["rules"]
        runs = check_wrappers.runs
        self.assertTrue(runs(rules, {"CI_PIPELINE_SOURCE": "merge_request_event"}))
        self.assertTrue(runs(rules, {"CI_PIPELINE_SOURCE": "push", "CI_COMMIT_BRANCH": "feature"}))
        self.assertFalse(runs(rules, {"CI_PIPELINE_SOURCE": "push", "CI_COMMIT_BRANCH": "feature",
                                      "CI_OPEN_MERGE_REQUESTS": "group/project!1"}))
        self.assertFalse(runs(rules, {"CI_PIPELINE_SOURCE": "push", "CI_COMMIT_TAG": "v1"}))
        for case in check_wrappers.GITLAB_CASES:
            with self.subTest(case=case):
                self.assertTrue(runs(rules, check_wrappers.GITLAB_CASES[case]))

    def test_a_rule_it_cannot_read_is_refused(self):
        with self.assertRaisesRegex(SystemExit, "cannot read: \\$CI_COMMIT_BRANCH =~ /main/"):
            check_wrappers.runs([{"if": "$CI_COMMIT_BRANCH =~ /main/"}], {})

    def test_both_wrappers_run_in_the_image_check_wrappers_runs_them_in(self):
        workflow = check_wrappers.yaml.safe_load((HERE.parents[1] / ".github/workflows/check-wrappers.yml").read_text())
        checked = workflow["jobs"]["wrappers"]["container"]["image"]
        self.assertRegex(checked, r"^rust:1@sha256:[0-9a-f]{64}$")
        gitlab = check_wrappers.yaml.safe_load((check_wrappers.WRAPPERS / "gitlab.yml").read_text())
        forgejo = check_wrappers.yaml.safe_load((check_wrappers.WRAPPERS / "forgejo.yml").read_text())
        self.assertEqual(gitlab[".lunarlight-check"]["image"], checked)
        self.assertEqual(forgejo["jobs"]["check"]["container"]["image"], checked)

    def test_an_expression_it_cannot_render_is_refused(self):
        with self.assertRaisesRegex(SystemExit, "cannot render: secrets.TOKEN"):
            check_wrappers.rendered("${{ secrets.TOKEN }}", {})

    def test_a_wrapper_that_installs_the_command_otherwise_is_refused(self):
        with self.assertRaisesRegex(SystemExit, "in no form this knows"):
            check_wrappers.without_install(["cargo install lunarlight-check"])
        for reader in (check_wrappers.gitlab, check_wrappers.forgejo):
            with mock.patch.object(check_wrappers, "INSTALL_LAST", "cp elsewhere"), \
                    self.assertRaisesRegex(SystemExit, "in no form this knows"):
                reader()


def commits(checked):
    """The subjects of the commits of the copy, the newest first."""
    return check_wrappers.git(checked, "log", "--format=%s").splitlines()


class Twins(unittest.TestCase):
    def test_a_twin_is_laid_over_the_copy_in_the_project_s_commit(self):
        """prepare.sh lays it and makes a repository of its own, which is set
        aside, so the twin is a branch's first push as the project is."""
        twin = HERE.parents[1] / "examples/ci/twins/rust/uncovered/src/lib.rs"
        with tempfile.TemporaryDirectory() as made:
            checked = check_wrappers.project(pathlib.Path(made), "uncovered")
            self.assertEqual(checked.name, "rust")
            self.assertEqual((checked / "src/lib.rs").read_text(), twin.read_text())
            self.assertEqual(commits(checked), ["the project", "the default branch"])
            self.assertEqual(check_wrappers.git(checked, "status", "--porcelain"), "")
            self.assertEqual(check_wrappers.git(checked, "show", "HEAD:src/lib.rs") + "\n", twin.read_text())

    def test_the_project_as_it_is_is_laid_with_no_twin(self):
        with tempfile.TemporaryDirectory() as made:
            checked = check_wrappers.project(pathlib.Path(made))
            self.assertEqual((checked / "src/lib.rs").read_text(),
                             (check_wrappers.PROJECT / "src/lib.rs").read_text())
            self.assertEqual(commits(checked), ["the project", "the default branch"])

    def test_a_twin_there_is_not_is_refused(self):
        with tempfile.TemporaryDirectory() as made, self.assertRaises(subprocess.CalledProcessError):
            check_wrappers.project(pathlib.Path(made), "none-such")

    def test_each_twin_is_one_kit_yml_holds_the_kit_to_as_it_is_held_here(self):
        """A twin added to the kit's Rust project, or a tier it breaks or
        passes, is run over both wrappers too."""
        workflow = check_wrappers.yaml.safe_load((HERE.parents[1] / ".github/workflows/kit.yml").read_text())
        expected = [step["env"]["EXPECTED"] for step in workflow["jobs"]["outcomes"]["steps"]
                    if "EXPECTED" in (step.get("env") or {})]
        self.assertEqual(len(expected), 1)
        found = {}
        for line in expected[0].splitlines():
            call, tier, outcome, *_ = line.split()
            if call.startswith("rust-"):
                found.setdefault(call.removeprefix("rust-"), []).append((tier, outcome))
        held = {twin: [*((tier, "success") for tier in passes), (broken, "failure")]
                for twin, (broken, _, _, _, passes) in check_wrappers.TWINS.items()}
        self.assertEqual({twin: sorted(tiers) for twin, tiers in found.items()},
                         {twin: sorted(tiers) for twin, tiers in held.items()})

    def test_each_twin_s_check_is_one_the_command_writes_saying_what_it_is_held_to(self):
        """The ids are the command's, read from its source, and the words its
        English catalog's, so a check renamed there is renamed here, or the
        run would fail for the name alone."""
        source = HERE.parents[1] / "crates/lunarlight-check/src"
        words = re.sub(r"\{\$\w+\}%", "100%", (source.parent / "messages/en.toml").read_text())
        modules = {"mutants": "mutants.rs", "coverage": "coverage.rs", "secrets": "secrets.rs", "smoke": "smoke.rs"}
        for twin, (tier, check, what, shown, _) in check_wrappers.TWINS.items():
            with self.subTest(twin=twin):
                text = (source / modules[tier]).read_text()
                self.assertRegex(text, rf'(name: |push\(){re.escape(json.dumps(check))}')
                self.assertIn(f"message = {json.dumps(what)}\n", words)
                if shown is not None:
                    self.assertIn(json.dumps(shown), text)

    def test_each_wrapper_writes_the_report_read_of_it(self):
        for reader, wrapper, written in ((check_wrappers.gitlab, "gitlab", "--code-quality gl-code-quality.json"),
                                         (check_wrappers.forgejo, "forgejo", '--sarif "${TIER}.sarif"')):
            for tier, _, _, steps in reader():
                with self.subTest(wrapper=wrapper, tier=tier):
                    self.assertIn(written, scripts(steps))
        self.assertEqual(check_wrappers.REPORTS, {"forgejo": "{tier}.sarif", "gitlab": "gl-code-quality.json"})

    def test_each_twin_runs_in_a_first_push_s_jobs_of_the_tiers_it_breaks_and_passes(self):
        jobs = [(wrapper, case, *job, "") for wrapper, reader, cases in
                (("gitlab", check_wrappers.gitlab, check_wrappers.GITLAB_CASES),
                 ("forgejo", check_wrappers.forgejo, check_wrappers.FORGEJO_CASES))
                for case in cases for job in reader(case)]
        twinned = check_wrappers.twinned(jobs)
        self.assertEqual(sorted((job[0], job[1], job[2], job[6]) for job in twinned), sorted(
            (wrapper, check_wrappers.FIRST_PUSH, tier, twin)
            for wrapper in ("gitlab", "forgejo")
            for twin, (broken, _, _, _, passes) in check_wrappers.TWINS.items()
            for tier in (broken, *passes)))
        for job in twinned:
            original = next(other for other in jobs if other[:3] == job[:3])
            self.assertEqual(job[3:6], original[3:6])

    def test_check_wrappers_runs_where_a_twin_or_what_lays_it_changes(self):
        text = (HERE.parents[1] / ".github/workflows/check-wrappers.yml").read_text()
        listed = re.search(r"(?m)^    paths: &paths\n((?:      - .*\n)+)", text).group(1)
        self.assertIn("      - examples/ci/twins/rust/**\n", listed)
        self.assertIn("      - examples/ci/prepare.sh\n", listed)


def sarif(*results):
    """A SARIF log of `results`, each a rule's id, a level and a message."""
    return json.dumps({"version": "2.1.0", "runs": [{"results": [
        {"ruleId": rule, "level": level, "message": {"text": text}} for rule, level, text in results]}]})


def code_quality(*issues):
    """GitLab's Code Quality report of `issues`, each a check's id, a
    severity and a description."""
    return json.dumps([{"check_name": check, "severity": severity, "description": text}
                       for check, severity, text in issues])


class Reports(unittest.TestCase):
    def setUp(self):
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.directory = pathlib.Path(made.name)

    def written(self, name, text):
        report = self.directory / name
        report.write_text(text)
        return report

    def test_a_sarif_log_s_errors_are_its_failures(self):
        report = self.written("mutants.sarif", sarif(("cargo-mutants", "error", "what\nmeans\nmissed: a"),
                                                     ("typos", "warning", "a warning"), ("zizmor", "none", "open")))
        self.assertEqual(check_wrappers.failures(report), [("cargo-mutants", ["what", "means", "missed: a"])])

    def test_a_code_quality_report_s_major_issues_are_its_failures(self):
        report = self.written("gl-code-quality.json", code_quality(
            ("gitleaks", "major", "what\nmeans"), ("typos", "minor", "a warning"), ("zizmor", "info", "skipped")))
        self.assertEqual(check_wrappers.failures(report), [("gitleaks", ["what", "means"])])

    def test_a_report_that_is_not_there_or_cannot_be_read_is_none(self):
        self.assertIsNone(check_wrappers.failures(self.directory / "smoke.sarif"))
        self.assertIsNone(check_wrappers.failures(self.written("smoke.sarif", "{")))
        self.assertIsNone(check_wrappers.failures(self.written("other.sarif", '{"runs": [{}]}')))
        self.assertIsNone(check_wrappers.failures(self.written("gl-code-quality.json", '[{"severity": "major"}]')))
        self.assertIsNone(check_wrappers.failures(self.written("gl-other.json", '{"issues": 1}')))

    def test_the_project_and_a_twin_s_passed_tiers_pass(self):
        missing = self.directory / "none.json"
        self.assertIsNone(check_wrappers.verdict("smoke", "", 0, missing))
        self.assertEqual(check_wrappers.verdict("smoke", "", 1, missing), "exited 1")
        self.assertIsNone(check_wrappers.verdict("test", "mutant", 0, missing))
        self.assertEqual(check_wrappers.verdict("test", "mutant", 101, missing), "exited 101")

    def test_a_twin_s_broken_tier_fails_with_its_one_check_alone(self):
        mutant = ("cargo-mutants", "major", "a mutant the tests do not catch survives\nmeans\noutput: x\nmissed: y")
        report = self.written("gl-code-quality.json", code_quality(mutant))
        self.assertIsNone(check_wrappers.verdict("mutants", "mutant", 1, report))
        self.assertEqual(check_wrappers.verdict("mutants", "mutant", 0, report),
                         "exited 0, and a check that failed exits 1")
        self.assertEqual(check_wrappers.verdict("mutants", "mutant", 2, report),
                         "exited 2, and a check that failed exits 1")
        self.assertEqual(check_wrappers.verdict("mutants", "mutant", 1, self.directory / "none.json"),
                         "wrote no report that can be read at none.json")

    def test_a_twin_s_broken_tier_that_fails_otherwise_is_told(self):
        meant = "[('cargo-mutants', 'a mutant the tests do not catch survives')]"
        other = self.written("a.json", code_quality(("cargo-mutants", "major", "cargo-mutants is on no directory")))
        self.assertEqual(check_wrappers.verdict("mutants", "mutant", 1, other),
                         f"failed [('cargo-mutants', 'cargo-mutants is on no directory')], and {meant} is meant")
        both = self.written("b.json", code_quality(
            ("cargo-mutants", "major", "a mutant the tests do not catch survives\nmissed: y"),
            ("install", "major", "a")))
        self.assertRegex(check_wrappers.verdict("mutants", "mutant", 1, both), r"^failed \[.*'install', 'a'\)\]")
        none = self.written("c.json", code_quality())
        self.assertEqual(check_wrappers.verdict("mutants", "mutant", 1, none), f"failed [], and {meant} is meant")
        unshown = self.written("d.json", code_quality(
            ("cargo-mutants", "major", "a mutant the tests do not catch survives\nmeans\noutput: missed: y")))
        self.assertEqual(check_wrappers.verdict("mutants", "mutant", 1, unshown), "failed as meant, showing no missed")

    def test_a_twin_with_no_evidence_to_show_passes_on_its_check_alone(self):
        report = self.written("secrets.sarif", sarif(("gitleaks", "error", "gitleaks finds a secret in a commit")))
        self.assertIsNone(check_wrappers.verdict("secrets", "secret", 1, report))


class Ran(unittest.TestCase):
    def test_a_job_s_steps_run_until_one_fails_and_its_code_is_told(self):
        with tempfile.TemporaryDirectory() as made:
            source = pathlib.Path(made) / "source"
            source.mkdir()
            (source / "lib.rs").write_text("")
            steps = [({}, "touch first"), ({}, "exit 3"), ({}, "touch never")]
            with mock.patch.object(check_wrappers, "PROJECT", source):
                code, copy = check_wrappers.ran(pathlib.Path(made) / "job", {}, steps, pathlib.Path(made) / "target")
                self.assertEqual((code, copy.name), (3, "source"))
                self.assertTrue((copy / "first").is_file())
                self.assertFalse((copy / "never").exists())
                code, _ = check_wrappers.ran(pathlib.Path(made) / "other", {}, steps[:1], pathlib.Path(made) / "target")
                self.assertEqual(code, 0)


class Checked(unittest.TestCase):
    """What a job is called and found to be, its lines kept off the log of the suite's own run."""

    def setUp(self):
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.enterContext(contextlib.redirect_stderr(io.StringIO()))

    def test_a_twin_s_job_runs_in_a_directory_of_its_own_and_is_held_to_its_report(self):
        job = ("forgejo", check_wrappers.FIRST_PUSH, "secrets", "lunarlight-check secrets", {}, [], "secret")
        with tempfile.TemporaryDirectory() as made:
            scratch = pathlib.Path(made)
            copy = scratch / "copy"
            copy.mkdir()
            (copy / "secrets.sarif").write_text(sarif(("gitleaks", "error", "gitleaks finds a secret in a commit")))
            with mock.patch.object(check_wrappers, "ran", return_value=(1, copy)) as ran:
                self.assertIsNone(check_wrappers.checked(job, False, scratch))
            directory, _, _, target, twin = ran.call_args.args
            self.assertEqual(directory, scratch / "forgejo/a-branchs-first-push/secret/secrets")
            self.assertEqual((target, twin), (scratch / "target", "secret"))
            with mock.patch.object(check_wrappers, "ran", return_value=(0, copy)):
                self.assertEqual(check_wrappers.checked(job, False, scratch),
                                 "forgejo: lunarlight-check secrets, as a branch's first push, over the twin secret: "
                                 "exited 0, and a check that failed exits 1")

    def test_the_project_s_job_runs_in_a_directory_of_its_own(self):
        job = ("gitlab", check_wrappers.FIRST_PUSH, "test", "lunarlight-check test", {}, ["true"], "")
        with tempfile.TemporaryDirectory() as made:
            scratch = pathlib.Path(made)
            with mock.patch.object(check_wrappers, "ran", return_value=(0, scratch)) as ran:
                self.assertIsNone(check_wrappers.checked(job, False, scratch))
            self.assertEqual(ran.call_args.args[0], scratch / "gitlab/a-branchs-first-push/as-it-is/test")
            self.assertEqual(ran.call_args.args[2], [({}, "true")])
            with mock.patch.object(check_wrappers, "ran", return_value=(1, scratch)):
                self.assertEqual(check_wrappers.checked(job, False, scratch),
                                 "gitlab: lunarlight-check test, as a branch's first push: exited 1")

    def test_the_twins_are_run_and_never_printed(self):
        for arguments, twins in ((["gitlab"], True), (["--print", "gitlab"], False)):
            with self.subTest(arguments=arguments), mock.patch.object(check_wrappers, "checked",
                                                                       return_value=None) as checked:
                self.assertEqual(check_wrappers.main(arguments), 0)
                ran = {job[6] for job, _, _ in (call.args for call in checked.call_args_list)}
                self.assertEqual(ran, {"", *check_wrappers.TWINS} if twins else {""})

    def test_a_job_that_did_not_end_as_it_must_fails_the_run(self):
        with mock.patch.object(check_wrappers, "checked", return_value="gitlab: a job: exited 1"):
            self.assertEqual(check_wrappers.main(["gitlab", "--tier", "smoke"]), 1)


if __name__ == "__main__":
    unittest.main()
