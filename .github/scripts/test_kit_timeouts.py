"""What kit-timeouts.py reads from Stryker's reports, and kit-stryker.sh's
second run of the mutants that timed out, with a pnpm that writes the
reports the test gives it: python3 -m unittest discover .github/scripts"""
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

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
timeouts = __import__("kit-timeouts")


def mutant(status: str, line: int = 3, column: int = 5, last: int | None = None, end: int = 9,
           mutator: str = "EqualityOperator", replacement: str | None = "a <= b") -> dict:
    found = {"id": "7", "mutatorName": mutator, "status": status,
             "location": {"start": {"line": line, "column": column},
                          "end": {"line": line if last is None else last, "column": end}}}
    return found if replacement is None else {**found, "replacement": replacement}


def report(**files: list[dict]) -> dict:
    return {"schemaVersion": "1.0", "files": {name.replace("__", "/").replace("_", "."): {"mutants": mutants}
                                              for name, mutants in files.items()}}


class Ranges(unittest.TestCase):
    def test_no_timeout_hands_nothing(self):
        self.assertEqual(timeouts.ranges(report()), "")
        self.assertEqual(timeouts.ranges(report(src__a_ts=[mutant("Killed"), mutant("Survived"),
                                                           mutant("NoCoverage"), mutant("CompileError")])), "")

    def test_a_timeout_is_handed_at_its_place_with_each_column_one_lower(self):
        found = timeouts.ranges(report(src__a_ts=[mutant("Killed", line=1), mutant("Timeout", 3, 5, 4, 9)]))
        self.assertEqual(found, "src/a.ts:3:4-4:8")

    def test_a_column_of_1_is_the_first_which_mutate_counts_as_0(self):
        self.assertEqual(timeouts.ranges(report(src__a_ts=[mutant("Timeout", 1, 1, 1, 2)])), "src/a.ts:1:0-1:1")

    def test_two_timeouts_of_one_node_are_one_place(self):
        found = timeouts.ranges(report(src__a_ts=[mutant("Timeout"), mutant("Timeout", replacement="a >= b"),
                                                  mutant("Timeout", mutator="ConditionalExpression")]))
        self.assertEqual(found, "src/a.ts:3:4-3:8")

    def test_the_places_are_in_the_order_of_file_and_line_whatever_the_report_s(self):
        found = timeouts.ranges(report(src__b_ts=[mutant("Timeout", 9), mutant("Timeout", 2)],
                                       src__a_ts=[mutant("Timeout", 10)]))
        self.assertEqual(found, "src/a.ts:10:4-10:8,src/b.ts:2:4-2:8,src/b.ts:9:4-9:8")

    def test_what_is_no_report_is_refused(self):
        whole = report(src__a_ts=[mutant("Timeout")])
        for broken in [[], {}, {"files": []}, {"files": {"a.ts": {}}}, {"files": {"a.ts": {"mutants": [{}]}}},
                       {"files": {"a.ts": {"mutants": [{**mutant("Timeout"), "location": {"start": {}}}]}}},
                       {"files": {"a.ts": {"mutants": [{**mutant("Timeout"), "location": {
                           "start": {"line": "x", "column": 1}, "end": {"line": 1, "column": 1}}}]}}},
                       {"files": {"a.ts": {"mutants": [{**mutant("Timeout"), "location": {
                           "start": {"line": None, "column": 1}, "end": {"line": 1, "column": 1}}}]}}}]:
            with self.subTest(broken=broken):
                with self.assertRaisesRegex(ValueError, "no report of Stryker's json reporter"):
                    timeouts.ranges(broken)
        for key in ["mutatorName", "status", "location"]:
            with self.subTest(key=key):
                less = json.loads(json.dumps(whole))
                del less["files"]["src/a.ts"]["mutants"][0][key]
                with self.assertRaisesRegex(ValueError, key):
                    timeouts.ranges(less)


