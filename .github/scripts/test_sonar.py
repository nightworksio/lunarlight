"""sonar.py's judging of SonarCloud's open issues, and the baseline it holds
them to, which never rises: python3 -m unittest discover .github/scripts"""
import contextlib
import io
import json
import pathlib
import subprocess
import tempfile
import unittest

import sonar

ROOT = pathlib.Path(__file__).resolve().parents[2]
PATH = ".github/sonar-baseline.json"
BASELINE = {"approved": {"php:S1808": "the layout is php-cs-fixer's",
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
                                     issue("typescript:S7780", OLD)], BASELINE, SINCE)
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


class Main(unittest.TestCase):
    def run_main(self, argv: list[str]) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            code = sonar.main(argv)
        return code, out.getvalue()

    def test_the_issues_file_is_read_and_judged(self):
        with tempfile.TemporaryDirectory() as directory:
            issues = pathlib.Path(directory) / "issues.json"
            issues.write_text(json.dumps([issue("typescript:S9999", NEW)]))
            self.assertEqual(self.run_main(["sonar.py", str(issues), "--since", SINCE])[0], 1)
            issues.write_text("[]")
            code, printed = self.run_main(["sonar.py", str(issues), "--since", SINCE])
            self.assertEqual(code, 0)
            self.assertIn("nothing this run answers for", printed)

    def test_anything_else_is_refused(self):
        for argv in [["sonar.py"], ["sonar.py", "a", "--until", "b"], ["sonar.py", "a", "b", "c", "d"]]:
            with self.subTest(argv=argv):
                self.assertEqual(self.run_main(argv)[0], 2)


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

    def test_an_approval_is_a_reason_or_a_reason_and_the_files_it_holds_for(self):
        baseline = json.loads((ROOT / PATH).read_text())
        for rule, approval in baseline["approved"].items():
            with self.subTest(rule=rule):
                if isinstance(approval, str):
                    self.assertTrue(approval)
                    continue
                self.assertEqual(set(approval), {"reason", "at"})
                self.assertTrue(approval["reason"])
                self.assertTrue(approval["at"])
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
