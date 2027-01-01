"""The ledger of a push's mutants, over histories, artifacts and shard
reports made for the test: python3 -m unittest discover .github/scripts"""
import contextlib
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
ledger = __import__("kit-ledger")

ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
LIB = "".join(f"line {number}\n" for number in range(1, 11))
# Two names as cargo-mutants 27 lists them where CARGO_TERM_COLOR is
# `always`, as it is in the kit's workflows, and the same names as `--re`
# reads them.
COLOURED = ["src/lib.rs:6:5: replace \x1b[38;5;13madd\x1b[0m \x1b[35m-> i64\x1b[0m with \x1b[33m0\x1b[0m",
            "src/lib.rs:6:7: replace \x1b[33m+\x1b[0m with \x1b[38;5;11m-\x1b[0m in \x1b[38;5;13madd\x1b[0m"]
PLAIN = ["src/lib.rs:6:5: replace add -> i64 with 0", "src/lib.rs:6:7: replace + with - in add"]
# Two mutants of files of their own, beside those of `a` and `b`.
THIRD, FOURTH = "c:1:1: z", "d:1:1: w"


def git(root: pathlib.Path, *arguments: str) -> str:
    return subprocess.run(["git", *arguments], cwd=root, capture_output=True, text=True, check=True,
                          env={**os.environ, **ISOLATED, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t",
                               "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}).stdout.strip()


def commit(root: pathlib.Path, files: dict[str, str | None]) -> str:
    for name, text in files.items():
        path = root / name
        if text is None:
            path.unlink()
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
    git(root, "add", "-A")
    git(root, "commit", "-qm", "c")
    return git(root, "rev-parse", "HEAD")


def write(path: pathlib.Path, lines: list[str]) -> pathlib.Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(f"{line}\n" for line in lines))
    return path


class Scratch(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.summary = self.root / "summary.md"
        self.enterContext(unittest.mock.patch.dict(os.environ, {"GITHUB_STEP_SUMMARY": str(self.summary)}))


class Relative(Scratch):
    def test_a_project_below_the_root_is_diffed_from_its_own_directory(self):
        git(self.root, "init", "-q")
        first = commit(self.root, {"project/src/lib.rs": "a\nc\n", "elsewhere.rs": "a\n"})
        commit(self.root, {"project/src/lib.rs": "x\nb\nc\n", "elsewhere.rs": "a\nb\n"})
        self.enterContext(contextlib.chdir(self.root / "project"))
        found = ledger.diff(first)
        self.assertIn("+++ b/src/lib.rs\n", found)
        self.assertNotIn("elsewhere", found)
        self.assertEqual(ledger.remap(["src/lib.rs:1:1: replace a", "src/lib.rs:2:1: replace c"], found),
                         ["src/lib.rs:3:1: replace c"])

    def test_a_file_that_is_no_text_leaves_the_others_read(self):
        # Git takes a file without a zero byte for text, and writes its bytes.
        git(self.root, "init", "-q")
        (self.root / "a.bin").write_bytes(b"key \xff\xfe\n")
        first = commit(self.root, {"lib.rs": "a\n"})
        (self.root / "a.bin").write_bytes(b"key \xfe\xff\n")
        commit(self.root, {"lib.rs": "b\na\n"})
        self.enterContext(contextlib.chdir(self.root))
        self.assertEqual(ledger.remap(["lib.rs:1:1: replace a"], ledger.diff(first)), ["lib.rs:2:1: replace a"])


class Remap(unittest.TestCase):
    DIFF = """diff --git a/src/a.rs b/src/a.rs
--- a/src/a.rs
+++ b/src/a.rs
@@ -2,0 +3,2 @@
+new
+new
@@ -5 +7 @@
-old
+new
@@ -8,2 +9,0 @@
-gone
-gone
diff --git a/src/gone.rs b/src/gone.rs
--- a/src/gone.rs
+++ /dev/null
@@ -1,3 +0,0 @@
-x
-y
-z
diff --git a/src/new.rs b/src/new.rs
--- /dev/null
+++ b/src/new.rs
@@ -0,0 +1 @@
+fresh
"""

    def test_a_mutant_follows_its_line_and_one_on_a_changed_line_is_dropped(self):
        listed = [f"src/a.rs:{line}:5: replace f -> u8 with 0" for line in range(1, 12)]
        self.assertEqual(ledger.remap(listed, self.DIFF), [
            "src/a.rs:1:5: replace f -> u8 with 0",
            "src/a.rs:2:5: replace f -> u8 with 0",
            "src/a.rs:5:5: replace f -> u8 with 0",
            "src/a.rs:6:5: replace f -> u8 with 0",
            "src/a.rs:8:5: replace f -> u8 with 0",
            "src/a.rs:9:5: replace f -> u8 with 0",
            "src/a.rs:10:5: replace f -> u8 with 0",
            "src/a.rs:11:5: replace f -> u8 with 0",
        ])

    def test_a_mutant_of_a_removed_file_is_dropped_and_one_of_an_untouched_file_kept(self):
        listed = ["src/gone.rs:2:1: replace g with ()", "src/other.rs:4:2: replace + with - in h"]
        self.assertEqual(ledger.remap(listed, self.DIFF), ["src/other.rs:4:2: replace + with - in h"])

    def test_a_name_that_is_no_mutant_s_cannot_be_read(self):
        with self.assertRaises(ledger.Unreadable):
            ledger.remap(["not a mutant"], self.DIFF)


class Plan(Scratch):
    def history(self) -> tuple[str, str]:
        first = commit(self.root, {"src/a.rs": LIB, "src/b.rs": LIB})
        changed = LIB.replace("line 3\n", "line 3\nadded\n").replace("line 7\n", "changed\n")
        second = commit(self.root, {"src/a.rs": changed})
        return first, second

    def setUp(self):
        super().setUp()
        git(self.root, "init", "-q")
        self.first, self.second = self.history()
        self.enterContext(contextlib.chdir(self.root))

    def ledger_of(self, backlog: list[str], proven: dict[str, list[str]] | None = None) -> pathlib.Path:
        directory = self.root / "ledger"
        write(directory / "backlog/backlog.txt", backlog)
        (directory / "backlog/commit").write_text(self.first + "\n")
        for name, (at, listed) in (proven or {}).items():
            write(directory / f"proven-{name}/proven.txt", listed)
            (directory / f"proven-{name}/commit").write_text(at)
        return directory

    def selection(self) -> tuple[list[str], list[str]]:
        out = self.root / "out"
        return ledger.names(out / "selected.txt"), ledger.names(out / "carried.txt")

    def test_the_change_comes_first_then_the_backlog_moved_to_head_up_to_the_cap(self):
        directory = self.ledger_of(["src/a.rs:2:1: replace a with 0", "src/a.rs:5:1: replace b with 0",
                                    "src/a.rs:7:1: replace c with 0", "src/b.rs:9:1: replace d with 0"])
        own = ["src/a.rs:4:1: replace new with 0", "src/a.rs:8:1: replace changed with 0"]
        every = [*own, "src/a.rs:2:1: replace a with 0", "src/a.rs:6:1: replace b with 0",
                 "src/b.rs:9:1: replace d with 0"]
        said = ledger.plan(directory, own, every, self.root / "out", cap=4)
        self.assertEqual(self.selection(), (
            [*own, "src/a.rs:2:1: replace a with 0", "src/a.rs:6:1: replace b with 0"],
            ["src/b.rs:9:1: replace d with 0"]))
        self.assertIn("2 mutants of the change, 0 of them proven by an earlier run, "
                      "and 3 of the 4 left unproven before", said)
        self.assertIn("4 taken, 1 carried", said)

    def test_what_was_proven_since_and_what_is_no_longer_made_are_dropped(self):
        directory = self.ledger_of(
            ["src/b.rs:1:1: replace kept with 0", "src/b.rs:2:1: replace proven with 0",
             "src/b.rs:3:1: replace unmade with 0"],
            {"7": (self.second, ["src/b.rs:2:1: replace proven with 0"])})
        every = ["src/b.rs:1:1: replace kept with 0", "src/b.rs:2:1: replace proven with 0"]
        ledger.plan(directory, [], every, self.root / "out")
        self.assertEqual(self.selection(), (["src/b.rs:1:1: replace kept with 0"], []))

    def test_a_coloured_list_and_backlog_are_planned_as_plain_names(self):
        coloured = [name.replace("src/lib.rs:6:", "src/b.rs:9:") for name in COLOURED]
        directory = self.ledger_of(coloured[:1])
        every = [name.replace("src/lib.rs:6:", "src/b.rs:9:") for name in PLAIN]
        ledger.plan(directory, ledger.names(write(self.root / "own.txt", COLOURED[1:])),
                    ledger.names(write(self.root / "every.txt", coloured)), self.root / "out")
        self.assertEqual(self.selection(), ([PLAIN[1], every[0]], []))

    def test_without_a_ledger_the_change_alone_is_taken_once_each(self):
        own = ["src/a.rs:4:1: replace new with 0", "src/a.rs:4:1: replace new with 0"]
        ledger.plan(self.root / "nothing", own, [], self.root / "out")
        self.assertEqual(self.selection(), (own[:1], []))

    def test_a_ledger_without_a_commit_cannot_be_read(self):
        directory = self.ledger_of(["src/b.rs:1:1: replace kept with 0"])
        (directory / "backlog/commit").unlink()
        with self.assertRaises(ledger.Unreadable):
            ledger.plan(directory, [], [], self.root / "out")

    def test_a_commit_git_does_not_know_cannot_be_read(self):
        directory = self.ledger_of(["src/b.rs:1:1: replace kept with 0"])
        (directory / "backlog/commit").write_text("0" * 40)
        self.assertEqual(ledger.main(["plan", str(directory), "own", "every", str(self.root / "out")]), 2)

    def prove(self, directory: pathlib.Path, name: str, at: str, listed: list[str], since: list[str] | None) -> None:
        write(directory / f"proven-{name}/proven.txt", listed)
        (directory / f"proven-{name}/commit").write_text(at)
        if since is not None:
            write(directory / f"proven-{name}/since.txt", since)

    def test_the_change_s_own_mutants_a_pull_request_proved_are_not_taken_again(self):
        """Run 51991295045: 4,554 mutants of the change, each proven by the runs of the pull requests that
        brought them, over a cap of 2,400, so 2,154 were carried."""
        own = [f"src/a.rs:{line}:{column}: replace x with 0" for line in range(1, 12) for column in range(1, 415)]
        own = own[:4554]
        directory = self.ledger_of([])
        said = ledger.plan(directory, own, own, self.root / "out")
        self.assertIn("2400 taken, 2154 carried", said)
        self.prove(directory, "2", self.second, own, [])
        said = ledger.plan(directory, own, own, self.root / "out")
        self.assertIn("4554 mutants of the change, 4554 of them proven by an earlier run", said)
        self.assertIn("0 taken, 0 carried", said)

    def test_a_proof_is_no_proof_of_a_mutant_changed_since_or_with_nothing_said_of_what_changed(self):
        kept, body, missed = (f"src/a.rs:{line}:1: replace f with 0" for line in (1, 2, 3))
        directory = self.ledger_of([])
        # The mutant that replaces the whole function on line 2, whose body
        # changed on another line, is among those of what changed since.
        self.prove(directory, "1", self.first, [kept, body], [body])
        ledger.plan(directory, [kept, body, missed], [kept, body, missed], self.root / "out")
        self.assertEqual(self.selection(), ([body, missed], []))
        (directory / "proven-1/since.txt").unlink()
        ledger.plan(directory, [kept, body, missed], [kept, body, missed], self.root / "out")
        self.assertEqual(self.selection(), ([kept, body, missed], []))

    def test_a_pull_request_s_proof_proves_no_mutant_what_changed_since_reaches(self):
        kept, other = "src/a.rs:1:1: replace f with 0", "src/b.rs:1:1: replace g with 0"
        directory = self.ledger_of([])
        self.prove(directory, "1", self.first, [kept, other], [])
        write(directory / "proven-1/pull", [])
        ledger.plan(directory, [kept, other], [kept, other], self.root / "out")
        self.assertEqual(self.selection(), ([kept, other], []), "what it is not told of is not proven")
        for reached, selected in [(["src/b"], [other]), (["."], [kept, other]), (["tests/"], []), ([], [])]:
            with self.subTest(reached=reached):
                write(directory / "proven-1/reached.txt", reached)
                ledger.plan(directory, [kept, other], [kept, other], self.root / "out")
                self.assertEqual(self.selection(), (selected, []))

    def test_what_one_proof_says_nothing_of_another_proves(self):
        first, second = "src/a.rs:1:1: replace f with 0", "src/a.rs:4:1: replace new with 0"
        directory = self.ledger_of([])
        self.prove(directory, "1", self.first, [first], [second])
        self.prove(directory, "2", self.second, [second], [])
        ledger.plan(directory, [first, second], [first, second], self.root / "out")
        self.assertEqual(self.selection(), ([], []))

    def test_a_commit_that_is_no_hash_is_refused_before_git_reads_it(self):
        directory = self.ledger_of(["src/b.rs:1:1: replace kept with 0"])
        for written in ["--output=/tmp/x", "HEAD", "0" * 6, "0" * 65]:
            with self.subTest(written=written):
                (directory / "backlog/commit").write_text(written)
                with self.assertRaisesRegex(ledger.Unreadable, "is not a commit's hash"):
                    ledger.plan(directory, [], [], self.root / "out")

    def test_mutants_cap_none_takes_every_one(self):
        own = [f"src/a.rs:{line}:1: replace x with 0" for line in range(1, 4)]
        write(self.root / "own.txt", own)
        one = {"MUTANTS_PER_SHARD": "1"}
        with unittest.mock.patch.object(ledger.shards, "MOST", 1), \
                unittest.mock.patch.dict(os.environ, {**one, "MUTANTS_CAP": "none"}):
            self.assertEqual(ledger.main(["plan", "nothing", "own.txt", "every.txt", "out"]), 0)
        self.assertEqual(self.selection(), (own, []))
        with unittest.mock.patch.object(ledger.shards, "MOST", 1), unittest.mock.patch.dict(os.environ, one):
            self.assertEqual(ledger.main(["plan", "nothing", "own.txt", "every.txt", "out"]), 0)
        self.assertEqual(self.selection(), (own[:1], own[1:]))

    def test_the_cap_is_what_the_shards_test(self):
        self.assertEqual(ledger.CAP, 2400)
        own = [f"src/a.rs:{line}:1: replace x with 0" for line in range(1, 41)]
        write(self.root / "own.txt", own)
        with unittest.mock.patch.dict(os.environ, {"MUTANTS_PER_SHARD": "2"}):
            self.assertEqual(ledger.main(["plan", "nothing", "own.txt", "every.txt", "out"]), 0)
        self.assertEqual(self.selection(), (own[:32], own[32:]))

    def test_a_count_a_shard_cannot_take_is_refused(self):
        write(self.root / "own.txt", ["src/a.rs:1:1: replace x with 0"])
        for given in ["0", "many", "-3"]:
            with self.subTest(given=given), unittest.mock.patch.dict(os.environ, {"MUTANTS_PER_SHARD": given}):
                self.assertEqual(ledger.main(["plan", "nothing", "own.txt", "every.txt", "out"]), 2)


class Settle(Scratch):
    def results(self, shard: int, **outcomes: list[str]) -> None:
        for kind, listed in outcomes.items():
            write(self.root / f"results/rust-mutants-shard-{shard}/{kind}.txt", listed)

    def test_every_mutant_proven_leaves_nothing_and_passes(self):
        write(self.root / "selection/selected.txt", ["a:1:1: x", "a:2:1: y"])
        self.results(0, caught=["a:1:1: x"], missed=[])
        self.results(1, unviable=["a:2:1: y"])
        out = self.root / "ledger/backlog.txt"
        with unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said:
            self.assertEqual(ledger.settle(self.root / "selection", self.root / "results", out, []), 0)
        self.assertEqual(out.read_text(), "")
        self.assertIn("2 of 2 mutants taken were proven; 0 are left", self.summary.read_text())
        self.assertNotIn("carried to the next push", self.summary.read_text())
        self.assertNotIn("::error::", said.getvalue())

    def test_what_is_missed_timed_out_unreported_or_carried_stays_and_fails(self):
        write(self.root / "selection/selected.txt", ["a:1:1: x", "a:2:1: y", "a:3:1: z", "a:4:1: w"])
        write(self.root / "selection/carried.txt", ["a:9:1: later"])
        self.results(0, caught=["a:1:1: x"], missed=["a:2:1: y"])
        self.results(1, timeout=["a:3:1: z"])
        out = self.root / "ledger/backlog.txt"
        output = self.root / "output"
        with unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said, \
                unittest.mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(output)}):
            self.assertEqual(ledger.settle(self.root / "selection", self.root / "results", out, []), 1)
        self.assertEqual(output.read_text(), "left=missed+timeout+unreported+carried\ncarried=1\nbacklog=4\n")
        self.assertEqual(ledger.names(out), ["a:2:1: y", "a:3:1: z", "a:4:1: w", "a:9:1: later"])
        self.assertIn("1 missed, 0 baseline failed, 1 timed out, 1 not reported, 1 carried", said.getvalue())
        self.assertIn("::error::mutant carried: a:9:1: later", said.getvalue())
        # How many are carried, and how many the backlog holds, is the first error.
        held = "kit-ledger: 1 mutant is carried to the next push, and the backlog holds 4 of the 2400 one push's shards test"
        errors = [line for line in said.getvalue().splitlines() if line.startswith("::error::")]
        self.assertEqual(errors[0], f"::error::{held}")
        self.assertNotIn("more than one push's shards test", said.getvalue())
        self.assertIn(f"### Mutants\n\n**{held.removeprefix('kit-ledger: ')}.**\n\n", self.summary.read_text())
        self.assertIn("| `a:4:1: w` | not reported |", self.summary.read_text())

    def test_a_mutant_of_a_run_whose_baseline_failed_is_said_to_be_left_for_it(self):
        # mutants.sh writes what such a run took to baseline-failed.txt
        # beside its outcomes, below the shard's own, and the other runs'
        # outcomes are read as ever.
        write(self.root / "selection/selected.txt", ["a:1:1: x", "b:1:1: y", THIRD])
        self.results(0, caught=["a:1:1: x"])
        write(self.root / "results/rust-mutants-shard-0/b/mutants.out/baseline-failed.txt", ["b:1:1: y"])
        out = self.root / "ledger/backlog.txt"
        output = self.root / "output"
        with unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said, \
                unittest.mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(output)}):
            self.assertEqual(ledger.settle(self.root / "selection", self.root / "results", out, []), 1)
        self.assertEqual(output.read_text(), "left=baseline+unreported\ncarried=0\nbacklog=2\n")
        self.assertEqual(ledger.names(out), ["b:1:1: y", THIRD])
        self.assertIn("1 of 3 mutants taken were proven", said.getvalue())
        self.assertIn("::error::the unmutated tree fails its tests: 1 of its mutants is left untested\n", said.getvalue())
        self.assertIn(f"::error::mutant not reported: {THIRD}", said.getvalue())

    def test_the_mutants_of_a_run_whose_baseline_failed_are_told_in_one_line(self):
        # Two shards took mutants of the run, which says the same in each,
        # and one a mutant of another run, which says nothing of its own.
        many = [f"b:{line}:1: y" for line in range(1, ledger.SHOWN + 10)]
        write(self.root / "selection/selected.txt", [*many, THIRD, FOURTH])
        why = "the unmutated tree of b fails its tests, and the job `wasm` tells which"
        for shard, taken in enumerate([many[:20], many[20:]]):
            write(self.root / f"results/rust-mutants-shard-{shard}/b/mutants.out/baseline-failed.txt", taken)
        # One that no run's list names is not told of.
        told = [f"{why}\t{name}" for name in [*many, "b:9999:1: y"]]
        write(self.root / "results/rust-mutants-shard-0/c/mutants.out/baseline-failed.txt", [THIRD])
        self.results(2, missed=[FOURTH])
        out = self.root / "ledger/backlog.txt"
        with unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said:
            self.assertEqual(ledger.settle(self.root / "selection", self.root / "results", out, told), 1)
        errors = [line for line in said.getvalue().splitlines() if line.startswith("::error::")]
        self.assertEqual(errors, [f"::error::kit-ledger: 0 mutants are carried to the next push, and the backlog holds "
                                  f"{len(many) + 2} of the 2400 one push's shards test",
                                  f"::error::{why}: {len(many)} of its mutants are left untested",
                                  "::error::the unmutated tree fails its tests: 1 of its mutants is left untested",
                                  f"::error::mutant missed: {FOURTH}"])
        self.assertEqual(ledger.names(out), [*many, THIRD, FOURTH], "each is left for the next push")
        self.assertIn(f"| {why}: {len(many)} of its mutants are left untested | baseline failed |",
                      self.summary.read_text())
        self.assertNotIn("in the ledger artifact", self.summary.read_text())

    def test_a_backlog_larger_than_one_push_takes_is_an_error_of_its_own(self):
        write(self.root / "selection/selected.txt", ["a:1:1: x", "a:2:1: y"])
        write(self.root / "selection/carried.txt", ["a:9:1: later"])
        self.results(0, missed=["a:1:1: x", "a:2:1: y"])
        for cap, over in [(2, True), (3, False)]:
            with self.subTest(cap=cap), unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said:
                self.summary.unlink(missing_ok=True)
                self.assertEqual(ledger.settle(self.root / "selection", self.root / "results", self.root / "b.txt", [],
                                               cap), 1)
                self.assertIn(f"backlog holds 3 of the {cap} one push's shards test", said.getvalue())
                self.assertEqual("::error::kit-ledger: the backlog holds more than one push's shards test, so no push "
                                 "proves it all; it shrinks only where pushes bring fewer than 2 mutants, or more "
                                 "shards run\n" in said.getvalue(), over)
                self.assertEqual(", more than a push proves.**" in self.summary.read_text(), over)

    def test_the_backlog_is_held_to_what_the_shards_test_as_mutants_per_shard_says(self):
        write(self.root / "selection/carried.txt", ["a:9:1: later"])
        call = ["settle", *(str(self.root / each) for each in ("selection", "results", "ledger/backlog.txt"))]
        with unittest.mock.patch("sys.stdin", io.StringIO("")), \
                unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said, \
                unittest.mock.patch.dict(os.environ, {"MUTANTS_PER_SHARD": "3"}):
            self.assertEqual(ledger.main(call), 1)
        self.assertIn("the backlog holds 1 of the 48 one push's shards test", said.getvalue())

    def test_what_the_runs_say_is_read_from_standard_input(self):
        write(self.root / "selection/selected.txt", [THIRD])
        write(self.root / "results/rust-mutants-shard-0/c/mutants.out/baseline-failed.txt", [THIRD])
        call = ["settle", *(str(self.root / each) for each in ("selection", "results", "ledger/backlog.txt"))]
        with unittest.mock.patch("sys.stdin", io.StringIO(f"c does not build\t{THIRD}\n")), \
                unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said:
            self.assertEqual(ledger.main(call), 1)
        self.assertIn("::error::c does not build: 1 of its mutants is left untested\n", said.getvalue())

    def test_a_coloured_selection_is_proven_by_the_plain_names_a_shard_reports(self):
        write(self.root / "selection/selected.txt", COLOURED)
        self.results(0, caught=PLAIN[:1], missed=PLAIN[1:])
        out = self.root / "ledger/backlog.txt"
        with unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said:
            self.assertEqual(ledger.settle(self.root / "selection", self.root / "results", out, []), 1)
        self.assertEqual(ledger.names(out), PLAIN[1:])
        self.assertIn("1 missed, 0 baseline failed, 0 timed out, 0 not reported", said.getvalue())

    def test_a_long_backlog_names_the_first_and_counts_the_rest(self):
        listed = [f"a:{line}:1: x" for line in range(1, ledger.SHOWN + 3)]
        write(self.root / "selection/carried.txt", listed)
        with unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said:
            ledger.settle(self.root / "selection", self.root / "results", self.root / "backlog.txt", [])
        self.assertEqual(said.getvalue().count("::error::mutant carried"), ledger.SHOWN)
        self.assertIn("::error::2 more mutants are left unproven", said.getvalue())
        self.assertIn(f"::error::kit-ledger: {ledger.SHOWN + 2} mutants are carried to the next push, and the backlog "
                      f"holds {ledger.SHOWN + 2} of the 2400", said.getvalue())
        self.assertIn("And 2 more, in the ledger artifact.", self.summary.read_text())

    def test_proven_is_what_was_caught_or_unviable(self):
        self.results(0, caught=["a:1:1: x"], missed=["a:2:1: y"])
        self.results(1, unviable=["a:3:1: z"])
        out = self.root / "proven/proven.txt"
        self.assertEqual(ledger.main(["proven", str(self.root / "results"), str(out)]), 0)
        self.assertEqual(ledger.names(out), ["a:1:1: x", "a:3:1: z"])

    def test_a_wrong_call_says_how_to_call_it(self):
        with unittest.mock.patch("sys.stderr", new_callable=io.StringIO) as said:
            self.assertEqual(ledger.main(["settle"]), 2)
        self.assertIn("kit-ledger.py plan", said.getvalue())


