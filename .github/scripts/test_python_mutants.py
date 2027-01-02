"""What a shard tests of the Python packages' mutants and what it missed
(python-mutants.py), over sessions made for the test, what Cosmic Ray is
installed from, and the shards python.yml deals their files over: python3 -m unittest discover .github/scripts"""
import contextlib
import enum
import io
import json
import os
import pathlib
import random
import re
import subprocess
import sys
import tempfile
import tomllib
import types
import unittest
import unittest.mock

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
mutants = __import__("python-mutants")

WRITTEN = """from __future__ import annotations


def count(names: list[str] | None, é: int | None = None) -> int | None:
    if len(names or []) == 0:
        return 1 | 2
    return None
"""
EQUAL = "core/ReplaceComparisonOperator_Eq_LtE"
OR = "core/ReplaceBinaryOperator_BitOr_Add"
SKIP = f"""[[skip]]
file = "a.py"
operator = "{EQUAL}"
line = "if len(names or []) == 0:"
reason = "a length is never below nought"
"""


class TestOutcome(enum.Enum):
    SURVIVED = "survived"
    KILLED = "killed"


class WorkerOutcome(enum.Enum):
    NORMAL = "normal"
    SKIPPED = "skipped"
    EXCEPTION = "exception"


def item(operator: str, line: int, column: int) -> types.SimpleNamespace:
    return types.SimpleNamespace(mutations=[types.SimpleNamespace(
        module_path=pathlib.Path("a.py"), operator_name=operator, occurrence=0, start_pos=(line, column))])


def result(outcome: TestOutcome, output: str = "", worker: WorkerOutcome = WorkerOutcome.NORMAL) -> types.SimpleNamespace:
    return types.SimpleNamespace(test_outcome=outcome, output=output, worker_outcome=worker)


SURVIVED = result(TestOutcome.SURVIVED)


class Verdict(unittest.TestCase):
    def setUp(self):
        root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(contextlib.chdir(root))
        pathlib.Path("a.py").write_text(WRITTEN, encoding="utf-8")
        pathlib.Path("mutants.toml").write_text("# none\n")

    def judge(self, completed: list, pending: list = ()) -> tuple[int, str]:
        db = types.SimpleNamespace(completed_work_items=completed, pending_work_items=list(pending))
        work_db = types.ModuleType("cosmic_ray.work_db")
        work_db.WorkDB = types.SimpleNamespace(Mode=types.SimpleNamespace(open="open"))
        work_db.use_db = lambda path, mode: contextlib.nullcontext(db)
        work_item = types.ModuleType("cosmic_ray.work_item")
        work_item.TestOutcome, work_item.WorkerOutcome = TestOutcome, WorkerOutcome
        modules = {"cosmic_ray": types.ModuleType("cosmic_ray"), "cosmic_ray.work_db": work_db,
                   "cosmic_ray.work_item": work_item}
        said = io.StringIO()
        with unittest.mock.patch.dict(sys.modules, modules), contextlib.redirect_stdout(said), \
                contextlib.redirect_stderr(said):
            code = mutants.main(["missed", "session.sqlite", "mutants.toml"])
        return code, said.getvalue()

    def test_a_mutant_the_tests_notice_passes(self):
        code, said = self.judge([(item(EQUAL, 5, 25), result(TestOutcome.KILLED))])
        self.assertEqual(code, 0, said)
        self.assertIn("1 mutants, 0 missed", said)

    def test_what_survives_runs_out_of_time_or_never_runs_fails(self):
        for why, completed, pending in [
                ("survived", [(item(EQUAL, 5, 25), SURVIVED)], []),
                ("its tests ran out of time", [(item(EQUAL, 5, 25), result(TestOutcome.KILLED, "timeout"))], []),
                ("the worker ended", [(item(EQUAL, 5, 25), result(TestOutcome.KILLED, "", WorkerOutcome.EXCEPTION))], []),
                ("never run", [], [item(EQUAL, 5, 25)])]:
            with self.subTest(why=why):
                code, said = self.judge(completed, pending)
                self.assertEqual(code, 1, said)
                self.assertIn(f"a.py:5 {EQUAL} #0: {why}", said)

    def test_a_mutant_named_with_its_reason_is_told_and_passes(self):
        pathlib.Path("mutants.toml").write_text(SKIP)
        code, said = self.judge([(item(EQUAL, 5, 25), SURVIVED)])
        self.assertEqual(code, 0, said)
        self.assertIn("survived, skipped: a length is never below nought", said)
        # Another operator on the line, the operator on another line, and one
        # never run are not what was skipped.
        for completed, pending in [([(item(OR, 5, 17), SURVIVED)], []), ([(item(EQUAL, 6, 17), SURVIVED)], []),
                                   ([], [item(EQUAL, 5, 25)])]:
            self.assertEqual(self.judge(completed, pending)[0], 1)

    def test_a_mutant_of_another_shard_is_not_counted(self):
        code, said = self.judge([(item(EQUAL, 5, 25), result(None, "not of this shard", WorkerOutcome.SKIPPED))])
        self.assertEqual(code, 0, said)
        self.assertIn("0 mutants, 0 missed", said)

    def test_each_mutant_is_one_shard_s_whatever_order_a_session_gives_them_in(self):
        items = [item(operator, line, column) for operator in [EQUAL, OR] for line in [5, 6] for column in range(9)]
        found = []
        for shard in range(5):
            random.Random(shard).shuffle(items)
            own, others = mutants.dealt(items, shard, 5)
            self.assertEqual(len(own) + len(others), len(items))
            self.assertIn(len(own), [7, 8])
            found += [id(each) for each in own]
        self.assertEqual(sorted(found), sorted(id(each) for each in items))

    def test_an_annotation_python_keeps_as_text_is_no_shard_s_and_no_other(self):
        line = WRITTEN.split("\n")[3]
        bars = [found.start() for found in re.finditer(r"\|", line)]
        self.assertEqual(len(bars), 3)
        # The default beside an annotation is run, and so is the body.
        run = [item(OR, 4, line.index(" = None")), item(OR, 6, 17)]
        own, others = mutants.dealt([item(OR, 4, column) for column in bars] + run, 0, 1)
        self.assertEqual((len(own), len(others)), (2, 3))
        self.assertEqual({id(each) for each in own}, {id(each) for each in run})
        # Without the import Python works the annotation out.
        pathlib.Path("a.py").write_text("\n" + WRITTEN.split("\n", 1)[1], encoding="utf-8")
        self.assertEqual(len(mutants.dealt([item(OR, 4, bars[0])], 0, 1)[0]), 1)

    def test_a_call_that_names_no_shard_there_is_is_refused(self):
        for argv in [["deal", "s", "3", "3"], ["deal", "s", "-1", "3"], ["deal", "s", "0"], ["missed", "s"], []]:
            with self.subTest(argv=argv), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(mutants.main(argv), 2)

    def test_a_skip_of_nothing_or_without_a_reason_is_refused(self):
        for written in [SKIP.replace("== 0:", "== 7:"), SKIP.replace('"a.py"', '"b.py"'),
                        SKIP.replace("a length is never below nought", " "), SKIP.replace("reason", "why"),
                        "skip = 3\n", "other = 1\n", "[[skip\n"]:
            with self.subTest(written=written):
                pathlib.Path("mutants.toml").write_text(written)
                self.assertEqual(self.judge([])[0], 2)

    def test_the_packages_skips_are_each_of_a_line_that_is_there(self):
        with contextlib.chdir(ROOT / "packages/python"):
            mutants.skips(pathlib.Path("mutants.toml"))


