"""red.py's reading of the runs and what it does to the issue, against an
API answered from JSON: python3 -m unittest discover .github/scripts"""
import datetime
import pathlib
import re
import unittest
import urllib.error

import red

ROOT = pathlib.Path(__file__).resolve().parents[2]
REPOSITORY = "nightworksio/lunarlight"
NOW = datetime.datetime(2026, 12, 9, 12, 0, tzinfo=datetime.UTC)
LOG = """2026-12-09T03:00:00.0000000Z ##[group]Run cargo fmt
2026-12-09T03:00:01.0000000Z ##[error]src/lib.rs:3: a line is too long
2026-12-09T03:00:02.0000000Z ##[error]Process completed with exit code 1.
"""


def run(number: int, event: str, conclusion: str, created: str, **more) -> dict:
    return {"id": number * 10, "run_number": number, "event": event, "conclusion": conclusion,
            "created_at": created, "head_sha": f"{number:040d}", "display_title": more.get("title", "x"),
            "html_url": f"https://github.com/{REPOSITORY}/actions/runs/{number * 10}",
            "head_repository": {"full_name": more.get("repository", REPOSITORY)},
            "head_branch": more.get("branch", "main")}


class Fake:
    """The API, answered from `runs` (workflow to its runs, newest first),
    `jobs` (run id to its jobs) and `issues`; what is written is kept."""

    def __init__(self, runs=None, jobs=None, issues=None, label=True, standing=None):
        self.repository = REPOSITORY
        self.standing = standing or {"status": "identical", "ahead_by": 0, "behind_by": 0}
        self.runs, self.jobs, self.issues, self.label = runs or {}, jobs or {}, issues or [], label
        self.written: list[tuple[str, str, dict]] = []

    def get(self, path: str):
        if found := re.fullmatch(r"actions/workflows/(\w+)\.yml/runs\?branch=(\w+)&event=(\w+)"
                                 r"&status=completed&per_page=10", path):
            workflow, branch, event = found.groups()
            return {"workflow_runs": [item for item in self.runs.get(workflow, [])
                                      if item["event"] == event and item["head_branch"] == branch]}
        if found := re.fullmatch(r"actions/runs/(\d+)/jobs\?filter=latest&per_page=100&page=([1-9]\d*)", path):
            held = self.jobs.get(int(found.group(1)), [])
            first = (int(found.group(2)) - 1) * 100
            return {"total_count": len(held), "jobs": held[first:first + 100]}
        if path == "compare/main...next":
            if isinstance(self.standing, Exception):
                raise self.standing
            return self.standing
        if path == "issues?labels=ci-red&state=open&per_page=10":
            return self.issues
        raise AssertionError(f"red.py asked for {path}")

    def log(self, job: int) -> str:
        if job == 404:
            raise urllib.error.URLError("gone")
        return LOG

    def missing(self, path: str) -> bool:
        assert path == "labels/ci-red"
        return not self.label

    def call(self, method: str, path: str, body: dict | None = None, raw: bool = False):
        self.written.append((method, path, body or {}))
        return {"number": 7} if path == "issues" else {}


def green() -> dict:
    """A run of each kind, each green and on time."""
    return {
        "ci": [run(2, "push", "success", "2026-12-09T11:00:00Z", branch="next"),
               run(1, "schedule", "success", "2026-12-09T02:17:00Z")],
        "security": [run(3, "push", "success", "2026-12-09T11:00:00Z", branch="next")],
        "kit": [run(19, "push", "success", "2026-12-09T11:00:00Z", branch="next")],
        "sonar": [run(4, "push", "success", "2026-12-09T11:00:00Z")],
        "fuzz": [run(5, "schedule", "success", "2026-12-09T03:47:00Z")],
        "whole": [run(6, "schedule", "success", "2026-12-09T03:41:00Z")],
        "pins": [run(8, "schedule", "success", "2026-12-07T04:00:00Z")],
        "release": [run(18, "schedule", "success", "2026-12-09T04:53:00Z")],
        "codeql": [run(9, "push", "success", "2026-12-09T11:00:00Z"),
                   run(10, "schedule", "success", "2026-12-08T06:00:00Z")],
    }


