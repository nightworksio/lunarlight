"""Which ledgers and proofs kit-ledger.sh takes of those the API lists, over
histories and artifacts made for the test:
python3 -m unittest discover .github/scripts"""
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

from test_kit_ledger import HERE, ISOLATED, Scratch, commit, git


# What of .github decides no proof, and what does though its name is near.
LET_OFF = (".github/scripts/test_kit_ledger.py", ".github/scripts/test_ts_mutants.py", ".github/scripts/kit_train_case.py")
DECIDING = (".github/scripts/ts-mutants.sh", ".github/scripts/affected.py", ".github/scripts/test_x.sh",
            ".github/scripts/a/test_x.py", ".github/workflows/test_x.py", ".github/workflows/kit-ts.yml",
            ".github/actions/mutants/action.yml")


def base(case: Scratch) -> str:
    """What the script of `case` wrote as its step's output."""
    return (case.root / "output").read_text().strip()


def proofs(case: Scratch) -> list[str]:
    return sorted(path.name for path in (case.root / "ledger").glob("proven-*"))


class Api(Scratch):
    """kit-ledger.sh over a fake API, which answers the listing of each name
    and the zip of each artifact."""

    def setUp(self):
        super().setUp()
        self.repository = self.root / "repository"
        self.repository.mkdir()
        git(self.repository, "init", "-q")
        self.old = commit(self.repository, {"a": "1"})
        self.new = commit(self.repository, {"a": "2"})
        self.answers: dict[str, str] = {}
        self.branches = ""
        self.fake = self.root / "fake.py"
        self.fake.write_text("import json, os, pathlib, sys\n"
                             "down = pathlib.Path(__file__).with_name('down')\n"
                             "if down.exists() and (left := int(down.read_text())):\n"
                             "    down.write_text(str(left - 1))\n"
                             "    sys.exit('{\"message\": \"Server Error\"}')\n"
                             "answers = json.loads(open(os.environ['FAKE']).read())\n"
                             "found = bytes.fromhex(answers[sys.argv[-1]])\n"
                             "pages = {'--paginate', '--slurp'} <= set(sys.argv[1:-1])\n"
                             "sys.stdout.buffer.write(b'[' + found + b']' if pages else found)\n")
        for name in ("proven", "pull"):
            self.listing(f"rust-mutants-ledger-{name}", [])
        self.made(9, self.new, "push")

    def artifact(self, id_: int, sha: str, created: str, files: dict[str, str], branch: str = "main",
                 fork: bool = False, expired: bool = False) -> dict:
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w") as archive:
            for name, text in files.items():
                archive.writestr(name, text)
        self.answers[f"repos/o/r/actions/artifacts/{id_}/zip"] = buffer.getvalue().hex()
        return {"id": id_, "expired": expired, "created_at": created,
                "workflow_run": {"id": 1000 + id_, "head_branch": branch, "head_sha": sha, "repository_id": 1,
                                 "head_repository_id": 2 if fork else 1}}

    # What makes each artifact: the run's event and its workflow's file.
    MAKERS = {"proven": ("schedule", ".github/workflows/whole.yml"), "pull": ("pull_request", "ci")}

    def made(self, run: int, head: str, event: str, path: str = ".github/workflows/ci.yml", called=()) -> None:
        """What the API says of a run, which called the workflows `called`, each a path and a commit."""
        self.answers[f"repos/o/r/actions/runs/{run}"] = json.dumps({
            "id": run, "head_sha": head, "event": event, "path": path,
            "referenced_workflows": [{"path": "o/r/.github/workflows/kit-rust.yml@refs/heads/x", "sha": f"{run}"},
                                     *({"path": where, "sha": at} for where, at in called)]}).encode().hex()

    def listing(self, name: str, artifacts: list[dict]) -> None:
        event, path = self.MAKERS.get(name.rsplit("-", 1)[1], ("push", "ci"))
        for each in artifacts:
            run = each["workflow_run"]
            self.made(run["id"], run["head_sha"], event, path.replace("ci", ".github/workflows/ci.yml@main")
                      if path == "ci" else path)
        self.answers[f"repos/o/r/actions/artifacts?name={name}&per_page=100"] = \
            json.dumps({"artifacts": artifacts}).encode().hex()

    def fetch(self, **more) -> subprocess.CompletedProcess:
        answers = self.root / "answers.json"
        answers.write_text(json.dumps(self.answers))
        output = self.root / "output"
        output.unlink(missing_ok=True)
        return subprocess.run(["bash", str(HERE / "kit-ledger.sh"), "rust-mutants-ledger", str(self.root / "ledger")],
                              cwd=self.repository, capture_output=True, text=True, check=False,
                              env={**os.environ, **ISOLATED, "FAKE": str(answers), "GITHUB_REPOSITORY": "o/r",
                                   "KIT_LEDGER_API": f"{sys.executable} {self.fake}", "GITHUB_OUTPUT": str(output),
                                   "BRANCHES": self.branches, "PAUSE": "0", "GITHUB_RUN_ID": "9",
                                   "WORKFLOW_REF": "o/r/.github/workflows/ci.yml@refs/heads/main",
                                   "PROVEN_BY": ".github/workflows/whole.yml", **more})