class Regexes(unittest.TestCase):
    def test_each_pattern_matches_its_names_whole_and_no_other(self):
        listed = ["src/a.rs:6:7: replace + with * in add", "src/b.rs:1:1: replace f -> Option<(u8, &str)> with None",
                  "src/c.rs:2:3: replace a.b() [x] {y} ^$ | #~ with ()"]
        [pattern] = ledger.regexes(listed)
        for name in listed:
            self.assertTrue(re.fullmatch(pattern, name), name)
        self.assertIsNone(re.search(pattern, "src/a.rs:6:7: replace + with * in add2"))
        self.assertIsNone(re.search(pattern, "xsrc/a.rs:6:7: replace + with * in add"))

    def test_a_hundred_names_to_a_pattern(self):
        patterns = ledger.regexes([f"a:{line}:1: x" for line in range(1, 251)])
        self.assertEqual(len(patterns), 3)
        self.assertEqual(patterns[2].count("|"), 49)


class Lines(Scratch):
    def setUp(self):
        super().setUp()
        self.enterContext(contextlib.chdir(self.root))
        write(self.root / "src/a.rs", [f"a {number}" for number in range(1, 11)])
        write(self.root / "src/b.rs", ["b 1", "  b 2"])

    def test_each_named_line_is_added_as_the_file_has_it(self):
        found = ledger.lines(["src/b.rs:2:3: replace x with 0", "src/a.rs:3:1: replace + with -",
                              "src/a.rs:4:2: delete field f from struct Self expression in g",
                              "src/a.rs:3:5: replace * with +", "src/a.rs:9:1: replace y with 1"])
        self.assertEqual(found, "--- a/src/a.rs\n+++ b/src/a.rs\n"
                                "@@ -2,0 +3,2 @@\n+a 3\n+a 4\n"
                                "@@ -6,0 +9,1 @@\n+a 9\n"
                                "--- a/src/b.rs\n+++ b/src/b.rs\n"
                                "@@ -1,0 +2,1 @@\n+  b 2\n")
        self.assertEqual(ledger.hunks(found), {"src/a.rs": [(2, 0, 2), (6, 0, 1)], "src/b.rs": [(1, 0, 1)]})

    def test_the_first_line_and_a_line_with_no_newline_are_added(self):
        (self.root / "src/c.rs").write_text("c 1\nc 2")
        self.assertEqual(ledger.lines(["src/c.rs:1:1: x", "src/c.rs:2:1: y"]),
                         "--- a/src/c.rs\n+++ b/src/c.rs\n@@ -0,0 +1,2 @@\n+c 1\n+c 2\n")

    def test_a_name_on_no_line_of_its_file_or_no_name_is_refused(self):
        for listed in [["src/b.rs:3:1: x"], ["src/b.rs:0:1: x"], ["no name"]]:
            with self.assertRaises(ledger.Unreadable):
                ledger.lines(listed)

    def test_it_writes_the_diff_of_a_list_or_exits_2(self):
        write(self.root / "selected.txt", COLOURED)
        write(self.root / "src/lib.rs", [f"line {number}" for number in range(1, 8)])
        with contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(ledger.main(["lines", "selected.txt"]), 0)
        self.assertEqual(said.getvalue(), "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -5,0 +6,1 @@\n+line 6\n")
        write(self.root / "gone.txt", ["src/gone.rs:1:1: x"])
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(ledger.main(["lines", "gone.txt"]), 2)


