"""ci.yml's report of a run, the weekly trend of the workflows, and the
report job reading every other job: python3 -m unittest discover .github/scripts"""
import datetime
import pathlib
import re
import unittest
from unittest import mock

import report
import trend

ROOT = pathlib.Path(__file__).resolve().parents[2]


class Report(unittest.TestCase):
    def test_a_job_that_failed_timed_out_or_was_cancelled_fails_the_report(self):
        found = report.report({"test": {"result": "success"}, "bench": {"result": "skipped"},
                               "clippy": {"result": "failure"}, "wasm": {"result": "cancelled"}, "odd": {}})
        self.assertEqual(found["failed"], ["clippy", "odd", "wasm"])
        self.assertEqual(list(found["jobs"]), ["bench", "clippy", "odd", "test", "wasm"])

    def test_the_table_names_each_job_and_what_failed(self):
        text = report.table(report.report({"test": {"result": "success"}, "fmt": {"result": "failure"}}))
        self.assertIn("Failed: `fmt`.", text)
        self.assertIn("| `test` | success |", text)
        self.assertIn("Failed: none.", report.table(report.report({"test": {"result": "success"}})))

    def test_the_report_job_reads_every_other_job_of_ci(self):
        text = (ROOT / ".github/workflows/ci.yml").read_text()
        jobs = re.findall(r"(?m)^  ([a-z][a-z-]*):\n", text.split("\njobs:\n", 1)[1])
        needs = re.search(r"(?m)^  report:\n(?:    .*\n)*?    needs: \[(.*)\]", text).group(1).split(", ")
        self.assertEqual(sorted(needs), sorted(job for job in jobs if job != "report"))


NOW = datetime.datetime(2026, 12, 9, 12, tzinfo=datetime.UTC)


def run(name: str, conclusion: str, start: str, end: str, path: str = "") -> dict:
    return {"name": name, "conclusion": conclusion, "status": "completed", "run_started_at": start,
            "updated_at": end, "path": path or f".github/workflows/{name}.yml"}


class Trend(unittest.TestCase):
    def test_each_workflow_s_week_is_summed(self):
        rows = trend.summed([
            run("ci", "success", "2026-12-09T10:00:00Z", "2026-12-09T10:30:00Z"),
            run("ci", "failure", "2026-12-08T10:00:00Z", "2026-12-08T10:10:00Z"),
            run("ci", "cancelled", "2026-12-08T09:00:00Z", "2026-12-08T09:20:00Z"),
            run("ci", "success", "2026-11-20T10:00:00Z", "2026-11-20T11:00:00Z"),
            run("cargo in /", "success", "2026-12-09T10:00:00Z", "2026-12-09T10:05:00Z", "dynamic/dependabot"),
            {**run("fuzz", "success", "2026-12-09T10:00:00Z", "2026-12-09T10:05:00Z"), "status": "in_progress"},
        ], NOW)
        self.assertEqual(rows, [{"workflow": "ci", "runs": 3, "failed": 1, "minutes": 60, "median": 20}])

    def test_the_table_has_a_row_to_each_workflow(self):
        text = trend.table([{"workflow": "ci", "runs": 3, "failed": 1, "minutes": 60, "median": 20}])
        self.assertIn("| ci | 3 | 1 | 60 | 20 |", text)
        self.assertIn("## The last 7 days on next and main", text)

    def test_the_runs_of_next_and_main_are_read(self):
        asked = []

        def branch_runs(token, repository, since, branch):
            asked.append(branch)
            return [run("ci", "success", "2026-12-09T10:00:00Z", "2026-12-09T10:30:00Z") | {"head_branch": branch}]

        with mock.patch.object(trend, "branch_runs", branch_runs):
            found = trend.runs("t", "o/r", NOW)
        self.assertEqual(asked, ["next", "main"])
        self.assertEqual([item["head_branch"] for item in found], ["next", "main"])


if __name__ == "__main__":
    unittest.main()