def reds(fake: Fake) -> list[str]:
    return sorted(entry.key for entry in red.entries(fake, NOW) if entry.red)


class Reading(unittest.TestCase):
    def test_every_run_green_and_on_time_is_green(self):
        self.assertEqual(reds(Fake(green())), [])

    def test_a_failed_or_unstarted_latest_run_is_red(self):
        for conclusion in ["failure", "timed_out", "startup_failure"]:
            runs = green()
            runs["sonar"].insert(0, run(11, "push", conclusion, "2026-12-09T11:30:00Z"))
            with self.subTest(conclusion=conclusion):
                self.assertEqual(reds(Fake(runs)), ["sonar push"])

    def test_a_later_green_run_of_the_same_kind_clears_it(self):
        runs = green()
        runs["sonar"].append(run(11, "push", "failure", "2026-12-09T10:00:00Z"))
        self.assertEqual(reds(Fake(runs)), [])

    def test_a_push_does_not_answer_for_the_nightly_run(self):
        runs = green()
        runs["ci"][1] = run(1, "schedule", "failure", "2026-12-09T02:17:00Z")
        self.assertEqual(reds(Fake(runs)), ["ci scheduled"])

    def test_a_night_of_whole_answers_only_for_its_own_day(self):
        runs = green()
        runs["whole"].append(run(12, "schedule", "failure", "2026-12-08T03:41:00Z"))
        self.assertEqual(reds(Fake(runs)), ["whole Tuesday"])
        runs["whole"].insert(0, run(13, "workflow_dispatch", "success", "2026-12-09T09:00:00Z",
                                    title="whole, day 2"))
        self.assertEqual(reds(Fake(runs)), [])

    def test_a_cancelled_run_and_a_fork_s_main_say_nothing(self):
        runs = green()
        runs["sonar"].insert(0, run(14, "push", "cancelled", "2026-12-09T11:30:00Z"))
        runs["ci"].insert(0, run(15, "push", "failure", "2026-12-09T11:30:00Z", repository="someone/fork",
                                 branch="next"))
        self.assertEqual(reds(Fake(runs)), [])

    def test_the_gate_s_pushes_are_read_on_next_and_the_rest_on_main(self):
        runs = green()
        # A push of the gate to main, of before the gate ran on next, answers for nothing.
        runs["ci"].insert(0, run(20, "push", "failure", "2026-12-09T11:30:00Z"))
        self.assertEqual(reds(Fake(runs)), [])
        runs["kit"].insert(0, run(21, "push", "failure", "2026-12-09T11:30:00Z", branch="next"))
        runs["sonar"].insert(0, run(22, "push", "failure", "2026-12-09T11:30:00Z", branch="next"))
        self.assertEqual(reds(Fake(runs)), ["kit push"])
        runs["codeql"].insert(0, run(23, "push", "failure", "2026-12-09T11:30:00Z"))
        self.assertEqual(reds(Fake(runs)), ["codeql push", "kit push"])

    def test_next_that_does_not_hold_main_is_red_and_says_what_to_do(self):
        def line(standing) -> str:
            return next(entry for entry in red.entries(Fake(green(), standing=standing), NOW)
                        if entry.key == "next holds main").line
        self.assertEqual(line({"status": "ahead", "ahead_by": 3, "behind_by": 0}),
                         "- [x] **next holds main**: next is 3 commits past main")
        self.assertEqual(reds(Fake(green(), standing={"status": "ahead", "ahead_by": 3, "behind_by": 0})), [])
        behind = {"status": "behind", "ahead_by": 0, "behind_by": 2}
        self.assertEqual(reds(Fake(green(), standing=behind)), ["next holds main"])
        self.assertIn("next is 2 commits behind main, so main is not moved: main took commits", line(behind))
        apart = line({"status": "diverged", "ahead_by": 4, "behind_by": 1})
        self.assertIn("next and main are apart, 4 commits on next and 1 on main", apart)
        self.assertIn("main is never forced", apart)
        gone = urllib.error.HTTPError("u", 404, "Not Found", None, None)
        self.assertEqual(line(gone), "- [ ] **next holds main**: there is no branch next")
        with self.assertRaises(urllib.error.HTTPError):
            line(urllib.error.HTTPError("u", 500, "Server Error", None, None))

    def test_a_schedule_that_did_not_run_in_its_window_is_red(self):
        runs = green()
        runs["fuzz"] = [run(5, "schedule", "success", "2026-12-08T09:59:00Z")]
        runs["pins"] = []
        self.assertEqual(reds(Fake(runs)), ["fuzz on time", "pins on time"])

    def test_a_failed_job_is_named_with_its_link_and_first_errors(self):
        runs = green()
        runs["security"].insert(0, run(16, "push", "failure", "2026-12-09T11:30:00Z", branch="next"))
        jobs = {160: [{"id": 1, "name": "gitleaks", "conclusion": "failure", "html_url": "https://j/1"},
                      {"id": 404, "name": "other", "conclusion": "timed_out", "html_url": "https://j/2"},
                      {"id": 3, "name": "fine", "conclusion": "success", "html_url": "https://j/3"},
                      {"id": 5, "name": "mutants shard 6", "conclusion": "cancelled", "html_url": "https://j/5"}]}
        line = next(entry.line for entry in red.entries(Fake(runs, jobs), NOW) if entry.red)
        self.assertIn("[`gitleaks`](https://j/1) ended failure", line)
        self.assertIn("`src/lib.rs:3: a line is too long`", line)
        self.assertNotIn("exit code", line)
        self.assertIn("[`other`](https://j/2) ended timed_out\n    - `(its log could not be read)`", line)
        self.assertNotIn("fine", line)
        self.assertIn("[`mutants shard 6`](https://j/5) ended cancelled", line)

    def test_a_failed_job_past_the_first_page_of_the_run_s_jobs_is_named(self):
        runs = green()
        runs["ci"].insert(0, run(18, "push", "failure", "2026-12-09T11:30:00Z", branch="next"))
        fine = [{"id": 1000 + number, "name": f"shard {number}", "conclusion": "success",
                 "html_url": f"https://j/{1000 + number}"} for number in range(200)]
        jobs = {180: [*fine, {"id": 9, "name": "ts / mutants", "conclusion": "failure", "html_url": "https://j/9"}]}
        line = next(entry.line for entry in red.entries(Fake(runs, jobs), NOW) if entry.red)
        self.assertIn("[`ts / mutants`](https://j/9) ended failure", line)
        self.assertNotIn("did not start", line)

    def test_a_run_with_no_failed_job_says_why(self):
        runs = green()
        runs["security"].insert(0, run(17, "push", "startup_failure", "2026-12-09T11:30:00Z", branch="next"))
        line = next(entry.line for entry in red.entries(Fake(runs), NOW) if entry.red)
        self.assertIn("did not start", line)


