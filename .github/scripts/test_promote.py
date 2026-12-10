"""When promote.py moves main to a commit on `next`, how it reads next
standing behind or apart from main, and the workflows that run on each
branch: python3 -m unittest discover .github/scripts"""
import contextlib
import io
import os
import pathlib
import re
import subprocess
import tempfile
import unittest
from unittest import mock

import promote

ROOT = pathlib.Path(__file__).resolve().parents[2]
# The workflows a push to main runs, each on what the gate passed on next.
ON_MAIN = ["codeql", "fuzz", "scorecard", "sonar"]


def run(name: str, conclusion: str | None, created: str = "2026-12-09T10:00:00Z", event: str = "push",
        sha: str = "a" * 40) -> dict:
    return {"name": name, "event": event, "created_at": created, "head_sha": sha,
            "status": "completed" if conclusion else "in_progress", "conclusion": conclusion}


def gate(sha: str, conclusion: str | None = "success", created: str = "2026-12-09T10:00:00Z") -> list[dict]:
    return [run(name, conclusion, created, sha=sha) for name in promote.GATE]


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


class Choose(unittest.TestCase):
    # Newest first, as rev-list gives them: d was pushed last, b before it,
    # and a and c are commits within a batch, which no workflow ran on.
    D, C, B, A = "d" * 40, "c" * 40, "b" * 40, "a" * 40
    COMMITS = [D, C, B, A]

    def test_the_newest_commit_the_gate_passed_is_taken(self):
        self.assertEqual(promote.choose(self.COMMITS, gate(self.B) + gate(self.D))[0], self.D)

    def test_an_older_green_commit_is_taken_where_a_newer_one_is_red_or_running(self):
        for conclusion in ["failure", "cancelled", None]:
            with self.subTest(conclusion=conclusion):
                target, said = promote.choose(self.COMMITS, gate(self.B) + gate(self.D, conclusion))
                self.assertEqual(target, self.B)
                self.assertIn(self.B, said)

    def test_nothing_is_taken_where_no_pushed_commit_passed_and_why_is_said_of_the_newest(self):
        target, said = promote.choose(self.COMMITS, gate(self.B, "failure") + gate(self.D, None))
        self.assertIsNone(target)
        self.assertEqual(said, "dddddddd, the newest commit pushed, waits: ci is still running; php is still "
                               "running; security is still running; no earlier commit pushed past main passed either")
        self.assertEqual(promote.choose(self.COMMITS, [])[1],
                         "no gate workflow has run on the 4 commits next holds past main")

    def test_a_workflow_of_paths_holds_its_commit_and_every_later_one_until_a_later_run_passes(self):
        runs = gate(self.B) + gate(self.D) + [run("kit", "failure", sha=self.B)]
        target, said = promote.choose(self.COMMITS, runs)
        self.assertIsNone(target)
        self.assertIn("kit ended failure on bbbbbbbb", said)
        runs.append(run("kit", "success", "2026-12-09T11:00:00Z", sha=self.D))
        self.assertEqual(promote.choose(self.COMMITS, runs)[0], self.D)

    def test_a_workflow_of_paths_that_did_not_run_or_ran_on_what_main_holds_holds_nothing(self):
        self.assertEqual(promote.choose(self.COMMITS, gate(self.D))[0], self.D)
        old = "0" * 40
        self.assertEqual(promote.choose(self.COMMITS, gate(self.D) + [run("kit", "failure", sha=old)])[0], self.D)

    def test_a_workflow_of_paths_that_failed_after_a_commit_holds_only_the_later_ones(self):
        runs = gate(self.B) + gate(self.D) + [run("kit", "failure", sha=self.D)]
        self.assertEqual(promote.choose(self.COMMITS, runs)[0], self.B)