class Mutants(Scratch):
    def run_with(self, *command: str, **env: str) -> subprocess.CompletedProcess:
        return subprocess.run(["bash", str(HERE / "kit-mutants.sh"), *command], cwd=self.root,
                              capture_output=True, text=True, check=False,
                              env={**os.environ, **ISOLATED, "RUNNER_TEMP": str(self.root), **env})

    def test_the_names_selected_are_handed_on_as_patterns_and_their_lines(self):
        write(self.root / "a", ["fn a() {}"])
        selected = write(self.root / "selected.txt", ["a:1:1: x + y"])
        run = self.run_with("printf", "%s\\n", "--list", MUTANTS_SELECTED=str(selected))
        self.assertEqual(run.returncode, 0, run.stderr)
        [listed, flag, pattern, in_diff, diff] = run.stdout.splitlines()
        self.assertEqual([listed, flag, pattern, in_diff], ["--list", "--re", r"^(?:a:1:1: x \+ y)$", "--in-diff"])
        self.assertEqual(pathlib.Path(diff).read_text(), "--- a/a\n+++ b/a\n@@ -0,0 +1,1 @@\n+fn a() {}\n")

    def test_a_coloured_selection_is_handed_on_as_patterns_of_the_plain_names(self):
        write(self.root / "src/lib.rs", [f"line {number}" for number in range(1, 8)])
        selected = write(self.root / "selected.txt", COLOURED)
        run = self.run_with("printf", "%s\\n", MUTANTS_SELECTED=str(selected))
        self.assertEqual(run.returncode, 0, run.stderr)
        [flag, pattern, in_diff, diff] = run.stdout.splitlines()
        self.assertEqual((flag, in_diff), ("--re", "--in-diff"))
        for name in PLAIN:
            self.assertTrue(re.fullmatch(pattern, name), name)
        self.assertIn("+++ b/src/lib.rs\n", pathlib.Path(diff).read_text())

    def test_a_name_whose_line_cannot_be_read_runs_nothing(self):
        selected = write(self.root / "selected.txt", ["gone.rs:1:1: x"])
        run = self.run_with("printf", "ran", MUTANTS_SELECTED=str(selected))
        self.assertNotEqual(run.returncode, 0)
        self.assertEqual(run.stdout, "")

    def test_none_selected_runs_nothing(self):
        selected = write(self.root / "selected.txt", [])
        run = self.run_with("false", MUTANTS_SELECTED=str(selected))
        self.assertEqual(run.returncode, 0)
        self.assertIn("no mutant is taken", run.stderr)

    def test_without_a_selection_the_change_is_handed_on(self):
        git(self.root, "init", "-q")
        base = commit(self.root, {"a.rs": LIB})
        commit(self.root, {"a.rs": LIB + "more\n"})
        run = self.run_with("printf", "%s\\n", EVENT="push", BASE=base, RUNNER_TEMP=str(self.root))
        self.assertEqual(run.stdout.splitlines(), ["--in-diff", str(self.root / "kit-change.diff")])
        self.assertEqual(self.run_with("printf", "%s", EVENT="everything").stdout, "")

    def test_with_no_command_it_says_how_to_call_it(self):
        self.assertEqual(self.run_with().returncode, 2)


