"""The step outputs affected.sh writes of what a change reaches:
python3 -m unittest discover .github/scripts"""
import pathlib
import subprocess
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "affected.sh"


def outputs(reach: str) -> dict[str, str]:
    run = subprocess.run(["bash", str(SCRIPT), "--outputs", "v"], input=reach, capture_output=True, text=True,
                         check=True)
    return dict(line.split("=", 1) for line in run.stdout.splitlines())


class Outputs(unittest.TestCase):
    def test_a_reach_is_written_a_list_to_each_kind(self):
        self.assertEqual(outputs("crate lunarlight-glob\nphp glob\nts glob\nts x\nvectors glob\n"), {
            "v-everything": "false", "v-php": "glob", "v-ts": "glob x", "v-vectors": "glob"})

    def test_everything_is_said_so_and_names_nothing(self):
        self.assertEqual(outputs("everything\n"), {
            "v-everything": "true", "v-php": "", "v-ts": "", "v-vectors": ""})

    def test_a_change_that_reaches_nothing_names_nothing(self):
        self.assertEqual(outputs(""), {"v-everything": "false", "v-php": "", "v-ts": "", "v-vectors": ""})

    def test_with_no_base_everything_is_reached(self):
        run = subprocess.run(["bash", str(SCRIPT), "v"], capture_output=True, text=True, check=True,
                             env={"PATH": "/usr/bin:/bin"})
        self.assertIn("v-everything=true", run.stdout)


if __name__ == "__main__":
    unittest.main()
