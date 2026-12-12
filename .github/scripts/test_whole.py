"""whole.py's share of each night: python3 -m unittest discover .github/scripts

Seven nights cover every shard and every PHP job exactly once, and no night
asks for more jobs at once than whole.yml lets run."""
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
NAMES = [f"package{index}" for index in range(30)]


def parallel(job: str) -> int:
    """The max-parallel whole.yml gives `job`."""
    found = re.search(rf"^  {job}:\n(?:    .*\n|\n)*?      max-parallel: (\d+)$", WORKFLOW, re.M)
    if found is None:
        raise AssertionError(f"whole.yml gives {job} no max-parallel")
    return int(found.group(1))


class Nights(unittest.TestCase):
    def test_a_week_covers_every_shard_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day, NAMES)["shards"]]
        self.assertEqual(sorted(shards), list(range(whole.SHARDS)))

    def test_a_week_covers_every_shard_of_the_extension_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day, NAMES)["extension"]]
        self.assertEqual(sorted(shards), list(range(whole.EXTENSION_SHARDS)))
        self.assertEqual(whole.plan(4, NAMES)["extension-total"], whole.EXTENSION_SHARDS)

    def test_a_week_covers_every_php_job_exactly_once(self):
        jobs = [(job["package"], job["php"]) for day in range(7) for job in whole.plan(day, NAMES)["php"]]
        self.assertEqual(sorted(jobs), sorted((name, php) for name in NAMES for php in whole.PHP))

    def test_a_night_takes_the_indices_of_its_day(self):
        self.assertEqual(whole.plan(0, NAMES)["shards"][:3], [0, 7, 14])
        self.assertEqual(whole.plan(6, NAMES)["shards"][:3], [6, 13, 20])
        self.assertEqual(whole.plan(1, NAMES)["php"][:2],
                         [{"package": "package0", "php": "8.5"}, {"package": "package4", "php": "8.4"}])
        self.assertEqual(whole.plan(3, NAMES)["total"], whole.SHARDS)

    def test_a_day_outside_the_week_is_refused(self):
        for day in [-1, 7]:
            with self.subTest(day=day), self.assertRaises(ValueError):
                whole.plan(day, NAMES)

    def test_a_night_s_shards_run_at_once_and_its_php_jobs_in_two_waves(self):
        names = whole.packages(whole.ROOT)
        for day in range(7):
            night = whole.plan(day, names)
            with self.subTest(day=day):
                self.assertLessEqual(len(night["shards"]), parallel("mutants-whole"))
                self.assertLessEqual(len(night["extension"]), parallel("extension-whole"))
                self.assertTrue(night["php"])
                self.assertLessEqual(len(night["php"]), 2 * parallel("php-whole"))


class Packages(unittest.TestCase):
    def test_each_directory_with_a_manifest_is_a_package(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            for name in ["redact", "tools", "bytes"]:
                (root / "packages/php" / name).mkdir(parents=True)
                (root / "packages/php" / name / "composer.json").write_text("{}")
            (root / "packages/php/notes").mkdir()
            self.assertEqual(whole.packages(root), ["bytes", "redact", "tools"])

    def test_the_php_versions_are_the_ones_php_yml_runs(self):
        php = (whole.ROOT / ".github/workflows/php.yml").read_text()
        matrices = re.findall(r"^        php: (.*)$", php, re.M)
        # The packages' jobs are kit-php.yml's, which takes its versions as an input.
        matrices += re.findall(r"^      php-versions: '(.*)'$", php, re.M)
        self.assertTrue(matrices)
        self.assertEqual(set(matrices), {json.dumps(whole.PHP, separators=(", ", ": "))})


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
        self.assertEqual(sorted(written), ["extension", "extension-total", "php", "shards", "total"])
        self.assertEqual(json.loads(written["extension"]), [2])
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