class Lock(unittest.TestCase):
    def test_every_package_from_the_index_comes_as_a_wheel(self):
        # python.sh installs with --no-build, so one that comes as source
        # alone stops the step that takes it before it starts.
        locked = tomllib.loads((ROOT / "packages/python/uv.lock").read_text())["package"]
        taken = [package for package in locked if "registry" in package["source"]]
        self.assertIn("cosmic-ray", [package["name"] for package in taken])
        self.assertEqual([package["name"] for package in taken if not package.get("wheels")], [])


class Shards(unittest.TestCase):
    def planned(self, root: pathlib.Path, base: str) -> subprocess.CompletedProcess:
        return subprocess.run(["bash", str(root / ".github/scripts/python.sh"), "shards"], capture_output=True,
                              text=True, check=False, env={**os.environ, "BASE": base})

    def test_a_change_has_eight_shards_for_each_file_up_to_32(self):
        root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        git = ["git", "-C", str(root), "-c", "user.name=t", "-c", "user.email=t@example.com",
               "-c", "commit.gpgsign=false"]
        (root / ".github/scripts").mkdir(parents=True)
        for name in ("python.sh", "steps.sh"):
            (root / ".github/scripts" / name).write_text((HERE / name).read_text())
        source = root / "packages/python/a/src/a"
        source.mkdir(parents=True)
        (root / "packages/python/pyproject.toml").write_text('[tool.uv.workspace]\nmembers = ["a"]\n')
        (root / "packages/python/a/pyproject.toml").write_text('[project]\nname = "a"\n')

        def commit() -> str:
            subprocess.run([*git, "add", "-A"], check=True, capture_output=True)
            subprocess.run([*git, "commit", "-qm", "x"], check=True, capture_output=True)
            return subprocess.run([*git, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()

        subprocess.run([*git, "init", "-q"], check=True, capture_output=True)
        base = commit()
        for count, shards in [(0, 1), (1, 8), (3, 24), (40, 32)]:
            with self.subTest(count=count):
                for index in range(count):
                    (source / f"f{index}.py").write_text("x = 1\n")
                if count:
                    commit()
                run = self.planned(root, base)
                self.assertEqual((run.returncode, json.loads(run.stdout)), (0, list(range(shards))), run.stderr)
        self.assertEqual(self.planned(root, "0" * 40).returncode, 2)

    def test_python_yml_runs_the_shards_it_is_told(self):
        workflow = (ROOT / ".github/workflows/python.yml").read_text()
        self.assertIn('echo "shards=$(BASE="$base" .github/scripts/python.sh shards)" >> "$GITHUB_OUTPUT"', workflow)
        self.assertIn("        shard: ${{ fromJSON(needs.bases.outputs.shards) }}\n", workflow)
        self.assertIn("          SHARDS: ${{ strategy.job-total }}\n", workflow)

    def test_a_preflight_branch_is_held_against_main(self):
        workflow = (ROOT / ".github/workflows/python.yml").read_text()
        bases = workflow[workflow.index("\n  bases:\n"):workflow.index("\n  python-coverage:\n")]
        self.assertIn('if [[ "$GITHUB_REF" == refs/heads/preflight/* ]]; then\n'
                      '            base="$(git merge-base origin/main HEAD)"\n', bases)


if __name__ == "__main__":
    unittest.main()