class Named(unittest.TestCase):
    def one(self, **given) -> dict:
        return timeouts.mutants(report(src__a_ts=[mutant("Timeout", **given)]))[0]

    def test_a_mutant_is_named_by_its_file_line_column_mutator_and_what_it_wrote(self):
        self.assertEqual(timeouts.named(self.one()), "`src/a.ts:3:5` EqualityOperator: `a <= b`")

    def test_a_replacement_of_several_lines_is_one_line(self):
        self.assertEqual(timeouts.named(self.one(replacement="{\n    x;\n}")), "`src/a.ts:3:5` EqualityOperator: `{ x; }`")

    def test_a_mutant_with_no_replacement_is_named_without_one(self):
        self.assertEqual(timeouts.named(self.one(replacement=None)), "`src/a.ts:3:5` EqualityOperator: ``")

    def test_a_long_replacement_is_cut_past_what_is_shown_and_not_at_it(self):
        self.assertEqual(timeouts.SHOWN, 60)
        self.assertEqual(timeouts.named(self.one(replacement="x" * 60)), f"`src/a.ts:3:5` EqualityOperator: `{'x' * 60}`")
        self.assertEqual(timeouts.named(self.one(replacement="x" * 61)),
                         f"`src/a.ts:3:5` EqualityOperator: `{'x' * 60}...`")
        self.assertEqual(timeouts.named(self.one(replacement="x" * 59)), f"`src/a.ts:3:5` EqualityOperator: `{'x' * 59}`")


HEAD = ["### Timed-out mutants, run again alone", ""]


class Verdict(unittest.TestCase):
    def test_a_timeout_killed_alone_is_caught_and_nothing_is_named(self):
        first = report(src__a_ts=[mutant("Timeout"), mutant("Killed", line=8)])
        for status in ["Killed", "CompileError", "RuntimeError", "Ignored"]:
            with self.subTest(status=status):
                lines, caught = timeouts.verdict(first, report(src__a_ts=[mutant(status)]))
                self.assertTrue(caught)
                self.assertEqual(lines, [*HEAD, "1 timed out in the run and ran again one at a time with a longer limit."])

    def test_a_timeout_that_survives_alone_or_has_no_test_fails_and_is_named_with_how_it_ended(self):
        first = report(src__a_ts=[mutant("Timeout")])
        for status in ["Survived", "NoCoverage"]:
            with self.subTest(status=status):
                lines, caught = timeouts.verdict(first, report(src__a_ts=[mutant(status)]))
                self.assertFalse(caught)
                self.assertEqual(lines[2:], ["1 timed out in the run and ran again one at a time with a longer limit.",
                                             "", "Not caught, which fails the run:", "",
                                             f"- `src/a.ts:3:5` EqualityOperator: `a <= b` ({status})"])

    def test_a_timeout_that_times_out_alone_is_named_and_caught(self):
        first = report(src__a_ts=[mutant("Timeout")])
        lines, caught = timeouts.verdict(first, report(src__a_ts=[mutant("Timeout")]))
        self.assertTrue(caught)
        self.assertEqual(lines[3:], ["", "Timed out alone as well, counted as caught:", "",
                                     "- `src/a.ts:3:5` EqualityOperator: `a <= b`"])

    def test_a_timeout_the_second_run_does_not_hold_fails_and_is_named(self):
        first = report(src__a_ts=[mutant("Timeout"), mutant("Timeout", replacement="a >= b")])
        for again in [report(), report(src__a_ts=[mutant("Killed")]),
                      report(src__a_ts=[mutant("Killed"), mutant("Killed", replacement="a >= b", line=4)]),
                      report(src__a_ts=[mutant("Killed"), mutant("Killed", replacement="a >= b", mutator="Other")]),
                      report(src__a_ts=[mutant("Killed")], src__b_ts=[mutant("Killed", replacement="a >= b")])]:
            with self.subTest(again=again):
                lines, caught = timeouts.verdict(first, again)
                self.assertFalse(caught)
                self.assertEqual(lines[2], "2 timed out in the run and ran again one at a time with a longer limit.")
                self.assertEqual(lines[3:5], ["", "Not in the second run's report, which fails the run:"])
                self.assertEqual(lines[-1], "- `src/a.ts:3:5` EqualityOperator: `a >= b`")

    def test_a_mutant_of_the_same_place_that_survives_alone_fails_though_it_was_killed_before(self):
        first = report(src__a_ts=[mutant("Timeout"), mutant("Killed", replacement="true")])
        again = report(src__a_ts=[mutant("Killed"), mutant("Survived", replacement="true")])
        lines, caught = timeouts.verdict(first, again)
        self.assertFalse(caught)
        self.assertIn("- `src/a.ts:3:5` EqualityOperator: `true` (Survived)", lines)

    def test_each_kind_is_listed_under_its_own_title_in_the_order_of_the_places(self):
        first = report(src__a_ts=[mutant("Timeout", line=line) for line in [4, 3, 2, 1]])
        again = report(src__a_ts=[mutant("Timeout", line=4), mutant("Survived", line=3), mutant("NoCoverage", line=1)])
        lines, caught = timeouts.verdict(first, again)
        self.assertFalse(caught)
        self.assertEqual(lines, [
            *HEAD, "4 timed out in the run and ran again one at a time with a longer limit.",
            "", "Not caught, which fails the run:", "",
            "- `src/a.ts:1:5` EqualityOperator: `a <= b` (NoCoverage)",
            "- `src/a.ts:3:5` EqualityOperator: `a <= b` (Survived)",
            "", "Not in the second run's report, which fails the run:", "",
            "- `src/a.ts:2:5` EqualityOperator: `a <= b`",
            "", "Timed out alone as well, counted as caught:", "",
            "- `src/a.ts:4:5` EqualityOperator: `a <= b`"])