class Errors(unittest.TestCase):
    def test_the_exit_code_is_kept_only_where_nothing_else_was_said(self):
        self.assertEqual(red.errors(LOG), ["src/lib.rs:3: a line is too long"])
        self.assertEqual(red.errors("2026-12-09T03:00:00.1Z ##[error]Failed with exit code: 1"),
                         ["Failed with exit code: 1"])
        self.assertEqual(red.errors("2026-12-09T03:00:00.1Z ##[error]Process completed with exit code 2."),
                         ["Process completed with exit code 2."])

    def test_only_the_first_few_are_kept(self):
        log = "".join(f"2026-12-09T03:00:00.1Z ##[error]finding {index}\n" for index in range(9))
        self.assertEqual(len(red.errors(log)), red.ERRORS_PER_JOB)


class Issue(unittest.TestCase):
    def failing(self) -> dict:
        runs = green()
        runs["sonar"].insert(0, run(11, "push", "failure", "2026-12-09T11:30:00Z"))
        return runs

    def test_green_with_no_issue_writes_nothing(self):
        fake = Fake(green())
        self.assertEqual(red.report(fake, NOW), "every watched workflow is green")
        self.assertEqual(fake.written, [])

    def test_red_with_no_issue_makes_the_label_and_opens_one(self):
        fake = Fake(self.failing(), label=False)
        self.assertEqual(red.report(fake, NOW), "opened #7: sonar push")
        (method, path, label), (_, made, issue) = fake.written
        self.assertEqual((method, path, label["name"]), ("POST", "labels", "ci-red"))
        self.assertEqual((made, issue["labels"]), ("issues", ["ci-red"]))
        self.assertIn("- [ ] **sonar push**", issue["body"])
        self.assertIn("- [x] **ci push**", issue["body"])

    def test_an_existing_label_is_not_made_again(self):
        fake = Fake(self.failing())
        red.report(fake, NOW)
        self.assertEqual([path for _, path, _ in fake.written], ["issues"])

    def test_a_newly_red_workflow_updates_the_issue_and_says_so(self):
        fake = Fake(self.failing(), issues=[{"number": 3, "body": "- [x] **sonar push**: success"}])
        self.assertEqual(red.report(fake, NOW), "updated #3: sonar push")
        self.assertEqual([(method, path) for method, path, _ in fake.written],
                         [("PATCH", "issues/3"), ("POST", "issues/3/comments")])
        self.assertEqual(fake.written[1][2]["body"], "Red: sonar push.")

    def test_a_workflow_still_red_updates_the_issue_quietly(self):
        fake = Fake(self.failing(), issues=[{"number": 3, "body": "- [ ] **sonar push**: failure"}])
        red.report(fake, NOW)
        self.assertEqual([(method, path) for method, path, _ in fake.written], [("PATCH", "issues/3")])

    def test_all_green_ticks_every_box_and_closes_the_issue(self):
        fake = Fake(green(), issues=[{"number": 3, "body": "- [ ] **sonar push**: failure"},
                                     {"number": 4, "pull_request": {}}])
        self.assertEqual(red.report(fake, NOW), "closed #3")
        (method, path, change), = fake.written
        self.assertEqual((method, path, change["state"]), ("PATCH", "issues/3", "closed"))
        self.assertNotIn("- [ ]", change["body"])


