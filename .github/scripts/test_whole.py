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


def parallel(job: str) -> int:
    """The max-parallel whole.yml gives `job`."""
    found = re.search(rf"^  {job}:\n(?:    .*\n|\n)*?      max-parallel: (\d+)$", WORKFLOW, re.M)
    if found is None:
        raise AssertionError(f"whole.yml gives {job} no max-parallel")
    return int(found.group(1))


class Nights(unittest.TestCase):
    def test_a_week_covers_every_shard_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day)["shards"]]
        self.assertEqual(sorted(shards), list(range(whole.SHARDS)))

    def test_a_week_covers_every_shard_of_the_extension_exactly_once(self):
        shards = [shard for day in range(7) for shard in whole.plan(day)["extension"]]
        self.assertEqual(sorted(shards), list(range(whole.EXTENSION_SHARDS)))
        self.assertEqual(whole.plan(4)["extension-total"], whole.EXTENSION_SHARDS)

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
        self.assertEqual(sorted(written), ["extension", "extension-total", "shards", "total"])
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
