"""When promote.py lets a commit on `next` become `main`, and promote.yml
waiting on the gate it reads: python3 -m unittest discover .github/scripts"""
import pathlib
import re
import unittest

import promote

ROOT = pathlib.Path(__file__).resolve().parents[2]


def run(name: str, conclusion: str | None, created: str = "2026-12-09T10:00:00Z", event: str = "push") -> dict:
    return {"name": name, "event": event, "created_at": created,
            "status": "completed" if conclusion else "in_progress", "conclusion": conclusion}


class Verdict(unittest.TestCase):
    def test_a_commit_every_gate_workflow_passed_is_ready(self):
        self.assertIsNone(promote.verdict([run(name, "success") for name in promote.GATE] + [run("sonar", "failure")]))

    def test_a_workflow_that_failed_is_running_or_has_not_run_holds_it(self):
        self.assertEqual(promote.verdict([run("ci", "failure"), run("php", None)]),
                         "ci ended failure; php is still running; security has not run")

    def test_the_latest_run_by_a_push_counts(self):
        runs = [run(name, "success") for name in promote.GATE]
        runs += [run("ci", "failure", "2026-12-09T11:00:00Z"), run("php", "failure", "2026-12-09T12:00:00Z", "schedule")]
        self.assertEqual(promote.verdict(runs), "ci ended failure")
        runs.append(run("ci", "success", "2026-12-09T13:00:00Z"))
        self.assertIsNone(promote.verdict(runs))


class Workflow(unittest.TestCase):
    def test_promote_yml_waits_on_the_gate_promote_py_reads(self):
        text = (ROOT / ".github/workflows/promote.yml").read_text()
        self.assertEqual(re.search(r"workflows: \[(.*)\]", text).group(1).split(", "), promote.GATE)
        self.assertIn('if [ -z "$TOKEN" ]', text)


if __name__ == "__main__":
    unittest.main()
