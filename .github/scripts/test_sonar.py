"""sonar.py's judging of SonarCloud's open issues and quality gate, and the
baseline it holds them to, which never rises:
python3 -m unittest discover .github/scripts"""
import contextlib
import io
import json
import pathlib
import subprocess
import unittest
from unittest import mock

import sonar

ROOT = pathlib.Path(__file__).resolve().parents[2]
PATH = ".github/sonar-baseline.json"
BASELINE = {"approved": {"php:S1808": {"reason": "the layout is php-cs-fixer's", "at": ["packages/ts/a.ts"]},
                         "rust:S4790": {"reason": "a format names SHA-1", "at": ["crates/a/src/hash.rs"]}},
            "counts": {"typescript:S3776": 2, "typescript:S7780": 1}}


def issue(rule: str, created: str, line: int = 3, at: str = "packages/ts/a.ts") -> dict:
    return {"rule": rule, "component": f"nightworksio_lunarlight:{at}", "line": line,
            "message": "a finding", "creationDate": created}


OLD = "2026-12-01T10:00:00+0000"
NEW = "2026-12-09T10:00:00+0000"
SINCE = "2026-12-05T00:00:00Z"


class Judge(unittest.TestCase):
    def test_what_was_there_before_the_green_run_fails_nothing(self):
        errors, notes = sonar.judge([issue("typescript:S3776", OLD), issue("typescript:S3776", OLD),
                                     issue("typescript:S7780", OLD)], {**BASELINE, "approved": {}}, SINCE)
        self.assertEqual((errors, notes), ([], []))

    def test_an_issue_opened_since_the_green_run_fails(self):
        errors, _ = sonar.judge([issue("typescript:S7780", NEW)], BASELINE, SINCE)
        self.assertEqual(errors, ["::error file=packages/ts/a.ts,line=3::typescript:S7780: a finding"])

    def test_a_rule_past_its_baseline_fails_however_old_its_issues_are(self):
        errors, _ = sonar.judge([issue("typescript:S7780", OLD)] * 2 + [issue("typescript:S1", OLD)],
                                BASELINE, SINCE)
        self.assertEqual(errors, [
            "::error::typescript:S1 has 1 open issues, and .github/sonar-baseline.json allows 0",
            "::error::typescript:S7780 has 2 open issues, and .github/sonar-baseline.json allows 1",
        ])

    def test_a_rule_below_its_baseline_is_named_so_it_is_lowered(self):
        errors, notes = sonar.judge([], BASELINE, SINCE)
        self.assertEqual(errors, [])
        self.assertIn("typescript:S3776 has 0 open issues, fewer than the 2 .github/sonar-baseline.json "
                      "allows: lower it to 0", notes)

    def test_an_approved_rule_is_counted_and_fails_nothing(self):
        errors, notes = sonar.judge([issue("php:S1808", NEW)] * 3, BASELINE, SINCE)
        self.assertEqual(errors, [])
        self.assertIn("php:S1808: 3 open, approved by the owner (the layout is php-cs-fixer's)", notes)
        self.assertEqual(sonar.judge([issue("php:S1808", NEW)], BASELINE, None)[0], [])

    def test_an_approval_waives_its_rule_in_no_file_it_does_not_name(self):
        errors, _ = sonar.judge([issue("php:S1808", NEW, at="packages/ts/b.ts")], BASELINE, None)
        self.assertEqual(errors, ["::error file=packages/ts/b.ts,line=3::php:S1808: a finding"])
        errors, _ = sonar.judge([issue("php:S1808", OLD, at="packages/ts/b.ts")], BASELINE, SINCE)
        self.assertEqual(errors, ["::error::php:S1808 has 1 open issues, and .github/sonar-baseline.json allows 0"])

    def test_on_main_a_file_an_approval_names_without_its_issues_is_named(self):
        _, notes = sonar.judge([issue("php:S1808", OLD)], BASELINE, SINCE)
        self.assertEqual([note for note in notes if "holds none" in note], [
            "rust:S4790 is approved in crates/a/src/hash.rs, which holds none of its issues: take the file "
            "out of .github/sonar-baseline.json",
        ])
        _, notes = sonar.judge([], BASELINE, None)
        self.assertEqual(notes, [])

    def test_an_approval_of_named_files_passes_over_the_rule_in_them_alone(self):
        there = issue("rust:S4790", NEW, at="crates/a/src/hash.rs")
        elsewhere = issue("rust:S4790", NEW, at="crates/b/src/key.rs")
        for since in [SINCE, None]:
            with self.subTest(since=since):
                errors, notes = sonar.judge([there, elsewhere], BASELINE, since)
                self.assertEqual(errors[0], "::error file=crates/b/src/key.rs,line=3::rust:S4790: a finding")
                self.assertNotIn("crates/a/src/hash.rs", "".join(errors))
                self.assertIn("rust:S4790: 1 open, approved by the owner (a format names SHA-1)", notes)
        errors, notes = sonar.judge([there], BASELINE, None)
        self.assertEqual((errors, notes), ([], ["rust:S4790: 1 open, approved by the owner (a format names SHA-1)"]))

    def test_a_rule_approved_in_named_files_is_counted_elsewhere(self):
        errors, _ = sonar.judge([issue("rust:S4790", OLD, at="crates/b/src/key.rs")], BASELINE, SINCE)
        self.assertEqual(errors, ["::error::rust:S4790 has 1 open issues, and .github/sonar-baseline.json allows 0"])

    def test_without_a_start_every_issue_fails(self):
        errors, _ = sonar.judge([issue("typescript:S3776", OLD)], BASELINE, None)
        self.assertEqual(len(errors), 1)


