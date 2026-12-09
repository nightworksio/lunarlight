"""The commits commits.sh builds, over a history made for the test:
python3 -m unittest discover .github/scripts"""
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "commits.sh"
# The history is the test's own, so the person running it is not asked for
# what their git configuration asks of a commit.
ISOLATED = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


class Chosen(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.root / ".github/scripts").mkdir(parents=True)
        shutil.copy(SCRIPT, self.root / ".github/scripts/commits.sh")
        self.git("init", "-q")
        self.commit({"README.md": "a"}, "base")

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True,
                              check=True, env=ISOLATED).stdout.strip()

    def commit(self, files: dict[str, str], message: str) -> str:
        for name, text in files.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text)
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", message)
        return self.git("rev-parse", "HEAD")

    def listed(self, base: str) -> list[str]:
        run = subprocess.run(["bash", str(self.root / ".github/scripts/commits.sh"), "--list", base],
                             cwd=self.root, capture_output=True, text=True, check=True, env=ISOLATED)
        return run.stdout.split()

    def test_the_commits_that_change_what_the_workspace_builds_from_are_checked_in_order(self):
        base = self.git("rev-parse", "HEAD")
        crate = self.commit({"crates/lunarlight-a/src/lib.rs": "x"}, "a crate")
        self.commit({"README.md": "b", "packages/ts/a.ts": "x"}, "the docs")
        lock = self.commit({"Cargo.lock": "x"}, "a lockfile")
        toolchain = self.commit({"rust-toolchain.toml": "x", ".cargo/config.toml": "x"}, "the toolchain")
        self.assertEqual(self.listed(base), [crate, lock, toolchain])

    def test_a_range_that_builds_nothing_lists_nothing(self):
        base = self.git("rev-parse", "HEAD")
        self.commit({"docs.md": "x"}, "the docs")
        self.assertEqual(self.listed(base), [])
        self.assertEqual(self.listed(self.git("rev-parse", "HEAD")), [])


if __name__ == "__main__":
    unittest.main()
