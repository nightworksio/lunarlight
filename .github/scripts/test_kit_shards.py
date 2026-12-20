"""The shards kit-ts.yml runs its mutants tier in, and their one answer
(kit-shards.py), over plans and reports made for the test:
python3 -m unittest discover .github/scripts"""
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
KIT_TS = ROOT / ".github/workflows/kit-ts.yml"


def shards(*argv: str, cwd: pathlib.Path, **env: str) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, str(HERE / "kit-shards.py"), *argv], cwd=cwd, capture_output=True,
                          text=True, check=False, env=env)


def job(name: str) -> str:
    text = KIT_TS.read_text()
    found = re.search(rf"^  {name}:\n((?:    .*\n|\n)*)", text[text.index("\njobs:\n"):], re.M)
    if found is None:
        raise AssertionError(f"kit-ts.yml has no job {name}")
    return found.group(1)


class Scratch(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))


class Plan(Scratch):
    def planned(self, *argv: str) -> subprocess.CompletedProcess:
        return shards("plan", *argv, cwd=self.root, GITHUB_OUTPUT=str(self.root / "outputs"))

    def test_with_no_plan_every_shard_runs(self):
        run = self.planned("3")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual((self.root / "outputs").read_text(), "shards=[0,1,2]\n")
        self.assertIn("3 of 3 shards run", run.stdout)

    def test_a_plan_runs_the_shards_it_lists(self):
        run = self.planned("40", "[3, 17,39]")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual((self.root / "outputs").read_text(), "shards=[3,17,39]\n")

    def test_where_there_is_no_output_the_shards_are_printed(self):
        run = shards("plan", "2", cwd=self.root)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("shards=[0,1]", run.stdout)

    def test_a_plan_that_cannot_be_a_matrix_is_refused(self):
        for argv in [("0",), ("two",), ("-1",), ("3", ""), ("3", "[]"), ("3", "[3]"), ("3", "[-1]"),
                     ("3", "[1, 1]"), ("3", "[true]"), ("3", "[1.0]"), ("3", '["1"]'), ("3", "{}"),
                     ("3", "[0] [1]"), ("3", "[[0]]")]:
            with self.subTest(argv=argv):
                run = self.planned(*argv)
                self.assertEqual(run.returncode, 2, run.stdout)
                self.assertIn("kit-shards: ", run.stderr)
                self.assertFalse((self.root / "outputs").exists())

    def test_what_is_no_command_is_refused(self):
        for argv in [(), ("plan",), ("plan", "1", "[0]", "x"), ("verdict", "[0]"), ("shards", "1")]:
            with self.subTest(argv=argv):
                run = shards(*argv, cwd=self.root)
                self.assertEqual(run.returncode, 2)
                self.assertIn("usage: kit-shards.py", run.stderr)


class Verdict(Scratch):
    def reported(self, **outcomes: str) -> pathlib.Path:
        reported = self.root / "reported"
        reported.mkdir()
        for shard, outcome in outcomes.items():
            (reported / shard.removeprefix("s")).write_text(outcome)
        return reported

    def test_every_shard_that_passed_passes(self):
        run = shards("verdict", "[0,2]", str(self.reported(s0="success\n", s2="success\n", s1="failure\n")),
                     cwd=self.root)
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(run.stdout, "kit: shard 0 ended success\nkit: shard 2 ended success\n")

    def test_a_shard_that_failed_fails_the_tier_named(self):
        run = shards("verdict", "[0,1,2]", str(self.reported(s0="success\n", s1="failure\n", s2="success\n")),
                     cwd=self.root)
        self.assertEqual(run.returncode, 1)
        self.assertIn("kit: shard 1 ended failure\n", run.stdout)
        self.assertIn("::error::kit: of the shards, 1 did not pass", run.stdout)

    def test_a_shard_that_reported_nothing_fails_the_tier(self):
        run = shards("verdict", "[0,1,2]", str(self.reported(s0="success\n", s1="\n")), cwd=self.root)
        self.assertEqual(run.returncode, 1)
        self.assertIn("kit: shard 1 reported nothing\n", run.stdout)
        self.assertIn("kit: shard 2 reported nothing\n", run.stdout)
        self.assertIn("::error::kit: of the shards, 1, 2 did not pass", run.stdout)

    def test_no_report_at_all_fails_every_shard(self):
        run = shards("verdict", "[0]", str(self.root / "none"), cwd=self.root)
        self.assertEqual(run.returncode, 1)
        self.assertIn("kit: shard 0 reported nothing\n", run.stdout)

    def test_shards_that_cannot_be_read_are_refused(self):
        run = shards("verdict", "", str(self.root), cwd=self.root)
        self.assertEqual(run.returncode, 2)

    def test_reports_are_read_below_the_working_directory_alone(self):
        reported = self.reported(s0="success\n")
        (self.root / "here").mkdir()
        (self.root / "here/linked").symlink_to(reported, target_is_directory=True)
        for given in ["../reported", str(reported), "linked", "linked/../../reported"]:
            with self.subTest(given=given):
                run = shards("verdict", "[0]", given, cwd=self.root / "here")
                self.assertEqual(run.returncode, 2, run.stdout)
                self.assertIn("is not below the working directory", run.stderr)
        self.assertEqual(shards("verdict", "[0]", "reported", cwd=self.root).returncode, 0)


class Workflow(unittest.TestCase):
    def test_each_shard_runs_the_commands_with_its_index_and_the_count(self):
        shard = job("mutants-shard")
        self.assertIn("    name: mutants shard ${{ matrix.shard }}\n", shard)
        self.assertIn("        shard: ${{ fromJSON(needs.bases.outputs.shards) }}\n", shard)
        self.assertIn("      fail-fast: false\n", shard)
        self.assertIn("          SHARD: ${{ matrix.shard }}\n          SHARDS: ${{ inputs.mutants-shards }}\n", shard)
        self.assertIn("          commands: ${{ inputs.mutants }}\n", shard)
        self.assertIn("          name: ${{ inputs.caller }}-mutants-shard-${{ matrix.shard }}\n", shard)

    def test_the_plan_is_made_once_for_every_shard(self):
        bases = job("bases")
        self.assertIn("      shards: ${{ steps.shards.outputs.shards || '[0]' }}\n", bases)
        self.assertIn('kit-shards.py" plan "$SHARDS"\n', bases)
        self.assertIn('kit-shards.py" plan "$SHARDS" "$(bash -euo pipefail -c "$PLAN")"\n', bases)

    def test_the_tier_s_answer_is_every_shard_s_and_named_as_the_tier(self):
        """The green base of the tier reads `<caller> / mutants`, so the job
        that answers for every shard is named so, and runs however the
        shards ended."""
        answer = job("mutants")
        self.assertIn("    needs: [kit, bases, mutants-shard]\n", answer)
        self.assertIn("    if: ${{ always() && contains(format(' {0} ', inputs.tiers), ' mutants ') }}\n", answer)
        self.assertIn('kit-shards.py" verdict "$SHARDS" mutants-shards\n', answer)
        self.assertIn("        working-directory: ${{ runner.temp }}\n", answer)
        self.assertIn("          SHARDS: ${{ needs.bases.outputs.shards }}\n", answer)
        self.assertIn("          pattern: ${{ inputs.caller }}-mutants-shard-*\n", answer)
        self.assertIn("        if: ${{ inputs.continue-on-error && needs.mutants-shard.result != 'success' }}\n",
                      answer)


if __name__ == "__main__":
    unittest.main()