PASSED = {"projectStatus": {"status": "OK", "conditions": []}}
FAILED = {"projectStatus": {"status": "ERROR", "conditions": [
    {"status": "ERROR", "metricKey": "new_reliability_rating", "comparator": "GT", "errorThreshold": "1",
     "actualValue": "4"},
    {"status": "OK", "metricKey": "new_duplicated_lines_density", "comparator": "GT", "errorThreshold": "3",
     "actualValue": "0.4"},
    {"status": "ERROR", "metricKey": "new_security_hotspots_reviewed", "comparator": "LT",
     "errorThreshold": "100", "actualValue": "50.0"},
]}}


class Gate(unittest.TestCase):
    def test_a_gate_that_passed_fails_nothing(self):
        self.assertEqual(sonar.gate(PASSED), [])

    def test_a_failed_gate_names_each_condition_it_failed(self):
        self.assertEqual(sonar.gate(FAILED), [
            "::error::SonarCloud's quality gate fails on new_reliability_rating: D, where it allows at most A",
            "::error::SonarCloud's quality gate fails on new_security_hotspots_reviewed: 50.0, where it allows "
            "at least 100",
        ])

    def test_a_gate_not_worked_out_fails(self):
        for answer, said in [({"projectStatus": {"status": "NONE"}}, "NONE"), ({}, "not given"),
                             ({"projectStatus": {"status": "ERROR", "conditions": []}}, "ERROR")]:
            with self.subTest(answer=answer):
                self.assertEqual(sonar.gate(answer), [f"::error::SonarCloud's quality gate is {said}, not OK"])

    def test_a_rating_is_shown_as_its_letter_and_any_other_value_as_it_is(self):
        self.assertEqual([sonar.shown("new_security_rating", value) for value in "12345"], list("ABCDE"))
        self.assertEqual(sonar.shown("new_security_rating", "6"), "6")
        self.assertEqual(sonar.shown("new_coverage", "4"), "4")


class Main(unittest.TestCase):
    def run_main(self, argv: list[str], given: str = '{"issues": [], "gate": {"projectStatus": {"status": "OK"}}}'
                 ) -> tuple[int, str]:
        out = io.StringIO()
        with (mock.patch("sys.stdin", io.StringIO(given)), contextlib.redirect_stdout(out),
              contextlib.redirect_stderr(io.StringIO())):
            code = sonar.main(argv)
        return code, out.getvalue()

    def test_the_issues_and_the_gate_are_read_from_the_standard_input_and_judged(self):
        self.assertEqual(self.run_main(["sonar.py", "--since", SINCE], json.dumps(
            {"issues": [issue("typescript:S9999", NEW)], "gate": PASSED}))[0], 1)
        code, printed = self.run_main(["sonar.py", "--since", SINCE])
        self.assertEqual(code, 0)
        self.assertIn("nothing this run answers for among 0 open issues, and the quality gate passed", printed)
        code, printed = self.run_main(["sonar.py"], json.dumps({"issues": [], "gate": FAILED}))
        self.assertEqual(code, 1)
        self.assertIn("new_reliability_rating: D", printed)
        self.assertIn("SonarCloud holds 2 findings this run answers for", printed)

    def test_anything_else_is_refused(self):
        for argv in [["sonar.py", "issues.json"], ["sonar.py", "--until", "b"], ["sonar.py", "a", "b", "c"]]:
            with self.subTest(argv=argv):
                self.assertEqual(self.run_main(argv)[0], 2)
        for given in ["", "[]", '{"issues": []}', '{"gate": {}}', "{"]:
            with self.subTest(given=given):
                self.assertEqual(self.run_main(["sonar.py"], given)[0], 2)


