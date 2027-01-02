"""whole.py's share of each night: python3 -m unittest discover .github/scripts

Seven nights cover every shard exactly once, and no night asks for more
jobs at once than whole.yml lets run."""
import contextlib
import io
import json
import os
import pathlib
import re
import tempfile
import unittest
from unittest import mock

import whole

WORKFLOW = (whole.ROOT / ".github/workflows/whole.yml").read_text()


def job(name: str) -> str:
    """The lines whole.yml gives `name`, up to the next job."""
    found = re.search(rf"(?ms)^  {name}:\n(.*?)(?=^  \S|\Z)", WORKFLOW)
    if found is None:
        raise AssertionError(f"whole.yml has no job {name}")
    return found.group(1)


def parallel(job: str) -> int:
    """The max-parallel whole.yml gives `job`."""
    found = re.search(rf"^  {job}:\n(?:    .*\n|\n)*?      max-parallel: (\d+)$", WORKFLOW, re.M)
    if found is None:
        raise AssertionError(f"whole.yml gives {job} no max-parallel")
    return int(found.group(1))


class Days(unittest.TestCase):
    def test_every_night_names_the_day_whose_share_it_runs(self):
        # red.py and the release train (whole.yml[day=0..6]) read the day
        # from a run's name, so the name and the share are one day.
        crons = re.findall(r'(?m)^    - cron: "([^"]+)"$', WORKFLOW)
        self.assertEqual(sorted(cron.split()[4] for cron in crons), list("0123456"))
        days = re.findall(r"fromJSON\('(\{.*?\})'\)\[github\.event\.schedule\]", WORKFLOW)
        # The run's name, the share whole.py deals and the concurrency
        # group, which lets each day run beside the others.
        self.assertEqual(len(days), 3)
        self.assertEqual(len(set(days)), 1)
        self.assertRegex(WORKFLOW, r"(?m)^  group: \$\{\{ github\.workflow \}\}-\$\{\{ inputs\.day \|\| fromJSON")
        self.assertEqual(json.loads(days[0]), {cron: cron.split()[4] for cron in crons})
        self.assertRegex(WORKFLOW, r"(?m)^run-name: .*format\('whole, day \{0\}', inputs\.day \|\| fromJSON")
        self.assertIn("          DAY: ${{ inputs.day || fromJSON(", job("plan"))


class Nights(unittest.TestCase):
    def test_a_week_covers_every_shard_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day)["shards"]]
        self.assertEqual(sorted(shards), list(range(whole.SHARDS)))

    def test_a_week_covers_every_shard_of_the_extension_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day)["extension"]]
        self.assertEqual(sorted(shards), list(range(whole.EXTENSION_SHARDS)))
        self.assertEqual(whole.plan(4)["extension-total"], whole.EXTENSION_SHARDS)

    def test_a_week_covers_every_shard_of_the_wasm_glue_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day)["wasm"]]
        self.assertEqual(sorted(shards), list(range(whole.WASM_SHARDS)))
        self.assertEqual(whole.plan(4)["wasm-total"], whole.WASM_SHARDS)

    def test_a_week_covers_every_shard_of_the_typescript_packages_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day)["ts"]]
        self.assertEqual(sorted(shards), list(range(whole.TS_SHARDS)))
        self.assertEqual(whole.plan(4)["ts-total"], whole.TS_SHARDS)
        # The shards a change's mutants are cut into, whose cost is measured.
        ci = (whole.ROOT / ".github/workflows/ci.yml").read_text()
        self.assertEqual(re.findall(r"(?m)^      mutants-shards: (\d+)$", ci), [str(whole.TS_SHARDS)])
        self.assertIn("          SHARDS: ${{ needs.plan.outputs.ts-total }}\n        run: .github/scripts/ts-mutants.sh\n",
                      job("ts-whole"))

    def test_a_week_covers_every_shard_of_the_python_extension_and_each_language_exactly_once(self):
        for share, total, job_name in [("native", whole.NATIVE_SHARDS, "native-whole"),
                                       ("python", whole.PYTHON_SHARDS, "python-whole"),
                                       ("go", whole.GO_SHARDS, "go-whole"), ("jvm", whole.JVM_SHARDS, "jvm-whole")]:
            with self.subTest(share=share):
                shards = [shard for day in range(7) for shard in whole.plan(day)[share]]
                self.assertEqual(sorted(shards), list(range(total)))
                self.assertEqual(whole.plan(4)[f"{share}-total"], total)
                self.assertIn(f"${{{{ needs.plan.outputs.{share}-total }}}}", job(job_name))

    def test_a_night_takes_the_indices_of_its_day(self):
        self.assertEqual(whole.plan(0)["shards"][:3], [0, 7, 14])
        self.assertEqual(whole.plan(6)["shards"][:3], [6, 13, 20])
        self.assertEqual(whole.plan(3)["total"], whole.SHARDS)

    def test_a_day_outside_the_week_is_refused(self):
        for day in [-1, 7]:
            with self.subTest(day=day), self.assertRaises(ValueError):
                whole.plan(day)

    def test_a_night_s_shards_run_at_once(self):
        for day in range(7):
            night = whole.plan(day)
            with self.subTest(day=day):
                self.assertLessEqual(len(night["shards"]), parallel("mutants-whole"))
                self.assertLessEqual(len(night["extension"]), parallel("extension-whole"))
                self.assertLessEqual(len(night["wasm"]), parallel("wasm-whole"))
                self.assertLessEqual(len(night["ts"]), parallel("ts-whole"))
                for share in ("native", "python", "go", "jvm"):
                    self.assertLessEqual(len(night[share]), parallel(f"{share}-whole"))


