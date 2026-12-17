"""What check-wrappers.py renders of lunarlight-check's wrappers: a job for
each tier of both, in each case, the released command's install left out
of each, GitLab's rules read as GitLab reads them, and an expression or a
rule it cannot read refused rather than run as something else:
python3 -m unittest discover .github/scripts"""
import importlib.util
import os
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
            with mock.patch.object(check_wrappers, "PROJECT", source):
                checked = check_wrappers.project(pathlib.Path(made))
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


if __name__ == "__main__":
    unittest.main()