class Fetch(Api):
    """kit-ledger.sh over the ledgers of pushes."""

    def test_the_newest_backlog_head_holds_and_what_was_proven_after_it(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": "old\n"}),
            self.artifact(2, "f" * 40, "2026-12-03T00:00:00Z", {"backlog.txt": "elsewhere\n"}),
            self.artifact(3, self.new, "2026-12-02T00:00:00Z", {"backlog.txt": "new\n"}),
            self.artifact(4, self.new, "2026-12-04T00:00:00Z", {"backlog.txt": "fork\n"}, fork=True),
            self.artifact(5, self.new, "2026-12-04T00:00:00Z", {"backlog.txt": "branch\n"}, branch="topic"),
            self.artifact(6, self.new, "2026-12-04T00:00:00Z", {"backlog.txt": "expired\n"}, expired=True)])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(7, self.old, "2026-12-01T12:00:00Z", {"proven.txt": "before\n"}),
            self.artifact(8, self.old, "2026-12-02T12:00:00Z", {"proven.txt": "after\n"})])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(base(self), f"base={self.new}")
        ledger_ = self.root / "ledger"
        self.assertEqual((ledger_ / "backlog/backlog.txt").read_text(), "new\n")
        self.assertEqual((ledger_ / "backlog/commit").read_text().strip(), self.new)
        self.assertEqual([path.name for path in ledger_.glob("proven-*")], ["proven-8"])
        self.assertEqual((ledger_ / "proven-8/commit").read_text().strip(), self.old)

    def test_the_branch_pushed_to_and_the_default_branch_are_read_as_one_history(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": "main\n"}),
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"backlog.txt": "staging\n"}, branch="staging"),
            self.artifact(3, self.new, "2026-12-03T00:00:00Z", {"backlog.txt": "topic\n"}, branch="topic")])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(4, self.old, "2026-12-02T12:00:00Z", {"proven.txt": "nightly\n"})])
        self.branches = "staging main"
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(base(self), f"base={self.new}")
        self.assertEqual((self.root / "ledger/backlog/backlog.txt").read_text(), "staging\n")
        self.assertEqual([path.name for path in (self.root / "ledger").glob("proven-*")], ["proven-4"])
        # Main alone, as where BRANCHES is unset, reads none of staging's.
        self.branches = "main"
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(base(self), f"base={self.old}")

    def test_an_answer_the_api_fails_to_give_is_asked_for_again(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.new, "2026-12-01T00:00:00Z", {"backlog.txt": "kept\n"})])
        (self.root / "down").write_text("2")
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual((self.root / "ledger/backlog/backlog.txt").read_text(), "kept\n")

    def test_a_proof_of_a_commit_after_the_backlog_s_counts_whenever_it_was_made(self):
        landed = commit(self.repository, {"a": "3"})
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.new, "2026-12-26T01:32:10Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, landed, "2026-12-26T18:00:00Z", {"proven.txt": "after\n"}),
            self.artifact(3, landed, "2026-12-25T18:00:00Z", {"proven.txt": "before\n"}),
            self.artifact(4, landed, "2026-12-26T18:00:00Z", {"proven.txt": "fork\n"}, fork=True),
            self.artifact(5, "f" * 40, "2026-12-26T18:00:00Z", {"proven.txt": "elsewhere\n"}),
            self.artifact(6, landed, "2026-12-26T18:00:00Z", {"proven.txt": "gone\n"}, expired=True),
            # Of the backlog's own commit or one before it: the backlog was
            # made with it, so a mutant it holds was missed since.
            self.artifact(7, self.new, "2026-12-26T01:00:00Z", {"proven.txt": "same\n"}),
            self.artifact(8, self.old, "2026-12-26T01:00:00Z", {"proven.txt": "old\n"}),
            self.artifact(9, self.new, "2026-12-26T02:00:00Z", {"proven.txt": "again\n"})])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(base(self), f"base={self.new}")
        self.assertEqual(proofs(self), ["proven-2", "proven-3", "proven-9"])
        self.assertEqual((self.root / "ledger/proven-3/commit").read_text().strip(), landed)

    # Who did not make the artifact, though it bears the name: the same commit
    # and branch, by another event, another workflow or a run of another commit.
    def others(self, event: str, path: str = ".github/workflows/ci.yml"):
        other = "workflow_dispatch" if event == "push" else "push"
        yield "another event", (self.new, other, path)
        yield "another workflow", (self.new, event, ".github/workflows/other.yml")
        yield "another commit", (self.old, event, path)

    def test_a_backlog_no_push_of_the_caller_s_workflow_made_is_passed_over(self):
        for why, made in self.others("push"):
            with self.subTest(why):
                self.listing("rust-mutants-ledger", [
                    self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": "own\n"}),
                    self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"backlog.txt": ""})])
                self.made(1002, *made)
                run = self.fetch()
                self.assertEqual((run.returncode, base(self)), (0, f"base={self.old}"), run.stderr)
                self.assertIn("run 1002 at " + self.new + " is no run of .github/workflows/ci.yml by push", run.stdout)

    def test_a_proof_another_event_or_workflow_made_is_passed_over(self):
        self.listing("rust-mutants-ledger", [self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"})])
        self.fetch()
        self.assertEqual(proofs(self), ["proven-2"])
        (self.root / "ledger").rename(self.root / "taken")
        for why, made in self.others("schedule", ".github/workflows/whole.yml"):
            with self.subTest(why):
                self.made(1002, *made)
                self.assertEqual(self.fetch().returncode, 0)
                self.assertEqual(proofs(self), [])

    def test_with_no_workflow_named_what_a_night_proved_is_not_read(self):
        self.listing("rust-mutants-ledger", [self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"})])
        self.assertEqual(self.fetch(PROVEN_BY="").returncode, 0)
        self.assertEqual(proofs(self), [])

    def test_a_night_that_calls_no_kit_of_another_repository_is_taken(self):
        self.listing("rust-mutants-ledger", [self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"})])
        self.made(9, self.new, "push", called=[("k/k/.github/workflows/kit-rust.yml@main", "a")])
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(proofs(self), ["proven-2"])

    def test_what_a_night_proved_is_kept_where_a_test_of_the_scripts_changed_alone(self):
        self.listing("rust-mutants-ledger", [self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"})])
        commit(self.repository, dict.fromkeys(LET_OFF, "changed"))
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(proofs(self), ["proven-2"])
        for path in DECIDING:
            with self.subTest(path):
                shutil.rmtree(self.root / "ledger")
                commit(self.repository, {path: "changed"})
                self.assertEqual(self.fetch().returncode, 0)
                self.assertEqual(proofs(self), [])
                commit(self.repository, {path: None})

    def test_a_proof_made_under_other_ci_code_is_refused_and_a_backlog_is_not(self):
        self.listing("rust-mutants-ledger", [self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"})])
        commit(self.repository, {".github/scripts/kit-ledger.py": "changed"})
        run = self.fetch()
        self.assertEqual((run.returncode, base(self)), (0, f"base={self.old}"), run.stderr)
        self.assertEqual(proofs(self), [])
        self.assertEqual(run.stdout.count("what decides a proof under .github"), 1)

    def test_a_proof_under_the_nightly_s_name_is_read_of_the_pushed_branches_alone(self):
        self.listing("rust-mutants-ledger", [
            self.artifact(1, self.old, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"}, branch="topic"),
            self.artifact(3, self.new, "2026-11-30T00:00:00Z", {"proven.txt": "x\n"})])
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual(proofs(self), ["proven-3"])

    def test_without_a_backlog_the_proofs_after_the_fallback_count(self):
        self.listing("rust-mutants-ledger", [])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"}),
            self.artifact(3, self.old, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"})])
        self.assertEqual(self.fetch(FALLBACK=self.old).returncode, 0)
        self.assertEqual(base(self), "base=")
        self.assertEqual(proofs(self), ["proven-2"])

    def test_without_a_backlog_or_a_fallback_no_proof_counts(self):
        self.listing("rust-mutants-ledger", [])
        self.listing("rust-mutants-ledger-proven", [
            self.artifact(2, self.new, "2026-12-02T00:00:00Z", {"proven.txt": "x\n"})])
        self.assertEqual(self.fetch(FALLBACK="").returncode, 0)
        self.assertEqual(proofs(self), [])

    def test_without_a_backlog_head_holds_there_is_no_base(self):
        self.listing("rust-mutants-ledger", [self.artifact(2, "f" * 40, "2026-12-03T00:00:00Z", {"backlog.txt": ""})])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(base(self), "base=")
        self.assertIn("no push to main kept a ledger", run.stdout)
        self.assertFalse((self.root / "ledger/backlog").exists())


class Pull(Api):
    """kit-ledger.sh over the earlier runs of a pull request, whose base is
    `new` and whose branch has the commits `first` and `second`."""

    NAME = "rust-mutants-ledger-pull"

    def setUp(self):
        super().setUp()
        git(self.repository, "checkout", "-q", "-b", "topic", self.old)
        self.first = commit(self.repository, {"b": "1"})
        self.second = commit(self.repository, {"b": "2"})
        # No branch holds the merge an earlier run checked.
        self.earlier = self.merge(self.new, self.first)
        git(self.repository, "checkout", "-q", "--detach", self.merge(self.new, self.second))

    def merge(self, *parents: str, tree: str = "", told: list[str] | None = None) -> str:
        """A commit of `parents`, by default of the tree of their merge, whose parents the API tells."""
        tree = tree or git(self.repository, "merge-tree", "--write-tree", *parents[:2])
        made = git(self.repository, "commit-tree", tree, "-m", "m", *(word for each in parents for word in ("-p", each)))
        self.tell(made, list(parents) if told is None else told)
        return made

    def tell(self, made: str, parents: list[str]) -> None:
        self.answers[f"repos/o/r/git/commits/{made}"] = json.dumps({"parents": [{"sha": each} for each in parents]}).encode().hex()

    def proof(self, id_: int, head: str, checked: str | None, run: int = 0, **more) -> dict:
        files = {"proven.txt": "a:1:1: x\n", **({} if checked is None else {"checked": checked + "\n"})}
        found = self.artifact(id_, head, f"2026-12-{id_:02}T00:00:00Z", {**files, "reached.txt": "", "since.txt": ""},
                              **{"branch": "topic", **more})
        found["workflow_run"]["id"] = run or 1000 + id_
        return found

    def pull(self, **more) -> subprocess.CompletedProcess:
        run = self.fetch(**{"PULL_HEAD": self.second, "PULL_BRANCH": "topic", **more})
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(base(self), "base=")
        return run

    def test_every_run_of_the_branch_s_history_is_taken_at_the_merge_it_checked(self):
        last = self.merge(self.new, self.second)
        self.listing(self.NAME, [
            self.proof(1, self.first, self.earlier), self.proof(2, self.second, last),
            self.proof(3, self.first, self.earlier, fork=True), self.proof(4, self.first, self.earlier, branch="other"),
            self.proof(5, self.first, self.earlier, expired=True), self.proof(6, self.second, last, run=9)])
        self.pull()
        self.assertEqual(proofs(self), ["proven-1", "proven-2"])
        directory = self.root / "ledger/proven-1"
        self.assertEqual((directory / "commit").read_text(), self.earlier + "\n")
        # What the artifact itself says of what changed since is not read.
        self.assertEqual(sorted(path.name for path in directory.iterdir()), ["checked", "commit", "proven.txt", "pull"])

    def test_the_newest_are_taken_up_to_the_most(self):
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier),
                                 self.proof(2, self.second, self.merge(self.new, self.second))])
        self.pull(MOST="1")
        self.assertEqual(proofs(self), ["proven-2"])

    def test_a_run_of_a_commit_a_forced_push_dropped_proves_nothing(self):
        git(self.repository, "checkout", "-q", "-b", "dropped", self.first)
        dropped = commit(self.repository, {".github/scripts/kit-ledger.py": "forged"})
        self.listing(self.NAME, [self.proof(1, dropped, self.merge(self.new, dropped)),
                                 self.proof(2, "f" * 40, self.earlier)])
        self.assertIn("kit-ledger: 0 earlier runs", self.pull().stdout)
        self.assertEqual(proofs(self), [])

    def test_a_run_of_another_event_or_workflow_proves_nothing(self):
        for why, made in {"another event": (self.first, "push"),
                          "another workflow": (self.first, "pull_request", ".github/workflows/other.yml"),
                          "another commit": (self.second, "pull_request")}.items():
            with self.subTest(why):
                self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
                self.made(1001, *made)
                self.assertIn("is no run of .github/workflows/ci.yml by pull_request", self.pull().stdout)
                self.assertEqual(proofs(self), [])

    def test_a_test_of_the_scripts_that_changed_since_keeps_what_was_proved(self):
        for path, kept in [*((path, ["proven-1"]) for path in LET_OFF), *((path, []) for path in DECIDING)]:
            with self.subTest(path):
                git(self.repository, "checkout", "-q", "--detach", self.first)
                changed = commit(self.repository, {path: "changed"})
                git(self.repository, "checkout", "-q", "--detach", self.merge(self.new, changed))
                self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
                run = self.fetch(PULL_HEAD=changed, PULL_BRANCH="topic")
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertEqual(proofs(self), kept, run.stdout)

    def test_nothing_that_decides_a_proof_reads_what_is_let_off(self):
        read = re.compile(r"(?m)^(?!\s*#).*(?:\b(?:import|from) (?:test_|kit_train_case)|(?:python3?|unittest)\b.* \S*"
                          r"(?:test_\w+|kit_train_case)\.py)")
        tests = {path.name for path in HERE.glob("test_*.py")} | {"kit_train_case.py"}
        for path in sorted(HERE.parent.rglob("*")):
            if path.is_file() and path.suffix in (".py", ".sh", ".yml") and path.name not in tests:
                with self.subTest(path.name):
                    self.assertIsNone(read.search(path.read_text()))

    def test_ci_code_that_changed_since_or_was_reverted_proves_nothing(self):
        for path in (".github/scripts/kit-ledger.py", ".github/workflows/ci.yml", ".github/actions/a/action.yml"):
            with self.subTest(path):
                git(self.repository, "checkout", "-q", "--detach", self.first)
                changed = commit(self.repository, {path: "forged"})
                checked = self.merge(self.new, changed)
                reverted = commit(self.repository, {path: None})
                head = self.merge(self.new, reverted)
                git(self.repository, "checkout", "-q", "--detach", head)
                self.listing(self.NAME, [self.proof(1, changed, checked), self.proof(2, self.first, self.earlier)])
                # The pull request's next run, and the push that lands it.
                for more in ({"PULL_HEAD": reverted, "PULL_BRANCH": "topic"}, {"FALLBACK": self.old}):
                    run = self.fetch(**more)
                    self.assertEqual(run.returncode, 0, run.stderr)
                    self.assertEqual(proofs(self), ["proven-2"])
                    self.assertIn("so what run 1001 proved is not taken", run.stdout)
                    (self.root / "ledger").rename(pathlib.Path(tempfile.mkdtemp(dir=self.root)) / "ledger")

    def test_a_kit_of_another_repository_at_another_commit_proves_nothing(self):
        kit = "k/k/.github/workflows/kit-rust.yml@main"
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
        self.made(9, self.second, "pull_request", called=[(kit, "a")])
        for at, taken in (("b", []), ("a", ["proven-1"])):
            with self.subTest(at):
                self.made(1001, self.first, "pull_request", called=[(kit, at)])
                self.pull()
                self.assertEqual(proofs(self), taken)

    def test_where_this_run_cannot_be_told_nothing_is_proven(self):
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
        del self.answers["repos/o/r/actions/runs/9"]
        self.pull()
        self.assertEqual(proofs(self), [])

    def test_a_commit_that_is_not_the_run_s_own_merge_proves_nothing(self):
        tree = git(self.repository, "rev-parse", f"{self.second}^{{tree}}")
        git(self.repository, "checkout", "-q", "-b", "elsewhere", self.old)
        elsewhere = commit(self.repository, {"c": "1"})
        git(self.repository, "checkout", "-q", "--detach", self.merge(self.new, self.second))
        said = {"another run's merge": self.merge(self.new, self.second), "the head itself": self.first,
                "a tree that is not the merge's": self.merge(self.new, self.first, tree=tree),
                "a base no history here holds": self.merge(elsewhere, self.first),
                "a third parent": self.merge(self.new, self.first, self.old),
                "parents the API tells otherwise": self.merge(self.new, self.first, told=[self.new, self.second]),
                "an option": "--upload-pack=x", "nothing": None, "what nobody has": "e" * 40}
        self.tell(self.first, [self.old])
        self.tell("e" * 40, [self.new, self.first])
        for why, checked in said.items():
            with self.subTest(why):
                self.listing(self.NAME, [self.proof(1, self.first, checked)])
                self.assertIn("names no merge it is known to have checked", self.pull().stdout)
                self.assertEqual(proofs(self), [])

    def test_a_merge_no_branch_holds_is_asked_of_the_remote(self):
        remote = self.root / "remote"
        git(self.repository, "branch", "-q", "kept", self.earlier)
        subprocess.run(["git", "clone", "-q", "--no-local", str(self.repository), str(remote)], check=True,
                       env={**os.environ, **ISOLATED})
        fresh = self.root / "fresh"
        git(self.repository, "branch", "-q", "-D", "kept")
        subprocess.run(["git", "clone", "-q", "--no-local", str(self.repository), str(fresh)], check=True,
                       env={**os.environ, **ISOLATED})
        git(fresh, "remote", "set-url", "origin", str(remote))
        self.assertNotEqual(subprocess.run(["git", "cat-file", "-e", self.earlier], cwd=fresh, capture_output=True,
                                           check=False).returncode, 0)
        self.repository = fresh
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
        self.pull()
        self.assertEqual(proofs(self), ["proven-1"])

    def test_with_no_answer_the_change_is_taken_whole(self):
        self.pull()
        self.listing(self.NAME, [self.proof(1, self.first, self.earlier)])
        del self.answers[f"repos/o/r/git/commits/{self.earlier}"]
        self.pull()
        self.assertEqual(proofs(self), [])

    def test_the_push_that_lands_the_change_judges_each_run_by_the_same_rules(self):
        git(self.repository, "checkout", "-q", "-b", "dropped", self.first)
        dropped = commit(self.repository, {"d": "1"})
        forged = self.merge(self.new, dropped)
        # Landed by a merge, so main holds the branch.
        git(self.repository, "checkout", "-q", "--detach", self.merge(self.new, self.second))
        self.listing("rust-mutants-ledger", [
            self.artifact(20, self.new, "2026-12-01T00:00:00Z", {"backlog.txt": ""})])
        self.listing(self.NAME, [self.proof(2, self.first, self.earlier), self.proof(3, dropped, forged),
                                 self.proof(4, self.second, self.earlier)])
        run = self.fetch()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(base(self), f"base={self.new}")
        self.assertEqual(proofs(self), ["proven-2"])
        self.assertTrue((self.root / "ledger/proven-2/pull").exists())
        # One made before the backlog, of a commit that does not follow it.
        self.listing("rust-mutants-ledger", [
            self.artifact(20, self.new, "2026-12-30T00:00:00Z", {"backlog.txt": ""})])
        (self.root / "ledger").rename(self.root / "before")
        self.fetch()
        self.assertEqual(proofs(self), [])


if __name__ == "__main__":
    unittest.main()