class History(unittest.TestCase):
    """decide() over a history made for the test, where origin/main and
    origin/next are set by hand as the promote's fetch sets them."""

    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.git("init", "-q", "-b", "main")
        self.base = self.commit("base")

    def git(self, *arguments: str) -> str:
        isolated = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True,
                              check=True, env=isolated).stdout.strip()

    def commit(self, name: str, parent: str | None = None, *merged: str) -> str:
        if parent:
            self.git("checkout", "-q", "--detach", parent)
        (self.root / name).write_text(name)
        self.git("add", name)
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", name)
        if merged:
            self.git("-c", "user.name=t", "-c", "user.email=t@t", "merge", "-q", "--no-ff", "-m", "merge", *merged)
        return self.git("rev-parse", "HEAD")

    def refs(self, main: str, next_: str) -> None:
        self.git("update-ref", "refs/remotes/origin/main", main)
        self.git("update-ref", "refs/remotes/origin/next", next_)

    def test_next_ahead_moves_main_to_the_newest_commit_the_gate_passed(self):
        one = self.commit("one")
        two = self.commit("two")
        self.refs(self.base, two)
        self.assertEqual(promote.decide(self.root, gate(one) + gate(two, "failure")),
                         (0, one, [f"{one} passed every gate workflow"]))

    def test_next_where_main_is_moves_nothing(self):
        self.refs(self.base, self.base)
        self.assertEqual(promote.decide(self.root, gate(self.base)), (0, None, [f"main is next, {self.base}"]))

    def test_next_behind_main_is_reported_and_moves_nothing(self):
        ahead = self.commit("ahead")
        self.refs(ahead, self.base)
        code, target, said = promote.decide(self.root, gate(ahead))
        self.assertEqual((code, target), (1, None))
        self.assertTrue(said[0].startswith(f"::error::next ({self.base[:8]}) is behind main ({ahead[:8]})"))
        self.assertIn("git push origin origin/main:refs/heads/next", said[0])

    def test_next_apart_from_main_is_reported_and_moves_nothing(self):
        on_main = self.commit("main-only")
        on_next = self.commit("next-only", self.base)
        self.refs(on_main, on_next)
        code, target, said = promote.decide(self.root, gate(on_next))
        self.assertEqual((code, target), (1, None))
        self.assertTrue(said[0].startswith(f"::error::next ({on_next[:8]}) is apart from main ({on_main[:8]})"))
        self.assertIn("main is never forced", said[0])

    def test_a_commit_merged_into_next_that_does_not_hold_main_is_never_taken(self):
        main = self.commit("main")
        side = self.commit("side", self.base)
        merge = self.commit("next", main, side)
        self.refs(main, merge)
        self.assertEqual(promote.decide(self.root, gate(side))[:2], (0, None))
        self.assertEqual(promote.decide(self.root, gate(side) + gate(merge))[:2], (0, merge))

    def test_main_writes_the_target_and_its_exit_code(self):
        one = self.commit("one")
        self.refs(self.base, one)
        output = self.root / "output"
        env = {"GH_TOKEN": "t", "GITHUB_REPOSITORY": "o/r", "GITHUB_OUTPUT": str(output)}
        with mock.patch.dict(os.environ, env), mock.patch.object(promote, "runs", return_value=gate(one)), \
                contextlib.chdir(self.root), contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(promote.main(["promote.py"]), 0)
            self.refs(one, self.base)
            self.assertEqual(promote.main(["promote.py"]), 1)
        self.assertEqual(output.read_text(), f"target={one}\ntarget=\n")
        self.assertIn(f"promote: {one} passed every gate workflow\n::error::next", said.getvalue())
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(promote.main(["promote.py", "sha"]), 2)


def pushed(workflow: str) -> list[str] | None:
    """The branches a workflow runs on a push to, or None where no push starts it."""
    text = (ROOT / f".github/workflows/{workflow}.yml").read_text()
    on = re.search(r"(?ms)^on:\n(.*?)^\S", text).group(1)
    found = re.search(r"(?m)^  push:\n    branches: \[(.*)\]$", on)
    return found.group(1).split(", ") if found else None


class Workflow(unittest.TestCase):
    TEXT = (ROOT / ".github/workflows/promote.yml").read_text()

    def test_promote_yml_waits_on_the_gate_promote_py_reads(self):
        self.assertEqual(re.search(r"workflows: \[(.*)\]", self.TEXT).group(1).split(", "),
                         promote.GATE + promote.PATHS)
        self.assertIn(f"branches: [{promote.NEXT}]", self.TEXT)
        self.assertIn('if [ -z "$KEY" ]', self.TEXT)
        self.assertIn("  workflow_dispatch:\n", self.TEXT)

    def test_the_move_is_a_fast_forward_of_main_and_never_forced(self):
        pushes = re.findall(r"git push .*", self.TEXT)
        self.assertEqual(pushes, ['git push "git@github.com:${REPOSITORY}.git" "${TARGET}:refs/heads/main"'])
        code = "\n".join(line for line in self.TEXT.splitlines() if not line.lstrip().startswith("#"))
        self.assertNotRegex(code, r"--force|\+\$\{TARGET\}|\s-f\b")

    def test_the_move_is_pushed_with_the_deploy_key_to_the_pinned_github_com_alone(self):
        self.assertIn("KEY: ${{ secrets.PROMOTE_KEY }}", self.TEXT)
        self.assertNotIn("PROMOTE_TOKEN", self.TEXT)
        self.assertNotIn("x-access-token", self.TEXT)
        # github.com's ed25519 key as https://api.github.com/meta publishes it.
        self.assertIn('echo "github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl" '
                      '> "${ssh}/known_hosts"', self.TEXT)
        command = re.search(r'GIT_SSH_COMMAND="(.*)"', self.TEXT).group(1).split()
        for option in ["-F none", "-o IdentitiesOnly=yes", "-o StrictHostKeyChecking=yes",
                       "-o UserKnownHostsFile=${ssh}/known_hosts", "-o HostKeyAlgorithms=ssh-ed25519"]:
            with self.subTest(option=option):
                self.assertIn(option, " ".join(command))
        self.assertIn('install -m 600 /dev/null "${ssh}/key"', self.TEXT)
        self.assertIn("GH_TOKEN: ${{ github.token }}", self.TEXT)

    def test_every_dependabot_update_is_made_against_next(self):
        text = (ROOT / ".github/dependabot.yml").read_text()
        entries = re.split(r"(?m)^  - package-ecosystem: ", text)[1:]
        self.assertTrue(entries)
        for entry in entries:
            with self.subTest(ecosystem=entry.split()[0]):
                self.assertIn(f"\n    target-branch: {promote.NEXT}\n", entry)

    def test_the_gate_runs_on_a_push_to_next_alone(self):
        for workflow in promote.GATE + promote.PATHS:
            with self.subTest(workflow=workflow):
                self.assertEqual(pushed(workflow), [promote.NEXT])

    def test_main_runs_only_what_reads_what_main_holds(self):
        on_main = [path.stem for path in sorted((ROOT / ".github/workflows").glob("*.yml"))
                   if promote.MAIN in (pushed(path.stem) or [])]
        self.assertEqual(on_main, ON_MAIN)


if __name__ == "__main__":
    unittest.main()