class Workflow(unittest.TestCase):
    TEXT = (ROOT / ".github/workflows/red.yml").read_text()

    def test_red_yml_watches_the_workflows_red_py_reads(self):
        listed = re.search(r"workflows: \[(.*)\]", self.TEXT).group(1).split(", ")
        self.assertEqual(sorted(listed), sorted(red.WATCHED))
        for workflow in red.WATCHED:
            text = (ROOT / f".github/workflows/{workflow}.yml").read_text()
            self.assertRegex(text, rf"(?m)^name: {workflow}$")

    def test_each_workflow_s_pushes_are_read_on_the_branch_its_push_runs_on(self):
        for workflow in red.WATCHED:
            text = (ROOT / f".github/workflows/{workflow}.yml").read_text()
            on = re.search(r"(?ms)^on:\n(.*?)^\S", text).group(1)
            found = re.search(r"(?m)^  push:\n    branches: \[(.*)\]$", on)
            with self.subTest(workflow=workflow):
                if found:
                    self.assertEqual(found.group(1).split(", "), [red.branch(workflow, "push")])
                for event in ["schedule", "workflow_dispatch"]:
                    self.assertEqual(red.branch(workflow, event), "main")

    def test_each_scheduled_workflow_has_a_window_longer_than_its_period(self):
        for workflow in red.WATCHED:
            text = (ROOT / f".github/workflows/{workflow}.yml").read_text()
            crons = re.findall(r'cron: "([^"]+)"', text)
            with self.subTest(workflow=workflow):
                if not crons:
                    self.assertNotIn(workflow, red.WINDOWS)
                    continue
                minute, hour, day, month, weekday = crons[0].split()
                period = datetime.timedelta(days=1 if weekday == "*" else 7)
                self.assertEqual((day, month), ("*", "*"))
                self.assertGreater(red.WINDOWS[workflow], period)


if __name__ == "__main__":
    unittest.main()
