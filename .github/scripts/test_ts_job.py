"""ci.yml's ts job hands the kit each part of the packages' `check` as a
command of its test tier, which kit-run.sh runs whatever the one before it
said, so one failure does not hide the others:
python3 -m unittest discover .github/scripts"""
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
    def test_each_part_of_check_is_a_command_of_the_kit_s_test_tier(self):
        scripts = json.loads((ROOT / "packages/ts/package.json").read_text())["scripts"]
        parts = re.findall(r"pnpm run ([\w-]+)", scripts["check"])
        self.assertTrue(parts)
        steps = job("ts")
        self.assertIn("uses: ./.github/workflows/kit-ts.yml", steps)
        self.assertNotIn("run check", steps)
        block = re.search(r"^      test: \|\n((?:        .*\n)+)", steps, re.M)
        self.assertIsNotNone(block)
        commands = [line.strip() for line in block.group(1).splitlines() if not line.strip().startswith("#")]
        for part in parts:
            with self.subTest(part=part):
                self.assertTrue(any(f"pnpm --dir packages/ts run {part}" in command for command in commands))

    def test_the_kit_runs_the_test_tier_s_commands_each_after_a_failure(self):
        kit = (ROOT / ".github/workflows/kit-ts.yml").read_text()
        self.assertIn("          commands: ${{ inputs.test }}\n", kit)
        self.assertIn("kit-run", kit)


if __name__ == "__main__":
    unittest.main()
