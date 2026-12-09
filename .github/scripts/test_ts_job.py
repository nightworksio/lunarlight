"""ci.yml's ts job runs each part of the packages' `check` as a step of its
own that runs whatever the one before it said, so one failure does not hide
the others: python3 -m unittest discover .github/scripts"""
import json
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]


def job(name: str) -> str:
    text = (ROOT / ".github/workflows/ci.yml").read_text()
    found = re.search(rf"^  {name}:\n((?:    .*\n|\n)*)", text, re.M)
    if found is None:
        raise AssertionError(f"ci.yml has no job {name}")
    return found.group(1)


class Steps(unittest.TestCase):
    def test_each_part_of_check_is_a_step_that_runs_after_a_failure(self):
        scripts = json.loads((ROOT / "packages/ts/package.json").read_text())["scripts"]
        parts = re.findall(r"pnpm run ([\w-]+)", scripts["check"])
        self.assertTrue(parts)
        steps = job("ts")
        self.assertNotIn("run check", steps)
        blocks = steps.split("\n      - ")
        for part in parts:
            with self.subTest(part=part):
                self.assertTrue(any(re.match(r"if: (\*installed|&installed .*)\n", block)
                                    and f"pnpm --dir packages/ts run {part}" in block for block in blocks))
        self.assertIn("&installed ${{ !cancelled() && steps.install.outcome == 'success' }}", steps)


if __name__ == "__main__":
    unittest.main()