class Command(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)

    def file(self, name: str, content: object) -> str:
        (self.root / name).write_text(content if isinstance(content, str) else json.dumps(content))
        return str(self.root / name)

    def run_main(self, *argv: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = timeouts.main(list(argv))
        return code, out.getvalue(), err.getvalue()

    def test_ranges_prints_the_places_and_an_empty_line_where_there_is_none(self):
        timed = self.file("timed.json", report(src__a_ts=[mutant("Timeout")]))
        self.assertEqual(self.run_main("ranges", timed), (0, "src/a.ts:3:4-3:8\n", ""))
        self.assertEqual(self.run_main("ranges", self.file("none.json", report())), (0, "\n", ""))

    def test_verdict_prints_the_summary_and_exits_1_where_one_is_not_caught(self):
        timed = self.file("timed.json", report(src__a_ts=[mutant("Timeout")]))
        killed = self.file("killed.json", report(src__a_ts=[mutant("Killed")]))
        alive = self.file("alive.json", report(src__a_ts=[mutant("Survived")]))
        code, out, err = self.run_main("verdict", timed, killed)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "### Timed-out mutants, run again alone\n\n"
                              "1 timed out in the run and ran again one at a time with a longer limit.\n")
        code, out, err = self.run_main("verdict", timed, alive)
        self.assertEqual((code, err), (1, ""))
        self.assertIn("\n- `src/a.ts:3:5` EqualityOperator: `a <= b` (Survived)\n", out)
        # The first report is the first argument: the other way round, the
        # survivor is of the first run, and no timeout is left to hold.
        self.assertEqual(self.run_main("verdict", alive, timed)[0], 0)

    def test_what_cannot_be_read_exits_2_and_says_why(self):
        timed = self.file("timed.json", report(src__a_ts=[mutant("Timeout")]))
        for argv, why in [([], "usage: kit-timeouts.py ranges <report> | verdict <first> <again>"),
                          (["ranges"], "usage: "), (["ranges", timed, timed], "usage: "),
                          (["verdict", timed], "usage: "), (["other", timed], "usage: "),
                          (["ranges", str(self.root / "absent.json")], "No such file"),
                          (["ranges", self.file("text.json", "not json")], "Expecting value"),
                          (["ranges", self.file("list.json", [])], "no report of Stryker's json reporter"),
                          (["verdict", timed, self.file("list.json", [])], "no report of Stryker's json reporter"),
                          (["verdict", self.file("list.json", []), timed], "no report of Stryker's json reporter")]:
            with self.subTest(argv=argv):
                code, out, err = self.run_main(*argv)
                self.assertEqual((code, out), (2, ""))
                self.assertTrue(err.startswith("kit-timeouts: "), err)
                self.assertIn(why, err)

    def test_the_script_runs_as_a_program(self):
        timed = self.file("timed.json", report(src__a_ts=[mutant("Timeout")]))
        run = subprocess.run([sys.executable, str(HERE / "kit-timeouts.py"), "ranges", timed], capture_output=True,
                             text=True, check=False)
        self.assertEqual((run.returncode, run.stdout, run.stderr), (0, "src/a.ts:3:4-3:8\n", ""))
        run = subprocess.run([sys.executable, str(HERE / "kit-timeouts.py")], capture_output=True, text=True,
                             check=False)
        self.assertEqual((run.returncode, run.stdout), (2, ""))


