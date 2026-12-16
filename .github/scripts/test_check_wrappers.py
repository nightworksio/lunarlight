"""What check-wrappers.py renders of lunarlight-check's wrappers: a job for
each tier of both, the released command's install left out of each, and an
expression it cannot render refused rather than run as something else:
python3 -m unittest discover .github/scripts"""
import importlib.util
import pathlib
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

    def test_each_job_runs_as_a_branch_s_first_push(self):
        _, _, variables, _ = check_wrappers.gitlab()[TIERS.index("mutants")]
        self.assertEqual((variables["CI_COMMIT_BEFORE_SHA"], variables["DEFAULT_BRANCH"]), (check_wrappers.ZEROS, "main"))
        _, _, _, steps = check_wrappers.forgejo()[TIERS.index("mutants")]
        self.assertEqual({key: steps[-1][0][key] for key in ("TIER", "BASE", "DEFAULT_BRANCH")},
                         {"TIER": "mutants", "BASE": check_wrappers.ZEROS, "DEFAULT_BRANCH": "main"})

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
