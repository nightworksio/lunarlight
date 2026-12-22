"""sonar.py's judging of SonarCloud's open issues and quality gate:
python3 -m unittest discover .github/scripts"""
import contextlib
import io
import json
import unittest
from unittest import mock

import sonar


def issue(rule: str, created: str = "2026-12-01T10:00:00+0000", line: int | None = 3,
          at: str = "packages/ts/a.ts") -> dict:
    found = {"rule": rule, "component": f"nightworksio_lunarlight:{at}", "message": "a finding",
             "creationDate": created}
    return found if line is None else {**found, "line": line}


class Judge(unittest.TestCase):
    def test_no_open_issue_fails_nothing(self):
        self.assertEqual(sonar.judge([]), [])

    def test_one_open_issue_fails_and_is_named_at_its_line(self):
        self.assertEqual(sonar.judge([issue("typescript:S7780")]),
                         ["::error file=packages/ts/a.ts,line=3::typescript:S7780: a finding"])

    def test_every_open_issue_fails_whatever_its_rule_its_file_and_its_age(self):
        errors = sonar.judge([issue("php:S1808", "2020-01-01T00:00:00+0000", at="packages/php/a.stub.php"),
                              issue("php:S1808", at="packages/php/a.stub.php"),
                              issue("rust:S4790", "2026-12-09T10:00:00+0000", 9, "crates/a/src/hash.rs")])
        self.assertEqual(errors, [
            "::error file=packages/php/a.stub.php,line=3::php:S1808: a finding",
            "::error file=packages/php/a.stub.php,line=3::php:S1808: a finding",
            "::error file=crates/a/src/hash.rs,line=9::rust:S4790: a finding",
        ])

    def test_an_issue_of_a_whole_file_is_named_at_its_first_line(self):
        self.assertEqual(sonar.judge([issue("php:S1451", line=None, at="b.php")]),
                         ["::error file=b.php,line=1::php:S1451: a finding"])

    def test_a_file_is_named_from_the_root_with_every_colon_after_the_project(self):
        self.assertEqual(sonar.path({"component": "nightworksio_lunarlight:docs/a:b.md"}), "docs/a:b.md")
        self.assertEqual(sonar.path({"component": "docs/a.md"}), "docs/a.md")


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

    def test_no_open_issue_and_a_gate_that_passed_succeed(self):
        self.assertEqual(self.run_main(["sonar.py"]),
                         (0, "sonar: SonarCloud holds no open issue, and the quality gate passed.\n"))

    def test_one_open_issue_fails_under_a_gate_that_passed(self):
        code, printed = self.run_main(["sonar.py"], json.dumps({"issues": [issue("typescript:S9999")],
                                                                "gate": PASSED}))
        self.assertEqual(code, 1)
        self.assertEqual(printed, "::error file=packages/ts/a.ts,line=3::typescript:S9999: a finding\n"
                                  "::error::SonarCloud holds 1 findings this run answers for.\n")

    def test_a_gate_that_failed_fails_with_no_open_issue(self):
        code, printed = self.run_main(["sonar.py"], json.dumps({"issues": [], "gate": FAILED}))
        self.assertEqual(code, 1)
        self.assertIn("new_reliability_rating: D", printed)
        self.assertIn("SonarCloud holds 2 findings this run answers for", printed)
        self.assertNotIn("holds no open issue", printed)

    def test_the_issues_and_the_gate_are_counted_together(self):
        code, printed = self.run_main(["sonar.py"], json.dumps({"issues": [issue("typescript:S1")] * 2,
                                                                "gate": {"projectStatus": {"status": "NONE"}}}))
        self.assertEqual(code, 1)
        self.assertIn("SonarCloud's quality gate is NONE, not OK", printed)
        self.assertIn("SonarCloud holds 3 findings this run answers for", printed)

    def test_anything_else_is_refused(self):
        for argv in [["sonar.py", "issues.json"], ["sonar.py", "--since", "2026-12-05T00:00:00Z"], []]:
            with self.subTest(argv=argv):
                self.assertEqual(self.run_main(argv), (2, ""))
        for given in ["", "[]", '{"issues": []}', '{"gate": {}}', "{"]:
            with self.subTest(given=given):
                self.assertEqual(self.run_main(["sonar.py"], given), (2, ""))


if __name__ == "__main__":
    unittest.main()
