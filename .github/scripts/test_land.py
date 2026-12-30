"""land.py, which moves main to a pull request's head once its checks
passed, over a remote and a clone made for the test and an API answered
from JSON: python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "land.py"
REPOSITORY = "acme/app"
ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
# `gh api`, answered from FAKE_ANSWERS by the path it is given last; a
# listing GitHub pages is answered as one page, as `--slurp` reads it.
FAKE = """import json, os, sys
answer = json.loads(os.environ["FAKE_ANSWERS"]).get(sys.argv[-1])
if answer is None:
    sys.exit(3)
print(json.dumps([answer] if "--slurp" in sys.argv else answer))
"""


def run(name: str, ended: str | None, second: int, app: int | None = None) -> dict:
    """A completed check run as the API lists one, started `second` seconds
    into a minute; the helper that answers fills in the head it is on."""
    return {"name": name, "status": "completed", "conclusion": ended,
            "started_at": f"2026-01-02T03:04:{second:02d}Z", **({} if app is None else {"app": {"id": app}})}


class Land(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.git(self.root, "init", "-q", "--bare", "-b", "main", "remote.git")
        self.clone = self.root / "clone"
        self.git(self.root, "clone", "-q", str(self.root / "remote.git"), "clone")
        self.base = self.commit("a")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        self.head = self.commit("b")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/pull/5/head")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/heads/feat/b")
        self.git(self.clone, "reset", "-q", "--hard", self.base)
        (self.root / "fake.py").write_text(FAKE)

    def git(self, where: pathlib.Path, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=where, capture_output=True, text=True, check=True,
                              env={**os.environ, **ISOLATED}).stdout.strip()

    def commit(self, name: str) -> str:
        (self.clone / name).write_text(name)
        self.git(self.clone, "add", name)
        self.git(self.clone, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", name)
        return self.git(self.clone, "rev-parse", "HEAD")

    def remote_main(self) -> str:
        return self.git(self.root / "remote.git", "rev-parse", "main")

    def land(self, runs: list | None = None, statuses: list | None = None, **more) -> subprocess.CompletedProcess:
        pull = {"number": 5, "state": "open", "base": {"ref": "main"},
                "head": {"sha": self.head, "ref": "feat/b", "repo": {"full_name": REPOSITORY}},
                **more.pop("pull", {})}
        rules = more.pop("rules", [{"type": "deletion"}, {"type": "required_status_checks", "parameters": {
            "required_status_checks": [{"context": "test"}], "strict_required_status_checks_policy": False}}])
        answers = {
            f"repos/{REPOSITORY}/pulls?state=open&base=main&per_page=100": more.pop("pulls", [pull]),
            f"repos/{REPOSITORY}/rules/branches/main?per_page=100": rules,
            f"repos/{REPOSITORY}/commits/{self.head}/check-runs?per_page=100": {"check_runs": [
                {"head_sha": self.head, **run} for run in ([
                    {"name": "test", "status": "completed", "conclusion": "success"},
                    {"name": "docs", "status": "completed", "conclusion": "skipped"}] if runs is None else runs)]},
            f"repos/{REPOSITORY}/commits/{self.head}/status": {"statuses": statuses or []},
        }
        # Main's push runs, newest first, by workflow: how each ended, or
        # None where it has not, on main's head where it names no other.
        main = more.pop("main", {"ci": ["success"]})
        states = more.pop("states", {})
        answers[f"repos/{REPOSITORY}/actions/workflows?per_page=100"] = {"workflows": [
            {"id": at, "name": name, "state": states.get(name, "active")} for at, name in enumerate(main)]}
        for at, ends in enumerate(main.values()):
            ran = [end if isinstance(end, tuple) else (end, self.remote_main()) for end in ends]
            answers[f"repos/{REPOSITORY}/actions/workflows/{at}/runs?branch=main&event=push&per_page=10"] = {
                "workflow_runs": [{"id": 100 - age, "status": "completed" if end else "in_progress", "conclusion": end,
                                   "head_sha": sha, "html_url": f"https://runs/{100 - age}"}
                                  for age, (end, sha) in enumerate(ran)]}
        return subprocess.run([sys.executable, str(SCRIPT), "5", *more.pop("arguments", [])], cwd=self.clone, capture_output=True, text=True,
                              check=False, env={**os.environ, **ISOLATED, "GITHUB_REPOSITORY": REPOSITORY,
                                                "LAND_API": f"{sys.executable} {self.root / 'fake.py'}",
                                                "FAKE_ANSWERS": json.dumps(answers), **more})

    def test_a_pull_request_whose_checks_passed_lands_as_its_very_head(self):
        run = self.land()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)
        self.assertIn(f"moved main from {self.base[:12]} to {self.head[:12]}, #5's head", run.stdout)

    def heads(self) -> list[str]:
        return self.git(self.root / "remote.git", "for-each-ref", "--format=%(refname)", "refs/heads").split()

    def refused(self, said: str, **more) -> None:
        run = self.land(**more)
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn(said, run.stderr)
        self.assertEqual(self.remote_main(), self.base)
        self.assertIn("refs/heads/feat/b", self.heads())

    def test_the_branch_that_landed_is_deleted(self):
        run = self.land()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertTrue(run.stdout.rstrip().endswith("#5's head; deleted feat/b"), run.stdout)
        self.assertEqual(self.heads(), ["refs/heads/main"])

    def test_a_branch_pushed_to_since_its_head_was_checked_is_kept_and_named(self):
        self.git(self.clone, "reset", "-q", "--hard", self.head)
        later = self.commit("c")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/heads/feat/b")
        run = self.land()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)
        self.assertIn("; kept feat/b, which could not be deleted: ", run.stdout)
        self.assertEqual(self.git(self.root / "remote.git", "rev-parse", "feat/b"), later)

    def test_a_branch_that_is_not_ours_to_delete_is_kept_and_why_is_said(self):
        for head, said in [
            ({"repo": {"full_name": "fork/app"}}, "it is not a branch of this repository"),
            ({"repo": None}, "it is not a branch of this repository"),
            ({"ref": "main"}, "it is main"),
            ({"ref": None}, "the pull request names no branch"),
            ({"ref": "-feat"}, "'-feat' is no branch's name"),
            ({"ref": "feat..b"}, "'feat..b' is no branch's name"),
        ]:
            with self.subTest(head=head):
                pull = {"head": {"sha": self.head, "ref": "feat/b", "repo": {"full_name": REPOSITORY}, **head}}
                run = self.land(pull=pull)
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertTrue(run.stdout.rstrip().endswith(f"; kept its branch, as {said}"), run.stdout)
                self.assertEqual(self.remote_main(), self.head)
                self.assertIn("refs/heads/feat/b", self.heads())
                self.git(self.root / "remote.git", "update-ref", "refs/heads/main", self.base)

    def test_a_main_that_is_red_or_has_not_finished_takes_nothing_and_is_named(self):
        for end, said in [("failure", "is failure"), ("cancelled", "is cancelled"), ("timed_out", "is timed_out"),
                          ("startup_failure", "is startup_failure"), (None, "has not finished")]:
            with self.subTest(end=end):
                self.refused(f"main is not steady: ci {said} on {self.base[:12]} (https://runs/100). ",
                             main={"php": ["success"], "ci": [end, "success"]})

    def test_every_unsteady_workflow_is_named(self):
        self.refused("ci is failure on", main={"ci": ["failure"], "php": [None]})
        self.refused("; php has not finished on", main={"ci": ["failure"], "php": [None]})

    def test_a_workflow_the_head_did_not_start_is_held_to_its_last_push(self):
        older = "a" * 40
        self.refused(f"kit is failure on {older[:12]}", main={"ci": ["success"], "kit": [("failure", older)]})
        run = self.land(main={"ci": ["success", ("failure", older)], "kit": [("success", older)], "pins": [],
                              "docs": ["skipped"], "gone": ["failure"]}, states={"gone": "disabled_manually"})
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)

    def test_a_main_whose_runs_have_not_started_takes_nothing(self):
        """GitHub starts a push's runs a while after it, so main's last push but one still looks like the newest."""
        self.refused(f"no run of {self.base[:12]}, its head, has started", main={"ci": [("success", "a" * 40)]})

    def test_the_landing_that_repairs_main_says_what_it_repairs(self):
        arguments = ["--repairs", "ci's  rust / mutants"]
        run = self.land(main={"ci": ["failure"]}, arguments=arguments, DRY_RUN="1")
        self.assertIn("which repairs ci's rust / mutants, over: ci is failure on", run.stdout)
        run = self.land(main={"ci": ["failure"]}, arguments=arguments)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn(f"moved main from {self.base[:12]} to {self.head[:12]}, #5's head, which repairs "
                      "ci's rust / mutants, over: ci is failure on", run.stdout)
        self.assertEqual(self.remote_main(), self.head)

    def test_a_repair_is_held_to_its_own_checks_and_to_a_main_that_needs_it(self):
        arguments = ["--repairs", "ci"]
        self.refused("main is steady, so there is nothing for --repairs to repair", arguments=arguments)
        self.refused("test is failure", arguments=arguments, main={"ci": ["failure"]},
                     runs=[{"name": "test", "status": "completed", "conclusion": "failure"}])

    def test_a_repair_that_does_not_say_of_what_is_refused(self):
        for arguments in [["--repairs"], ["--repairs", " "], ["--force", "x"], ["--repairs", "a", "b"]]:
            with self.subTest(arguments=arguments):
                run = self.land(arguments=arguments, main={"ci": ["failure"]})
                self.assertEqual(run.returncode, 2)
                self.assertIn("usage: land.py", run.stderr)

    def test_a_dry_run_moves_nothing(self):
        run = self.land(DRY_RUN="1")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("would move main", run.stdout)
        self.assertTrue(run.stdout.rstrip().endswith("#5's head; would delete feat/b"), run.stdout)
        self.assertEqual(self.remote_main(), self.base)
        self.assertIn("refs/heads/feat/b", self.heads())
        run = self.land(DRY_RUN="1", pull={"head": {"sha": self.head, "ref": "main", "repo": None}})
        self.assertTrue(run.stdout.rstrip().endswith("; would keep its branch, as it is not a branch of this "
                                                     "repository"), run.stdout)

    def test_a_check_that_has_not_passed_or_none_at_all_holds_it_back(self):
        for runs, statuses, said in [
            ([{"name": "test", "status": "completed", "conclusion": "failure"}], [], "test is failure"),
            ([{"name": "test", "status": "in_progress", "conclusion": None}], [], "test is in_progress"),
            ([], [{"context": "sonar", "state": "pending"}], "sonar is pending"),
            ([], [], "test, which main requires, has not run on it"),
            ([{"name": "docs", "status": "completed", "conclusion": "success"}], [],
             "test, which main requires, has not run on it"),
            ([{"name": "test", "status": "completed", "conclusion": "neutral"}], [], "test is neutral"),
            ([{"name": "test", "status": "completed", "conclusion": "skipped"}], [], "test is skipped"),
        ]:
            with self.subTest(said=said):
                run = self.land(runs, statuses)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_check_main_does_not_require_may_end_neutral_or_skipped(self):
        run = self.land([{"name": "test", "status": "completed", "conclusion": "success"},
                         {"name": "lint", "status": "completed", "conclusion": "neutral"},
                         {"name": "docs", "status": "completed", "conclusion": "skipped"}])
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)

    def test_a_cancelled_run_that_a_later_run_of_its_check_replaced_does_not_count(self):
        # The later run is listed first and last, so the list's order says nothing.
        for runs in [
            [run("test", "cancelled", 1), run("test", "success", 2), run("docs", "skipped", 0)],
            [run("docs", "skipped", 0), run("test", "success", 2), run("test", "cancelled", 1)],
            [run("test", "cancelled", 1), run("test", "cancelled", 1), run("test", "success", 2)],
            [run("test", "success", 3), run("lint", "cancelled", 1), run("lint", "neutral", 2)],
            [run("test", "cancelled", 1, app=7), run("test", "success", 2, app=7), run("test", "success", 0, app=8)],
        ]:
            with self.subTest(runs=runs):
                done = self.land(runs)
                self.assertEqual(done.returncode, 0, done.stderr)
                self.assertEqual(self.remote_main(), self.head)
                self.git(self.root / "remote.git", "update-ref", "refs/heads/main", self.base)

    def test_a_cancelled_run_that_no_later_run_replaced_holds_it_back_and_is_named(self):
        again = "test is cancelled and no run of it started later; run it again"
        elsewhere = {**run("test", "success", 2), "head_sha": "f" * 40}
        for name, runs, said in [
            ("only cancelled", [run("test", "cancelled", 1)], again),
            ("passed, then cancelled", [run("test", "success", 1), run("test", "cancelled", 2)], again),
            ("a tie", [run("test", "cancelled", 1), run("test", "success", 1)], again),
            ("the later run is another check's", [run("test", "success", 0), run("lint", "cancelled", 1),
                                                  run("docs", "success", 2)],
             "lint is cancelled and no run of it started later; run it again"),
            ("the later run is another app's", [run("test", "cancelled", 1, app=7), run("test", "success", 2, app=8)],
             again),
            ("the later run is another commit's", [run("test", "cancelled", 1), elsewhere], again),
            ("the cancelled run tells no time", [{**run("test", "cancelled", 1), "started_at": None},
                                                 run("test", "success", 2)], again),
            ("the other run tells no time", [run("test", "cancelled", 1),
                                             {**run("test", "success", 2), "started_at": None}], again),
            ("a time that is no time", [run("test", "cancelled", 1),
                                        {**run("test", "success", 2), "started_at": "soon"}], again),
        ]:
            with self.subTest(name):
                done = self.land(runs)
                self.assertEqual(done.returncode, 1)
                self.assertIn(said, done.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_the_run_that_replaced_a_cancelled_one_is_judged_as_any_other(self):
        for name, runs, said in [
            ("it failed", [run("test", "cancelled", 1), run("test", "failure", 2)], "test is failure"),
            ("it timed out", [run("test", "cancelled", 1), run("test", "timed_out", 2)], "test is timed_out"),
            ("it runs yet", [run("test", "cancelled", 1), {**run("test", None, 2), "status": "in_progress"}],
             "test is in_progress"),
            ("it is queued", [run("test", "cancelled", 1), {**run("test", None, 2), "status": "queued"}],
             "test is queued"),
            ("main requires it and it was skipped", [run("test", "cancelled", 1), run("test", "skipped", 2)],
             "test is skipped"),
            ("the cancelled one has not completed", [{**run("test", "cancelled", 1), "status": "in_progress"},
                                                     run("test", "success", 2)], "test is cancelled"),
        ]:
            with self.subTest(name):
                done = self.land(runs)
                self.assertEqual(done.returncode, 1)
                self.assertIn(said, done.stderr)
                self.assertNotIn("run it again", done.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_run_that_failed_holds_it_back_whatever_ran_after_it(self):
        for ended in ["failure", "timed_out", "action_required", "stale"]:
            with self.subTest(ended=ended):
                done = self.land([run("test", ended, 1), run("test", "success", 2)])
                self.assertEqual(done.returncode, 1)
                self.assertIn(f"test is {ended}", done.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_run_of_another_commit_neither_passes_for_this_one_nor_lands_with_it(self):
        elsewhere = {**run("test", "success", 2), "head_sha": "f" * 40}
        done = self.land([elsewhere])
        self.assertEqual(done.returncode, 1)
        self.assertIn("test, which main requires, has not run on it", done.stderr)
        done = self.land([run("test", "success", 1), elsewhere])
        self.assertEqual(done.returncode, 1)
        self.assertIn("test ran on another commit", done.stderr)
        self.assertNotIn("has not run on it", done.stderr)
        self.assertEqual(self.remote_main(), self.base)

    def test_the_checks_required_are_required_s_lines_where_it_is_given(self):
        run = self.land(REQUIRED="test\nreport\n")
        self.assertEqual(run.returncode, 1)
        self.assertIn("report, which main requires, has not run on it", run.stderr)
        self.assertEqual(self.remote_main(), self.base)
        run = self.land([{"name": "report", "status": "completed", "conclusion": "success"}], rules=[],
                        REQUIRED="report")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.remote_main(), self.head)

    def test_a_main_that_requires_no_check_lands_nothing(self):
        for rules, env in [([], {}), ([{"type": "required_status_checks", "parameters": {}}], {}),
                           ([{"type": "required_status_checks", "parameters": {
                               "required_status_checks": [{"context": "test"}]}}], {"REQUIRED": "\n"})]:
            with self.subTest(rules=rules, env=env):
                run = self.land(rules=rules, **env)
                self.assertEqual(run.returncode, 1)
                self.assertIn("main requires no check", run.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_head_that_does_not_stand_on_main_is_never_pushed(self):
        self.commit("c")
        self.git(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        moved = self.remote_main()
        run = self.land()
        self.assertEqual(run.returncode, 1)
        self.assertIn("does not stand on main", run.stderr)
        self.assertEqual(self.remote_main(), moved)

    def test_a_pull_request_that_is_closed_to_another_branch_or_not_listed_is_refused(self):
        for more in [{"pull": {"state": "closed"}}, {"pull": {"base": {"ref": "next"}}}, {"pull": {"number": 6}},
                     {"pull": {"number": "5"}}, {"pulls": []}]:
            with self.subTest(more=more):
                run = self.land(**more)
                self.assertEqual(run.returncode, 1)
                self.assertIn("#5 is no open pull request to main", run.stderr)
                self.assertEqual(self.remote_main(), self.base)

    def test_a_number_that_is_no_number_is_refused(self):
        for number in ["five", "²", "1٥", "05", "-5", "5 6", ""]:
            with self.subTest(number=number):
                run = subprocess.run([sys.executable, str(SCRIPT), number], capture_output=True, text=True,
                                     check=False)
                self.assertEqual(run.returncode, 2)
                self.assertIn("usage: land.py", run.stderr)

    def test_a_remote_that_is_no_remote_s_name_is_refused_before_anything_is_fetched(self):
        for name in ["--upload-pack=touch here", "-o", "a/../b", ""]:
            with self.subTest(remote=name):
                run = self.land(REMOTE=name)
                self.assertEqual(run.returncode, 1)
                self.assertIn("is no remote's name", run.stderr)
                self.assertEqual(self.remote_main(), self.base)


if __name__ == "__main__":
    unittest.main()