# A pnpm that writes down how it was called and, for its first call and its
# second, copies the report the test put beside it to where Stryker writes
# one, and exits as the test said.
PNPM = """#!/bin/sh
here="$(dirname "$0")"
count="$(($(cat "$here/count" 2>/dev/null || echo 0) + 1))"
echo "$count" > "$here/count"
echo "$*" >> "$here/ran"
if [ -f "$here/report$count.json" ]; then
  mkdir -p "$(dirname "$WRITES")"
  cp "$here/report$count.json" "$WRITES"
fi
exit "$(cat "$here/exit$count" 2>/dev/null || echo 0)"
"""
TIMED = "src/a.ts:3:4-3:8"
ALONE = f"exec stryker run --mutate {TIMED} --concurrency 1 --timeoutMS 20000 --timeoutFactor 3"


class Stryker(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        (self.bin / "pnpm").write_text(PNPM)
        (self.bin / "pnpm").chmod(0o755)
        self.project = self.root / "project"
        self.project.mkdir()
        self.summary = self.root / "summary.md"
        self.written = "reports/mutation/mutation.json"

    def given(self, call: int, written: dict | None, code: int = 0) -> None:
        if written is not None:
            (self.bin / f"report{call}.json").write_text(json.dumps(written))
        (self.bin / f"exit{call}").write_text(str(code))

    def stryker(self, *arguments: str, summary: bool = True, **env: str) -> subprocess.CompletedProcess:
        environment = {**os.environ, "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}", "WRITES": self.written,
                       **env}
        for name in ["REPORT", "RERUN_TIMEOUT_MS", "RERUN_TIMEOUT_FACTOR", "GITHUB_STEP_SUMMARY"]:
            if name not in env:
                environment.pop(name, None)
        if summary:
            environment["GITHUB_STEP_SUMMARY"] = str(self.summary)
        return subprocess.run(["bash", str(HERE / "kit-stryker.sh"), *arguments], cwd=self.project,
                              capture_output=True, text=True, check=False, env=environment)

    def ran(self) -> list[str]:
        return (self.bin / "ran").read_text().splitlines()

    def test_a_run_with_no_timeout_runs_once_with_the_arguments_and_ends_as_stryker_did(self):
        for code in [0, 1, 3]:
            with self.subTest(code=code):
                (self.bin / "ran").unlink(missing_ok=True)
                (self.bin / "count").unlink(missing_ok=True)
                self.given(1, report(src__a_ts=[mutant("Killed"), mutant("Survived", line=9)]), code)
                run = self.stryker("--mutate", "src/a.ts:1-9", "--logLevel", "a b")
                self.assertEqual(run.returncode, code, run.stdout + run.stderr)
                self.assertEqual(self.ran(), ["exec stryker run --mutate src/a.ts:1-9 --logLevel a b"])
                self.assertFalse(self.summary.exists())
                self.assertNotIn("kit-stryker", run.stdout)

    def test_a_run_with_no_argument_hands_stryker_none(self):
        self.given(1, report())
        self.assertEqual(self.stryker().returncode, 0)
        self.assertEqual(self.ran(), ["exec stryker run"])

    def test_a_run_that_passed_and_left_no_report_says_so_and_passes(self):
        self.given(1, None)
        run = self.stryker()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("kit-stryker: the run left no reports/mutation/mutation.json: it tested no mutant, or the "
                      "configuration lists no json reporter, so no timeout is run again", run.stdout)
        self.assertEqual(len(self.ran()), 1)

    def test_a_run_that_failed_and_left_no_report_ends_as_stryker_did_and_adds_nothing(self):
        self.given(1, None, 7)
        run = self.stryker()
        self.assertEqual((run.returncode, run.stdout), (7, ""))
        self.assertEqual(len(self.ran()), 1)

    def test_a_report_an_earlier_run_left_is_not_read(self):
        (self.project / "reports/mutation").mkdir(parents=True)
        (self.project / self.written).write_text(json.dumps(report(src__a_ts=[mutant("Timeout")])))
        (self.project / "reports/mutation/mutation.first.json").write_text("stale")
        self.given(1, None)
        run = self.stryker()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(len(self.ran()), 1)
        self.assertFalse((self.project / "reports/mutation/mutation.first.json").exists())

    def test_a_timeout_killed_alone_passes_after_a_second_run_of_its_place_alone(self):
        self.given(1, report(src__a_ts=[mutant("Timeout"), mutant("Killed", line=9)]))
        self.given(2, report(src__a_ts=[mutant("Killed")]))
        run = self.stryker("--mutate", "src/a.ts:1-9")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.ran(), ["exec stryker run --mutate src/a.ts:1-9", ALONE])
        self.assertIn(f"kit-stryker: mutants timed out, which run again alone: {TIMED}\n", run.stdout)
        text = "### Timed-out mutants, run again alone\n\n1 timed out in the run and ran again one at a time " \
               "with a longer limit.\n"
        self.assertEqual(self.summary.read_text(), text)
        self.assertIn(text, run.stdout)
        self.assertNotIn("::error::", run.stdout)
        # The first run's report is kept beside the second's.
        kept = json.loads((self.project / "reports/mutation/mutation.first.json").read_text())
        self.assertEqual(timeouts.ranges(kept), TIMED)

    def test_a_timeout_that_survives_alone_fails_and_is_named_in_the_summary(self):
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, report(src__a_ts=[mutant("Survived")]), 1)
        run = self.stryker()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("- `src/a.ts:3:5` EqualityOperator: `a <= b` (Survived)\n", self.summary.read_text())
        self.assertIn("::error::kit-stryker: a mutant that timed out is not caught when it runs alone\n", run.stdout)
        self.assertNotIn("Stryker failed the run", run.stdout)

    def test_a_survivor_alone_fails_whatever_stryker_s_second_run_exits_with(self):
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, report(src__a_ts=[mutant("Survived")]), 0)
        run = self.stryker()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("::error::kit-stryker: a mutant that timed out is not caught", run.stdout)

    def test_a_timeout_that_times_out_alone_passes_and_is_named_in_the_summary(self):
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, report(src__a_ts=[mutant("Timeout")]))
        run = self.stryker()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("Timed out alone as well, counted as caught:\n\n- `src/a.ts:3:5` EqualityOperator: `a <= b`\n",
                      self.summary.read_text())

    def test_the_summary_is_added_to_and_what_was_there_stays(self):
        self.summary.write_text("before\n")
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, report(src__a_ts=[mutant("Killed")]))
        self.assertEqual(self.stryker().returncode, 0)
        self.assertTrue(self.summary.read_text().startswith("before\n### Timed-out mutants"))

    def test_with_no_summary_to_write_the_verdict_is_printed_alone(self):
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, report(src__a_ts=[mutant("Survived")]), 1)
        run = self.stryker(summary=False)
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("(Survived)", run.stdout)
        self.assertFalse(self.summary.exists())

    def test_a_first_run_that_failed_fails_though_its_timeouts_are_killed_alone_and_says_why(self):
        self.given(1, report(src__a_ts=[mutant("Timeout"), mutant("Survived", line=9)]), 1)
        self.given(2, report(src__a_ts=[mutant("Killed")]))
        run = self.stryker()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertEqual(len(self.ran()), 2)
        self.assertIn("::error::kit-stryker: Stryker failed the first run, though the mutants that timed out in it "
                      "are caught when they run alone: a mutant survived it, or its score is under the break "
                      "threshold\n", run.stdout)
        self.assertEqual(run.stdout.count("::error::"), 1)

    def test_a_failed_second_run_is_the_cause_named_when_both_runs_failed(self):
        self.given(1, report(src__a_ts=[mutant("Timeout")]), 1)
        self.given(2, report(src__a_ts=[mutant("Killed")]), 2)
        run = self.stryker()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("::error::kit-stryker: Stryker failed the run of the timed-out mutants alone", run.stdout)
        self.assertEqual(run.stdout.count("::error::"), 1)

    def test_a_second_run_stryker_failed_fails_though_its_report_holds_none_alive(self):
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, report(src__a_ts=[mutant("Killed")]), 2)
        run = self.stryker()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("::error::kit-stryker: Stryker failed the run of the timed-out mutants alone, though its "
                      "report holds none that is not caught\n", run.stdout)
        self.assertNotIn("is not caught when it runs alone", run.stdout)

    def test_a_second_run_that_leaves_no_report_fails_whatever_it_exits_with(self):
        for code in [0, 1]:
            with self.subTest(code=code):
                (self.bin / "count").unlink(missing_ok=True)
                self.given(1, report(src__a_ts=[mutant("Timeout")]))
                self.given(2, None, code)
                run = self.stryker()
                self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
                self.assertIn("::error::kit-stryker: the run of the timed-out mutants alone left no "
                              "reports/mutation/mutation.json, so nothing says they are caught\n", run.stdout)
                self.assertFalse(self.summary.exists())

    def test_a_first_report_that_cannot_be_read_fails_and_runs_nothing_again(self):
        self.given(1, [])
        run = self.stryker()
        self.assertEqual(run.returncode, 2, run.stdout + run.stderr)
        self.assertIn("kit-timeouts: no report of Stryker's json reporter", run.stderr)
        self.assertEqual(len(self.ran()), 1)

    def test_a_second_report_that_cannot_be_read_fails(self):
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, [])
        run = self.stryker()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("kit-timeouts: no report of Stryker's json reporter", run.stderr)

    def test_the_report_s_place_and_the_second_run_s_limits_are_the_environment_s(self):
        self.written = "out/m.json"
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        self.given(2, report(src__a_ts=[mutant("Killed")]))
        run = self.stryker(REPORT="out/m.json", RERUN_TIMEOUT_MS="45000", RERUN_TIMEOUT_FACTOR="5")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.ran()[1],
                         f"exec stryker run --mutate {TIMED} --concurrency 1 --timeoutMS 45000 --timeoutFactor 5")
        self.assertTrue((self.project / "out/m.first.json").exists())

    def test_a_report_written_elsewhere_than_report_says_is_none(self):
        self.written = "elsewhere.json"
        self.given(1, report(src__a_ts=[mutant("Timeout")]))
        run = self.stryker()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("kit-stryker: the run left no reports/mutation/mutation.json", run.stdout)


class Wired(unittest.TestCase):
    def test_the_kit_s_own_project_lists_the_json_reporter_which_writes_where_the_script_reads(self):
        config = json.loads((ROOT / "examples/ci/ts/stryker.config.json").read_text())
        self.assertIn("json", config["reporters"])
        self.assertNotIn("jsonReporter", config)
        self.assertIn('report="${REPORT:-reports/mutation/mutation.json}"\n', (HERE / "kit-stryker.sh").read_text())

    def test_the_kit_s_mutants_tier_runs_stryker_under_the_script_and_no_workflow_runs_it_bare(self):
        kit = (ROOT / ".github/workflows/kit-ts.yml").read_text()
        self.assertIn('else "${KIT}/.github/scripts/kit-stryker.sh" ${mutate:+--mutate "$mutate"}; fi\n', kit)
        for workflow in sorted((ROOT / ".github/workflows").glob("*.yml")):
            with self.subTest(workflow=workflow.name):
                self.assertNotIn("stryker run", workflow.read_text())


if __name__ == "__main__":
    unittest.main()