class Api(Scratch):
    """kit-ledger.sh over a fake API, which answers the listing of each name
    and the zip of each artifact."""

    def setUp(self):
        super().setUp()
        self.repository = self.root / "repository"
        self.repository.mkdir()
        git(self.repository, "init", "-q")
        self.old = commit(self.repository, {"a": "1"})
        self.new = commit(self.repository, {"a": "2"})
        self.answers: dict[str, str] = {}
        self.branches = ""
        self.fake = self.root / "fake.py"
        self.fake.write_text("import json, os, pathlib, sys\n"
                             "down = pathlib.Path(__file__).with_name('down')\n"
                             "if down.exists() and (left := int(down.read_text())):\n"
                             "    down.write_text(str(left - 1))\n"
                             "    sys.exit('{\"message\": \"Server Error\"}')\n"
                             "answers = json.loads(open(os.environ['FAKE']).read())\n"
                             "found = bytes.fromhex(answers[sys.argv[-1]])\n"
                             "pages = {'--paginate', '--slurp'} <= set(sys.argv[1:-1])\n"
                             "sys.stdout.buffer.write(b'[' + found + b']' if pages else found)\n")
        for name in ("proven", "checked", "pull"):
            self.listing(f"rust-mutants-ledger-{name}", [])

    def artifact(self, id_: int, sha: str, created: str, files: dict[str, str], branch: str = "main",
                 fork: bool = False, expired: bool = False) -> dict:
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w") as archive:
            for name, text in files.items():
                archive.writestr(name, text)
        self.answers[f"repos/o/r/actions/artifacts/{id_}/zip"] = buffer.getvalue().hex()
        return {"id": id_, "expired": expired, "created_at": created,
                "workflow_run": {"head_branch": branch, "head_sha": sha, "repository_id": 1,
                                 "head_repository_id": 2 if fork else 1}}

    def listing(self, name: str, artifacts: list[dict]) -> None:
        self.answers[f"repos/o/r/actions/artifacts?name={name}&per_page=100"] = \
            json.dumps({"artifacts": artifacts}).encode().hex()

    def fetch(self, **more) -> subprocess.CompletedProcess:
        answers = self.root / "answers.json"
        answers.write_text(json.dumps(self.answers))
        output = self.root / "output"
        output.unlink(missing_ok=True)
        return subprocess.run(["bash", str(HERE / "kit-ledger.sh"), "rust-mutants-ledger", str(self.root / "ledger")],
                              cwd=self.repository, capture_output=True, text=True, check=False,
                              env={**os.environ, **ISOLATED, "FAKE": str(answers), "GITHUB_REPOSITORY": "o/r",
                                   "KIT_LEDGER_API": f"{sys.executable} {self.fake}", "GITHUB_OUTPUT": str(output),
                                   "BRANCHES": self.branches, "PAUSE": "0", **more})

    def base(self) -> str:
        return (self.root / "output").read_text().strip()

    def proofs(self) -> list[str]:
        return sorted(path.name for path in (self.root / "ledger").glob("proven-*"))


