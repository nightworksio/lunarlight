"""When the kit's smoke tier has zizmor ask GitHub: python3 -m unittest
discover .github/scripts

An advisory of an action published today is no fault of a change that brings
no action, and is the nightly run's to fail for. A change that could bring
one is asked with GitHub's answers, so what it brings fails it."""
import os
import pathlib
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".github/scripts/kit-zizmor.sh"
# A project whose workflow uses an action with an advisory, which zizmor
# finds where it may ask GitHub.
ZIZMOR = """#!/bin/sh
echo "zizmor $*"
[ "$1" = --offline ] || exit 14
"""


class Asked(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.bin = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.bin / "zizmor").write_text(ZIZMOR)
        (self.bin / "zizmor").chmod(0o755)
        self.env = {**os.environ, "PATH": f"{self.bin}:{os.environ['PATH']}", "GIT_CONFIG_GLOBAL": os.devnull,
                    "GIT_CONFIG_NOSYSTEM": "1"}
        self.git("init", "-q")
        self.base = self.change(".github/workflows/ci.yml", "src/a.rs")

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.root, env=self.env, capture_output=True, text=True,
                              check=True).stdout.strip()

    def change(self, *names: str) -> str:
        for name in names:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(path.read_text() + "x" if path.exists() else "x")
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "c")
        return self.git("rev-parse", "HEAD")

    def ran(self, *arguments: str) -> tuple[int, str]:
        run = subprocess.run(["bash", str(SCRIPT), *arguments], cwd=self.root, env=self.env, capture_output=True,
                             text=True, check=False)
        return run.returncode, run.stdout.splitlines()[-1]

    def test_a_change_that_brings_no_action_is_read_offline(self):
        self.change("src/a.rs", "docs/workflows.yml", "src/action.rs", "action.yml.md", "src/transaction.yml")
        self.assertEqual(self.ran(self.base), (0, "zizmor --offline ."))

    def test_a_change_that_could_bring_one_asks_github_and_fails_for_it(self):
        for name in (".github/workflows/ci.yml", ".github/workflows/new.yaml", ".github/actions/a/action.yml",
                     "action.yaml", "nested/action.yml", "examples/app/.github/workflows/ci.yml",
                     ".github/workflows/\u00e9.yml", '.github/workflows/a"b.yml', ".github/workflows/a\nb.yml",
                     ".github/dependabot.yml", "zizmor.yml", ".github/zizmor.yaml", ".github/tools.json"):
            with self.subTest(name=name):
                base = self.git("rev-parse", "HEAD")
                self.change("src/a.rs", name)
                self.assertEqual(self.ran(base), (14, "zizmor ."))

    def test_a_workflow_taken_away_or_renamed_is_a_change_of_one(self):
        self.git("mv", ".github/workflows/ci.yml", "ci.txt")
        self.change("src/a.rs")
        self.assertEqual(self.ran(self.base), (14, "zizmor ."))

    def test_a_run_held_against_no_change_asks_github_and_fails_for_it(self):
        self.change("src/a.rs")
        for arguments in ([], [""], ["0" * 40]):
            with self.subTest(arguments=arguments):
                self.assertEqual(self.ran(*arguments), (14, "zizmor ."))


class Workflows(unittest.TestCase):
    def test_the_smoke_tier_is_held_against_its_base_and_a_night_against_nothing(self):
        action = (ROOT / ".github/actions/kit-smoke/action.yml").read_text()
        self.assertIn('          "${KIT}/.github/scripts/kit-zizmor.sh" "$BASE"\n', action)
        self.assertIn("        BASE: ${{ inputs.base }}\n", action)
        self.assertNotRegex(action, r"(?m)^          zizmor")
        for kit in ("rust", "ts", "php"):
            text = (ROOT / f".github/workflows/kit-{kit}.yml").read_text()
            job = text[text.index("\n  smoke:\n    needs: kit\n"):]
            job = job[:job.index("      - id: run\n")]
            with self.subTest(kit=kit):
                self.assertIn("      - *history\n", job)
                self.assertIn("      actions: read\n", job)
                self.assertIn('kit-base.sh" smoke "${CALLER} / smoke"', job)
                self.assertIn("          base: ${{ steps.base.outputs.smoke }}\n", job)
        # kit-base.sh names no base on a schedule, and the gate has one.
        gate = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertRegex(gate, r"(?m)^  schedule:$")
        self.assertIn("        smoke supply-chain\n", gate)


if __name__ == "__main__":
    unittest.main()