def versions() -> list[tuple[str, dict]]:
    """The baseline as it is, and as each commit that changed it left it,
    newest first."""
    git = ["git", "-C", str(ROOT)]
    shallow = subprocess.run([*git, "rev-parse", "--is-shallow-repository"], capture_output=True,
                             text=True, check=True).stdout.strip()
    if shallow != "false":
        raise AssertionError("the clone is shallow, so the baseline's history cannot be read; fetch it whole")
    commits = subprocess.run([*git, "log", "--format=%h", "--", PATH], capture_output=True, text=True,
                             check=True).stdout.split()
    found = [("the working tree", json.loads((ROOT / PATH).read_text()))]
    for commit in commits:
        text = subprocess.run([*git, "show", f"{commit}:{PATH}"], capture_output=True, text=True, check=True)
        found.append((commit, approved(json.loads(text.stdout))))
    return found


def approved(baseline: dict) -> dict:
    """A baseline with its approved rules under `approved`. The commits that
    wrote the baseline before the owner approved its rules hold them under
    `pending`, and git keeps those commits as they are."""
    if "pending" in baseline:
        baseline = {**baseline, "approved": baseline["pending"]}
        del baseline["pending"]
    return baseline


def rises(newer: dict, older: dict) -> list[str]:
    """Each rule whose count `newer` allows above what `older` did. A rule
    `older` held as approved is counted for the first time, from any count."""
    return [f"{rule}: {count} > {older['counts'].get(rule, 0)}" for rule, count in sorted(newer["counts"].items())
            if rule not in older["approved"] and count > older["counts"].get(rule, 0)]


class Baseline(unittest.TestCase):
    def test_a_rule_is_approved_or_counted_never_both(self):
        baseline = json.loads((ROOT / PATH).read_text())
        self.assertEqual(set(baseline["approved"]) & set(baseline["counts"]), set())
        self.assertTrue(all(isinstance(count, int) and count > 0 for count in baseline["counts"].values()))

    def test_an_approval_is_a_reason_and_the_files_it_holds_for(self):
        baseline = json.loads((ROOT / PATH).read_text())
        for rule, approval in baseline["approved"].items():
            with self.subTest(rule=rule):
                self.assertEqual(set(approval), {"reason", "at"})
                self.assertTrue(approval["reason"])
                self.assertTrue(approval["at"])
                self.assertEqual(approval["at"], sorted(set(approval["at"])), "each file once, in order")
                for place in approval["at"]:
                    self.assertTrue((ROOT / place).is_file(), f"{place} is no file")

    def test_the_baseline_never_rises(self):
        found = versions()
        for (newer_name, newer), (older_name, older) in zip(found, found[1:]):
            with self.subTest(newer=newer_name, older=older_name):
                self.assertEqual(rises(newer, older), [])

    def test_a_rise_is_found_and_a_rule_leaving_approved_is_not_one(self):
        older = {"approved": {"php:S101": "x"}, "counts": {"typescript:S1": 2}}
        self.assertEqual(rises({"approved": {}, "counts": {"typescript:S1": 3}}, older), ["typescript:S1: 3 > 2"])
        self.assertEqual(rises({"approved": {}, "counts": {"typescript:S2": 1}}, older), ["typescript:S2: 1 > 0"])
        self.assertEqual(rises({"approved": {}, "counts": {"typescript:S1": 1, "php:S101": 11}}, older), [])


if __name__ == "__main__":
    unittest.main()
