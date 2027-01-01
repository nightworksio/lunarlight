"""commits-base.sh, which passes over one range of ci.yml's `commits` job and no other, over a history made for the
test: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

SCRIPTS = pathlib.Path(__file__).resolve().parent
CI = (SCRIPTS.parent / "workflows/ci.yml").read_text()
SCRIPT = (SCRIPTS / "commits-base.sh").read_text()
ISOLATED = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


class PassedOver(unittest.TestCase):
    """A main of three commits, the second the one the exception names here, and two commits after it that land."""

    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.git("init", "-q")
        self.before, self.base, self.first, self.landed, self.after = (self.commit(each) for each in "abcde")
        self.script = self.root / "commits-base.sh"
        named = re.subn(r"(?m)^PASSED_OVER=[0-9a-f]{40}$", f"PASSED_OVER={self.base}", SCRIPT)
        self.assertEqual(named[1], 1)
        self.script.write_text(named[0])
        self.summary = self.root / "summary"

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True, check=True,
                              env=ISOLATED).stdout.strip()

    def commit(self, message: str) -> str:
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", message)
        return self.git("rev-parse", "HEAD")

    def asked(self, base: str, head: str, event: str, main: str) -> tuple[str, str]:
        """The base the job is given, and the summary, of a run at `head` where main stood at `main` before it."""
        self.git("checkout", "-q", head)
        self.summary.write_text("")
        # A push to main finds origin/main where it pushed it.
        self.git("update-ref", "refs/remotes/origin/main", head if event == "push" else main)
        ran = subprocess.run(["bash", str(self.script), base], cwd=self.root, capture_output=True, text=True,
                             check=True, env={**ISOLATED, "EVENT": event, "BEFORE": main if event == "push" else head,
                                              "GITHUB_STEP_SUMMARY": str(self.summary)})
        return ran.stdout.strip(), self.summary.read_text()

    def test_the_range_is_passed_over_before_it_lands_and_in_the_push_that_lands_it_and_said_to_be(self):
        # A preflight branch's run asks as a pull request's.
        for event in ("pull_request", "push"):
            with self.subTest(event=event):
                given, said = self.asked(self.base, self.landed, event, self.base)
                self.assertEqual(given, "")
                self.assertIn(f"checked nothing: the 2 commits after {self.base} are passed over", said)

    def test_a_merge_github_made_of_the_pull_request_is_no_commit_of_it(self):
        self.git("checkout", "-q", self.base)
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "merge", "-q", "--no-ff", "-m", "m", self.landed)
        _, said = self.asked(self.base, self.git("rev-parse", "HEAD"), "pull_request", self.base)
        self.assertIn("the 2 commits after", said)

    def test_any_other_base_is_checked_one_whose_range_holds_this_one_too(self):
        for base in (self.before, self.first, self.landed, self.base[:12], ""):
            for event in ("pull_request", "push"):
                with self.subTest(base=base, event=event):
                    self.assertEqual(self.asked(base, self.after, event, self.base), (base, ""))

    def test_the_same_base_is_checked_once_main_has_moved_past_it(self):
        # As where the run of the push that landed it was cancelled, and the
        # next push is held against the commit before.
        for event in ("pull_request", "push"):
            with self.subTest(event=event):
                self.assertEqual(self.asked(self.base, self.after, event, self.landed), (self.base, ""))

    def test_a_run_that_cannot_say_where_main_stood_is_checked(self):
        self.git("checkout", "-q", self.landed)
        for event in ("pull_request", "push"):
            ran = subprocess.run(["bash", str(self.script), self.base], cwd=self.root, capture_output=True, text=True,
                                 check=True, env={**ISOLATED, "EVENT": event, "BEFORE": ""})
            self.assertEqual(ran.stdout.strip(), self.base)


class Workflow(unittest.TestCase):
    def test_the_job_is_skipped_where_its_base_is_nothing_and_the_next_push_counts_that_as_answered(self):
        job = CI[CI.index("\n  commits:\n"):]
        self.assertIn("    if: ${{ needs.bases.outputs.commits != '' && ", job[:job.index("    steps:\n")])
        self.assertIn(' "commits=commits=commits" ', CI)
        self.assertIn('SKIPPED="$skipped" DECIDES="bases|reach" .github/scripts/green-base.sh', CI)

    def test_the_base_every_run_finds_is_handed_to_it(self):
        found = CI.index('if [ "$EVENT" = push ]; then base="$(ANSWERED=')
        asked = CI.index('if [ "$output" = commits ]; then base="$(.github/scripts/commits-base.sh "$base")"; fi')
        self.assertLess(found, asked)
        self.assertLess(asked, CI.index('echo "${output}=${base}" >> "$GITHUB_OUTPUT"'))


if __name__ == "__main__":
    unittest.main()