class Fetch(Api):
    """kit-ledger.sh over the ledgers of pushes."""

    def test_the_newest_backlog_head_holds_and_what_was_proven_after_it(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": "old\n"}),
            self.artifact(2, "f" * 40, "2026-12-03T00:00:00Z", {"backlog.txt": "elsewhere\n"}),
            self.artifact(3, self.new, "2026-12-02T00:00:00Z", {"backlog.txt": "new\n"}),
            self.artifact(4, self.new, "2026-12-04T00:00:00Z", {"backlog.txt": "fork\n"}, fork=True),
            self.artifact(5, self.new, "2026-12-04T00:00:00Z", {"backlog.txt": "branch\n"}, branch="topic"),
            self.artifact(6, self.new, "2026-12-04T00:00:00Z", {"backlog.txt": "expired\n"}, expired=True)])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(7, self.old, "2026-12-01T12:00:00Z", {"proven.txt": "before\n"}),
            self.artifact(8, self.old, "2026-12-02T12:00:00Z", {"proven.txt": "after\n"})])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.base(), f"base={self.new}")
        ledger_ = self.root / "ledger"
        self.assertEqual((ledger_ / "backlog/backlog.txt").read_text(), "new\n")
        self.assertEqual((ledger_ / "backlog/commit").read_text().strip(), self.new)
        self.assertEqual([path.name for path in ledger_.glob("proven-*")], ["proven-8"])
        self.assertEqual((ledger_ / "proven-8/commit").read_text().strip(), self.old)

    def test_the_branch_pushed_to_and_the_default_branch_are_read_as_one_history(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": "main\n"}),
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"backlog.txt": "staging\n"}, branch="staging"),
            self.artifact(3, self.new, "2026-12-03T00:00:00Z", {"backlog.txt": "topic\n"}, branch="topic")])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(4, self.old, "2026-12-02T12:00:00Z", {"proven.txt": "nightly\n"})])
        self.branches = "staging main"
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(self.base(), f"base={self.new}")
        self.assertEqual((self.root / "ledger/backlog/backlog.txt").read_text(), "staging\n")
        self.assertEqual([path.name for path in (self.root / "ledger").glob("proven-*")], ["proven-4"])
        # Main alone, as where BRANCHES is unset, reads none of staging's.
        self.branches = "main"
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(self.base(), f"base={self.old}")

    def test_an_answer_the_api_fails_to_give_is_asked_for_again(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.new, "2026-12-01T00:00:00Z", {"backlog.txt": "kept\n"})])
        (self.root / "down").write_text("2")
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual((self.root / "ledger/backlog/backlog.txt").read_text(), "kept\n")

    def test_a_pull_request_s_proof_of_a_commit_after_the_backlog_s_counts_whenever_it_was_made(self):
        """Runs 51979504522 and 51991295045: the pull requests' runs proved every mutant of their heads before
        the pushes that landed them, so before and after the backlog both, and on branches of their own."""
        landed = commit(self.repository, {"a": "3"})
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.new, "2026-12-26T01:32:10Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-checked", [
            self.artifact(2, landed, "2026-12-26T18:00:00Z", {"proven.txt": "after\n"}, branch="integration/a"),
            self.artifact(3, landed, "2026-12-25T18:00:00Z", {"proven.txt": "before\n"}, branch="integration/b"),
            self.artifact(4, landed, "2026-12-26T18:00:00Z", {"proven.txt": "fork\n"}, branch="topic", fork=True),
            self.artifact(5, "f" * 40, "2026-12-26T18:00:00Z", {"proven.txt": "elsewhere\n"}, branch="topic"),
            self.artifact(6, landed, "2026-12-26T18:00:00Z", {"proven.txt": "gone\n"}, branch="topic", expired=True),
            # Of the backlog's own commit or one before it: the backlog was
            # made with it, so a mutant it holds was missed since.
            self.artifact(7, self.new, "2026-12-26T01:00:00Z", {"proven.txt": "same\n"}, branch="topic"),
            self.artifact(8, self.old, "2026-12-26T01:00:00Z", {"proven.txt": "old\n"}, branch="topic"),
            self.artifact(9, self.new, "2026-12-26T02:00:00Z", {"proven.txt": "again\n"}, branch="topic")])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.base(), f"base={self.new}")
        self.assertEqual(self.proofs(), ["proven-2", "proven-3", "proven-9"])
        self.assertEqual((self.root / "ledger/proven-3/commit").read_text().strip(), landed)

    def test_a_proof_under_the_nightly_s_name_is_read_of_the_pushed_branches_alone(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"}, branch="topic"),
            self.artifact(3, self.new, "2026-11-30T00:00:00Z", {"proven.txt": "x\n"})])
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(self.proofs(), ["proven-3"])

    def test_without_a_backlog_the_proofs_after_the_fallback_count(self):
        self.listing("rust-mutants-ledger", [])
        self.listing("rust-mutants-ledger-checked", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"}, branch="topic"),
            self.artifact(3, self.old, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"}, branch="topic")])
        self.assertEqual(self.fetch(FALLBACK=self.old).returncode, 0)
        self.assertEqual(self.base(), "base=")
        self.assertEqual(self.proofs(), ["proven-2"])

    def test_without_a_backlog_or_a_fallback_no_proof_counts(self):
        self.listing("rust-mutants-ledger", [])
        self.listing("rust-mutants-ledger-checked", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"}, branch="topic")])
        self.assertEqual(self.fetch(FALLBACK="").returncode, 0)
        self.assertEqual(self.proofs(), [])

    def test_without_a_backlog_head_holds_there_is_no_base(self):
        self.listing("rust-mutants-ledger", [self.artifact(2, "f" * 40, "2026-12-03T00:00:00Z", {"backlog.txt": ""})])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.base(), "base=")
        self.assertIn("no push to main kept a ledger", run.stdout)
        self.assertFalse((self.root / "ledger/backlog").exists())


class Pull(Api):
    """kit-ledger.sh over the earlier runs of a pull request, whose base is
    `new` and whose branch has the commits `first` and `second`."""

    NAME = "rust-mutants-ledger-pull"

    def setUp(self):
        super().setUp()
        git(self.repository, "checkout", "-q", "-b", "topic", self.old)
        self.first = commit(self.repository, {"b": "1"})
        self.second = commit(self.repository, {"b": "2"})
        # No branch holds the merge an earlier run checked.
        self.earlier = self.merge(self.new, self.first)
        git(self.repository, "checkout", "-q", "--detach", self.merge(self.new, self.second))

    def merge(self, *parents: str, tree: str = "", told: list[str] | None = None) -> str:
        """A commit of `parents`, by default of the tree of their merge, whose parents the API tells."""
        tree = tree or git(self.repository, "merge-tree", "--write-tree", *parents[:2])
        made = git(self.repository, "commit-tree", tree, "-m", "m", *(word for each in parents for word in ("-p", each)))
        self.tell(made, list(parents) if told is None else told)
        return made

    def tell(self, made: str, parents: list[str]) -> None:
        self.answers[f"repos/o/r/git/commits/{made}"] = json.dumps({"parents": [{"sha": each} for each in parents]}).encode().hex()

    def proof(self, id_: int, head: str, checked: str | None, run: int = 1, **more) -> dict:
        files = {"proven.txt": "a:1:1: x\n", **({} if checked is None else {"checked": checked + "\n"})}
        found = self.artifact(id_, head, f"2026-12-{id_:02}T00:00:00Z", {**files, "reached.txt": "", "since.txt": ""},
                              **{"branch": "topic", **more})
        found["workflow_run"]["id"] = run
        return found

    def pull(self, **more) -> subprocess.CompletedProcess:
        run = self.fetch(**{"PULL_HEAD": self.second, "PULL_BRANCH": "topic", "GITHUB_RUN_ID": "9", **more})
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.base(), "base=")
        return run

    def test_every_run_of_the_branch_s_history_is_taken_at_the_merge_it_checked(self):
        last = self.merge(self.new, self.second)
        self.listing(self.NAME, [
            self.proof(1, self.first, self.earlier), self.proof(2, self.second, last),
            self.proof(3, self.first, self.earlier, fork=True), self.proof(4, self.first, self.earlier, branch="other"),
            self.proof(5, self.first, self.earlier, expired=True), self.proof(6, self.second, last, run=9)])
        self.pull()
        self.assertEqual(self.proofs(), ["proven-1", "proven-2"])
        directory = self.root / "ledger/proven-1"
        self.assertEqual((directory / "commit").read_text(), self.earlier + "\n")
        # What the artifact itself says of what changed since is not read.
        self.assertEqual(sorted(path.name for path in directory.iterdir()), ["checked", "commit", "proven.txt", "pull"])

    def test_the_newest_are_taken_up_to_the_most(self):
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier),
                                 self.proof(2, self.second, self.merge(self.new, self.second))])
        self.pull(MOST="1")
        self.assertEqual(self.proofs(), ["proven-2"])

    def test_a_run_of_a_commit_a_forced_push_dropped_proves_nothing(self):
        git(self.repository, "checkout", "-q", "-b", "dropped", self.first)
        dropped = commit(self.repository, {".github/scripts/kit-ledger.py": "forged"})
        self.listing(self.NAME, [self.proof(1, dropped, self.merge(self.new, dropped)),
                                 self.proof(2, "f" * 40, self.earlier)])
        self.assertIn("kit-ledger: 0 earlier runs", self.pull().stdout)
        self.assertEqual(self.proofs(), [])

    def test_a_commit_that_is_not_the_run_s_own_merge_proves_nothing(self):
        tree = git(self.repository, "rev-parse", f"{self.second}^{{tree}}")
        git(self.repository, "checkout", "-q", "-b", "elsewhere", self.old)
        elsewhere = commit(self.repository, {"c": "1"})
        git(self.repository, "checkout", "-q", "--detach", self.merge(self.new, self.second))
        said = {"another run's merge": self.merge(self.new, self.second), "the head itself": self.first,
                "a tree that is not the merge's": self.merge(self.new, self.first, tree=tree),
                "a base no history here holds": self.merge(elsewhere, self.first),
                "a third parent": self.merge(self.new, self.first, self.old),
                "parents the API tells otherwise": self.merge(self.new, self.first, told=[self.new, self.second]),
                "an option": "--upload-pack=x", "nothing": None, "what nobody has": "e" * 40}
        self.tell(self.first, [self.old])
        self.tell("e" * 40, [self.new, self.first])
        for why, checked in said.items():
            with self.subTest(why):
                self.listing(self.NAME, [self.proof(1, self.first, checked)])
                self.assertIn("names no merge it is known to have checked", self.pull().stdout)
                self.assertEqual(self.proofs(), [])

    def test_a_merge_no_branch_holds_is_asked_of_the_remote(self):
        remote = self.root / "remote"
        git(self.repository, "branch", "-q", "kept", self.earlier)
        subprocess.run(["git", "clone", "-q", "--no-local", str(self.repository), str(remote)], check=True,
                       env={**os.environ, **ISOLATED})
        fresh = self.root / "fresh"
        git(self.repository, "branch", "-q", "-D", "kept")
        subprocess.run(["git", "clone", "-q", "--no-local", str(self.repository), str(fresh)], check=True,
                       env={**os.environ, **ISOLATED})
        git(fresh, "remote", "set-url", "origin", str(remote))
        self.assertNotEqual(subprocess.run(["git", "cat-file", "-e", self.earlier], cwd=fresh, capture_output=True,
                                           check=False).returncode, 0)
        self.repository = fresh
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
        self.pull()
        self.assertEqual(self.proofs(), ["proven-1"])

    def test_with_no_answer_the_change_is_taken_whole(self):
        self.pull()
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
        del self.answers[f"repos/o/r/git/commits/{self.earlier}"]
        self.pull()
        self.assertEqual(self.proofs(), [])

    def test_the_push_that_lands_the_change_judges_each_run_by_the_same_rules(self):
        git(self.repository, "checkout", "-q", "-b", "dropped", self.first)
        dropped = commit(self.repository, {"d": "1"})
        forged = self.merge(self.new, dropped)
        # Landed by a merge, so main holds the branch.
        git(self.repository, "checkout", "-q", "--detach", self.merge(self.new, self.second))
        self.listing("rust-mutants-ledger", [
            self.artifact(20, self.new, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing(self.NAME, [self.proof(2, self.first, self.earlier), self.proof(3, dropped, forged),
                                 self.proof(4, self.second, self.earlier)])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.base(), f"base={self.new}")
        self.assertEqual(self.proofs(), ["proven-2"])
        self.assertTrue((self.root / "ledger/proven-2/pull").exists())
        # One made before the backlog, of a commit that does not follow it.
        self.listing("rust-mutants-ledger", [
            self.artifact(20, self.new, "2026-12-30T00:00:00Z", {"backlog.txt": ""})])
        (self.root / "ledger").rename(self.root / "before")
        self.fetch()
        self.assertEqual(self.proofs(), [])


class Reached(Scratch):
    """kit-reached.sh, which asks the caller's command what changed."""

    def setUp(self):
        super().setUp()
        self.repository = self.root / "repository"
        self.repository.mkdir()
        git(self.repository, "init", "-q")
        self.old = commit(self.repository, {"project/a": "1"})
        self.new = commit(self.repository, {"b": "1"})

    def reached(self, commits: list[str], command: str = "", **more) -> tuple[subprocess.CompletedProcess, dict]:
        for index, at in enumerate(commits):
            write(self.root / f"ledger/proven-{index}/commit", [at])
            write(self.root / f"ledger/proven-{index}/pull", [])
        run = subprocess.run(["bash", str(HERE / "kit-reached.sh"), str(self.root / "ledger")],
                             cwd=self.repository / "project", capture_output=True, text=True, check=False,
                             env={**os.environ, **ISOLATED, "REACHED": command, **more})
        self.assertEqual(run.returncode, 0, run.stderr)
        return run, {path.parent.name: path.read_text() for path in (self.root / "ledger").glob("*/reached.txt")}

    def test_the_command_is_asked_at_the_root_of_each_commit(self):
        _, found = self.reached([self.old, self.new], 'echo "$BASE"; ls')
        self.assertEqual(found, {"proven-0": f"{self.old}\nb\nproject\n", "proven-1": f"{self.new}\nb\nproject\n"})

    def test_without_a_command_any_change_reaches_everything_and_none_nothing(self):
        self.assertEqual(self.reached([self.old, self.new])[1], {"proven-0": ".\n", "proven-1": ""})

    def test_a_command_that_fails_leaves_its_proof_without_an_answer(self):
        run, found = self.reached([self.old, self.new], f'[[ "$BASE" == {self.new} ]] || {{ echo half; exit 3; }}')
        self.assertEqual(found, {"proven-1": ""})
        self.assertIn(f"::warning::kit-reached: what changed since {self.old} could not be told", run.stdout)

    def test_a_proof_that_is_no_pull_request_s_is_not_asked_of(self):
        write(self.root / "ledger/proven-9/commit", [self.old])
        self.assertEqual(self.reached([])[1], {})

    def test_no_command_of_a_caller_s_sees_a_token(self):
        tokens = {"GH_TOKEN": "secret", "GITHUB_TOKEN": "secret"}
        asks = 'echo "${GH_TOKEN-none} ${GITHUB_TOKEN-none}"'
        self.assertEqual(self.reached([self.old], asks, **tokens)[1], {"proven-0": "none none\n"})
        run = subprocess.run(["bash", str(HERE / "kit-since.sh"), str(self.root / "ledger")], cwd=self.repository,
                             capture_output=True, text=True, check=False,
                             env={**os.environ, **ISOLATED, "LIST": asks, **tokens})
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual((self.root / "ledger/proven-0/since.txt").read_text(), "none none\n")


class Since(Scratch):
    """kit-since.sh, whose LIST names a mutant of each file changed since BASE."""

    LIST = 'echo "$EVENT $BASE" >> ../ran; git diff --name-only "$BASE" HEAD | sed "s/$/:1:1: x/"'

    def setUp(self):
        super().setUp()
        self.repository = self.root / "repository"
        self.repository.mkdir()
        git(self.repository, "init", "-q")
        self.commits = [commit(self.repository, {name: "1"}) for name in ["a", "b", "c"]]

    def since(self, proofs: dict[str, str], listing: str = LIST, **more) -> tuple[subprocess.CompletedProcess, dict]:
        for name, at in proofs.items():
            write(self.root / f"ledger/proven-{name}/commit", [at])
        (self.root / "ledger").mkdir(exist_ok=True)
        run = subprocess.run(["bash", str(HERE / "kit-since.sh"), str(self.root / "ledger")], cwd=self.repository,
                             env={**os.environ, **ISOLATED, "LIST": listing, **more}, capture_output=True, text=True,
                             check=False)
        found = {path.parent.name.removeprefix("proven-"): path.read_text().splitlines()
                 for path in (self.root / "ledger").glob("proven-*/since.txt")}
        return run, found

    def ran(self) -> list[str]:
        path = self.root / "ran"
        return path.read_text().splitlines() if path.exists() else []

    def test_each_commit_is_listed_once_as_a_push_from_it_and_head_not_at_all(self):
        first, second, head = self.commits
        run, found = self.since({"1": first, "2": second, "3": second, "4": head})
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(found, {"1": ["b:1:1: x", "c:1:1: x"], "2": ["c:1:1: x"], "3": ["c:1:1: x"], "4": []})
        self.assertEqual(sorted(self.ran()), sorted([f"push {first}", f"push {second}"]))

    def test_a_list_that_cannot_be_made_leaves_the_proof_without_one(self):
        run, found = self.since({"1": self.commits[0]}, "echo half; exit 3")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(found, {})
        self.assertIn(f"::warning::kit-since: what changed since {self.commits[0]} could not be listed", run.stdout)

    def test_the_newest_commits_are_listed_up_to_the_most(self):
        for at, name in enumerate(["a", "b", "c"]):
            git(self.repository, "-c", "core.commentChar=;", "tag", name, self.commits[at])
        with unittest.mock.patch.dict(os.environ, {"GIT_COMMITTER_DATE": "2030-01-01T00:00:00Z"}):
            newest = commit(self.repository, {"d": "1"})
        commit(self.repository, {"e": "1"})
        _, found = self.since({"1": self.commits[0], "2": newest}, MOST="1")
        self.assertEqual(found, {"2": ["e:1:1: x"]})

    def test_a_ledger_with_no_proof_lists_nothing(self):
        run, found = self.since({})
        self.assertEqual((run.returncode, found, self.ran()), (0, {}, []), run.stderr)


class Workflows(unittest.TestCase):
    ROOT = HERE.parents[1]

    def read(self, name: str) -> str:
        return (self.ROOT / ".github" / name).read_text()

    def test_the_kit_keeps_and_fetches_the_ledger_by_one_name(self):
        kit = self.read("workflows/kit-rust.yml")
        self.assertIn("          NAME: ${{ inputs.caller }}-mutants-ledger\n", kit)
        self.assertIn("          name: ${{ inputs.caller }}-mutants-ledger\n", kit)
        self.assertIn("          MUTANTS_SELECTED: ${{ runner.temp }}/mutants-selection/shard-${{ matrix.shard }}.txt\n",
                      kit)
        self.assertIn("          pattern: ${{ inputs.caller }}-mutants-shard-*\n", kit)
        self.assertIn("          name: ${{ inputs.caller }}-mutants-shard-${{ matrix.shard }}\n", kit)

    def test_a_pull_request_s_proof_is_kept_at_its_head_under_the_name_a_push_reads(self):
        kit = self.read("workflows/kit-rust.yml")
        script = (HERE / "kit-ledger.sh").read_text()
        self.assertIn('listed "${name}-checked")', script)
        keep = kit.index("          name: ${{ inputs.caller }}-mutants-ledger-checked\n")
        step = kit[kit.rindex("\n      - if:", 0, keep):keep]
        self.assertIn("needs.bases.outputs.checked == 'yes'", step)
        self.assertIn("      checked: ${{ steps.checked.outputs.checked }}\n", kit)
        checked = kit[kit.index("      - id: checked\n"):]
        self.assertIn("github.event_name == 'pull_request' && !inputs.everything }}", checked.splitlines()[1])
        self.assertIn('git diff --quiet --end-of-options "$HEAD_SHA" HEAD; then', checked)
        self.assertIn("          FALLBACK: ${{ steps.bases.outputs.mutants }}\n", kit)
        # Listed before the plan reads what the lists say.
        self.assertLess(kit.index('kit-since.sh" "${RUNNER_TEMP}/ledger"'), kit.index('kit-ledger.py" plan '))

    KITS = ("kit-rust", "kit-ts", "kit-php")

    def test_a_pull_request_s_run_keeps_what_its_next_one_reads(self):
        for name in self.KITS:
            with self.subTest(workflow=name):
                text = self.read(f"workflows/{name}.yml")
                for line in ("          name: ${{ inputs.caller }}-mutants-ledger-pull\n",
                             "          NAME: ${{ inputs.caller }}-mutants-ledger\n",
                             "          PULL_HEAD: ${{ github.event.pull_request.head.sha }}\n",
                             "          PULL_BRANCH: ${{ github.head_ref }}\n",
                             "          REACHED: ${{ inputs.mutants-reached }}\n"):
                    self.assertIn(line, text)
                self.assertRegex(text, r"printf '%s\\n' \"\$GITHUB_SHA\" > \S*pull/checked")
                self.assertLess(text.index("kit-ledger.sh"), text.index('kit-reached.sh" "${RUNNER_TEMP}/ledger"'))
                self.assertLess(text.index('kit-reached.sh" '), text.index("      - id: shards\n"))

    def test_a_run_keeps_what_its_own_shards_proved_alone(self):
        self.assertIn('kit-ledger.py" proven "${RUNNER_TEMP}/mutants-results" "${RUNNER_TEMP}/ledger/proven.txt"\n',
                      self.read("workflows/kit-rust.yml"))

    def test_no_step_that_runs_a_caller_s_command_is_given_a_token(self):
        for name in self.KITS:
            text = re.sub(r"(?m)^ *#.*\n", "", self.read(f"workflows/{name}.yml"))
            steps = re.split(r"(?m)^      - ", text)
            ran = [step for step in steps if re.search(r'bash -euo pipefail -c "\$|kit-reached\.sh|kit-since\.sh'
                                                       r"|actions/kit-(run|setup)\b", step)]
            self.assertGreaterEqual(len(ran), 3)
            for step in ran:
                with self.subTest(workflow=name, step=step.splitlines()[0]):
                    self.assertNotRegex(step, r"GH_TOKEN|GITHUB_TOKEN|github\.token")
            self.assertNotIn("github.token", text.split("\njobs:\n")[0])
        # Nor does a caller's `before` run ahead of a step of its job that is.
        kit = self.read("workflows/kit-rust.yml")
        self.assertLess(kit.index("      - id: ledger\n"), kit.index("actions/kit-setup"))

    def test_each_caller_says_what_a_change_reaches(self):
        for workflow, tier in [("ci", "rust"), ("ci", "ts"), ("php", "php")]:
            with self.subTest(tier=tier):
                self.assertIn(f'      mutants-reached: .github/scripts/affected.py --mutants {tier} "$BASE"\n',
                              self.read(f"workflows/{workflow}.yml"))

    def test_whole_keeps_its_proofs_under_the_name_the_gate_s_ledger_reads(self):
        self.assertRegex(self.read("workflows/ci.yml"),
                         r"(?m)^  rust:\n(?:    .*\n)*?    uses: \./\.github/workflows/kit-rust\.yml")
        self.assertNotIn("      caller:", re.search(r"(?ms)^  rust:\n(.*?)^  \S", self.read("workflows/ci.yml")
                                                    + "\n  end").group(1).split("    with:")[1][:400])
        whole = self.read("workflows/whole.yml")
        self.assertIn("          name: rust-mutants-ledger-proven\n", whole)
        self.assertIn("          pattern: mutants-*\n", whole)
        self.assertIn("        name: ${{ inputs.artifact }}-${{ inputs.shard }}\n", self.read("actions/mutants/action.yml"))
        self.assertIn("          artifact: mutants\n", whole)


if __name__ == "__main__":
    unittest.main()