class Shards(unittest.TestCase):
    # Each whole-run job is the mutants action, given the artifact its
    # proven job downloads, and repeats none of the action's steps.
    JOBS = {"mutants-whole": ("mutants", "proven"), "wasm-whole": ("mutants-wasm", "proven"),
            "extension-whole": ("extension-mutants", "extension-proven")}

    def test_each_whole_run_job_calls_the_mutants_action(self):
        for name, (artifact, proven) in self.JOBS.items():
            steps = job(name)
            with self.subTest(job=name):
                self.assertEqual(steps.count("uses: ./.github/actions/mutants "), 1)
                self.assertIn(f"          artifact: {artifact}\n", steps)
                self.assertIn(f"          pattern: {artifact.split('-wasm')[0]}-*\n", job(proven))
                self.assertRegex(job(proven), rf"needs: \[[^]]*\b{name}\b")
                for repeated in ["free-disk", "install-tool.sh", "upload-artifact", "timeout "]:
                    self.assertNotIn(repeated, steps)

    def test_the_python_extension_s_shard_is_the_mutants_action_in_its_own_workspace(self):
        steps = job("native-whole")
        self.assertEqual(steps.count("uses: ./.github/actions/mutants "), 1)
        self.assertIn("          working-directory: bindings/python\n", steps)
        self.assertIn("          artifact: native-mutants\n", steps)
        self.assertIn("          pattern: native-mutants-*\n", job("native-proven"))
        self.assertIn("          name: native-mutants-ledger-proven\n", job("native-proven"))

    def test_the_extension_s_shard_runs_in_its_own_workspace(self):
        steps = job("extension-whole")
        self.assertIn("          working-directory: bindings/php\n", steps)
        self.assertIn("          shards: ${{ needs.plan.outputs.extension-total }}\n", steps)
        self.assertIn("          shards: ${{ needs.plan.outputs.total }}\n", job("mutants-whole"))


    def test_the_glue_built_for_wasm_alone_is_mutated_by_its_own_shards_alone(self):
        # mutants.sh's host run leaves the glue .cargo/mutants-wasm.toml
        # lists out, and its wasm run takes that glue alone.
        self.assertIn("mutants.sh --host ", job("mutants-whole"))
        self.assertIn("mutants.sh --wasm ", job("wasm-whole"))
        self.assertIn("          shards: ${{ needs.plan.outputs.wasm-total }}\n", job("wasm-whole"))
        self.assertIn("uses: actions/setup-node@", job("wasm-whole"))


class Main(unittest.TestCase):
    def run_main(self, argv: list[str]) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = whole.main(argv)
        return code, out.getvalue(), err.getvalue()

    def test_the_night_is_written_to_the_step_s_outputs(self):
        with tempfile.TemporaryDirectory() as directory:
            output = pathlib.Path(directory) / "output"
            with mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(output)}):
                code, printed, _ = self.run_main(["whole.py", "2"])
            written = dict(line.split("=", 1) for line in output.read_text().splitlines())
        self.assertEqual(code, 0)
        self.assertEqual(sorted(written), ["extension", "extension-total", "go", "go-total", "jvm", "jvm-total",
                                           "native", "native-total", "python", "python-total", "shards", "total",
                                           "ts", "ts-total", "wasm", "wasm-total"])
        self.assertEqual(json.loads(written["wasm"]), [2])
        self.assertEqual(json.loads(written["extension"])[:2], [2, 9])
        self.assertEqual(json.loads(written["shards"])[:2], [2, 9])
        self.assertIn("shards=[2,9,", printed)

    def test_anything_but_a_day_is_refused(self):
        for argv in [["whole.py"], ["whole.py", "monday"], ["whole.py", "7"], ["whole.py", "1", "2"]]:
            with self.subTest(argv=argv), mock.patch.dict(os.environ, {}, clear=True):
                code, _, err = self.run_main(argv)
                self.assertEqual(code, 2)
                self.assertTrue(err)


if __name__ == "__main__":
    unittest.main()
