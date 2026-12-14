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


# cargo, answered by the tree it is run in: a commit holding `broken` does
# not build, one holding `interrupted` stops as a cancelled check does, and
# every other builds. Each call writes the commit it ran at to CALLS.
CARGO = """#!/bin/sh
git rev-parse HEAD >> "$CALLS"
[ ! -e interrupted ] || exit 130
[ ! -e broken ] || exit 101
"""


class Ledger(unittest.TestCase):
    """What a run hands the next through LEDGER, and that it passes no
    commit that was not built."""

    def setUp(self):
        Chosen.setUp(self)
        self.base = self.git("rev-parse", "HEAD")
        self.outside = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.outside / "bin").mkdir()
        (self.outside / "bin/cargo").write_text(CARGO)
        (self.outside / "bin/cargo").chmod(0o755)
        self.ledger = self.outside / "ledger"

    git = Chosen.git
    commit = Chosen.commit

    def run_commits(self, base: str, **env: str) -> tuple[bool, list[str], str]:
        """Whether the run passed, the commits it built and what it said."""
        calls = self.outside / "calls"
        calls.unlink(missing_ok=True)
        environment = {key: value for key, value in ISOLATED.items() if key != "RUSTFLAGS"}
        environment |= {"PATH": f"{self.outside / 'bin'}{os.pathsep}{os.environ['PATH']}",
                        "CALLS": str(calls), "LEDGER": str(self.ledger), **env}
        run = subprocess.run(["bash", str(self.root / ".github/scripts/commits.sh"), base],
                             cwd=self.root, capture_output=True, text=True, env=environment)
        built = calls.read_text().split() if calls.exists() else []
        return run.returncode == 0, built, run.stdout

    def held(self) -> list[str]:
        return self.ledger.read_text().splitlines()[1:]

    def test_a_commit_that_built_is_kept_and_one_that_did_not_is_built_and_named_again(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        broken = self.commit({"crates/a.rs": "2", "broken": ""}, "does not build")
        (self.root / "broken").unlink()
        last = self.commit({"crates/a.rs": "3"}, "builds again")
        passed, built, _ = self.run_commits(self.base)
        self.assertFalse(passed)
        self.assertEqual(built, [first, broken, last])
        self.assertEqual(self.held(), [first, last])
        passed, built, said = self.run_commits(self.base)
        self.assertFalse(passed)
        self.assertEqual(built, [broken])
        self.assertIn("does not build", said)
        self.assertIn("2 of the 3 commits built in an earlier run", said)
        self.assertEqual(self.git("rev-parse", "HEAD"), last)

    def test_a_check_cut_short_is_not_kept(self):
        cut = self.commit({"crates/a.rs": "1", "interrupted": ""}, "cut short")
        passed, built, _ = self.run_commits(self.base)
        self.assertFalse(passed)
        self.assertEqual(self.held(), [])
        self.assertEqual(self.run_commits(self.base)[1], [cut])

    def test_a_range_the_ledger_holds_whole_passes_without_a_build(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        second = self.commit({"Cargo.lock": "1"}, "builds too")
        self.assertEqual(self.run_commits(self.base)[:2], (True, [first, second]))
        self.assertEqual(self.run_commits(self.base)[:2], (True, []))

    def test_a_ledger_of_another_question_is_dropped(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        self.run_commits(self.base)
        self.assertEqual(self.run_commits(self.base, RUSTFLAGS="-D warnings")[1], [first])
        self.assertIn("RUSTFLAGS=-D warnings", self.ledger.read_text().splitlines()[0])
        self.assertEqual(self.run_commits(self.base)[1], [first])

    def test_the_ledger_keeps_the_range_alone(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        second = self.commit({"crates/a.rs": "2"}, "builds too")
        self.run_commits(self.base)
        self.assertEqual(self.held(), [first, second])
        self.assertEqual(self.run_commits(first)[1], [])
        self.assertEqual(self.held(), [second])

    def test_a_ledger_that_is_not_one_holds_nothing(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        self.ledger.write_text(f"{first}\n{first}\n")
        self.assertEqual(self.run_commits(self.base)[1], [first])

    def test_without_a_ledger_every_commit_is_built_and_none_is_kept(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        self.run_commits(self.base, LEDGER="")
        self.assertEqual(self.run_commits(self.base, LEDGER="")[1], [first])
        self.assertFalse(self.ledger.exists())


if __name__ == "__main__":
    unittest.main()
