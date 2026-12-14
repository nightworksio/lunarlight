"""The shards ts-shards.py cuts the TypeScript packages' source into, which
the shards of `ts / mutants` take, over trees made for the test and over the
packages: python3 -m unittest discover .github/scripts"""
import itertools
import json
import pathlib
import random
import re
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
shards = __import__("ts-shards")

# What a shard may weigh, about as many mutants: at the 41 a minute of the
# slowest package a runner was seen to test, ical's, and some 15% more
# mutants than its weight says, a shard of it takes about 70 of the 110
# minutes its command is given, with its first run of the tests and the
# type checker's start inside the rest. The packages outgrow it when they
# grow by about a tenth, and ci.yml's `mutants-shards` grows then.
MOST = 2500


def ci_ts_job() -> str:
    text = (ROOT / ".github/workflows/ci.yml").read_text()
    found = re.search(r"^  ts:\n((?:    .*\n|\n)*)", text, re.M)
    if found is None:
        raise AssertionError("ci.yml has no job ts")
    return found.group(1)


def asked() -> int:
    """The count of shards ci.yml's ts job asks the kit for."""
    found = re.search(r"^      mutants-shards: ([0-9]+)$", ci_ts_job(), re.M)
    if found is None:
        raise AssertionError("ci.yml's ts job sets no mutants-shards")
    return int(found.group(1))


class Weight(unittest.TestCase):
    def test_what_stryker_mutates_weighs_and_a_comment_does_not(self):
        self.assertEqual(shards.weight("const a = b === c ? 'x' : \"y\";\n"), 4)
        self.assertEqual(shards.weight("if (a && !b) {\n    return `${c}`;\n}\n"), 6)
        self.assertEqual(shards.weight("/**\n * if a === b { return 'x' }\n */\n// if (a) { b++ }\n"), 0)
        self.assertEqual(shards.weight("  /* if */ const a = 1;\n"), 0)

    def test_a_string_weighs_once_whatever_it_holds(self):
        self.assertEqual(shards.weight("'if (a === b) { return c; }'"), 1)
        self.assertEqual(shards.weight("'a\\'b'"), 1)


class Cut(unittest.TestCase):
    def test_neighbours_are_cut_as_evenly_as_runs_can_be(self):
        self.assertEqual(shards.cut([5, 5, 5, 5], 2), [0, 0, 1, 1])
        self.assertEqual(shards.cut([10, 1, 1, 1], 2), [0, 1, 1, 1])
        self.assertEqual(shards.cut([1, 1, 1, 10], 3), [0, 0, 0, 1])
        self.assertEqual(shards.cut([3, 3, 3], 5), [0, 1, 2])
        self.assertEqual(shards.cut([4, 4], 1), [0, 0])
        self.assertEqual(shards.cut([], 3), [])
        self.assertEqual(shards.cut([0, 0, 0], 2), [0, 0, 0])

    def test_no_cut_into_runs_has_a_lighter_heaviest_run(self):
        draw = random.Random(7)
        for _ in range(300):
            weights = [draw.randint(0, 20) for _ in range(draw.randint(1, 8))]
            count = draw.randint(1, 5)
            owner = shards.cut(weights, count)
            with self.subTest(weights=weights, count=count):
                self.assertEqual(len(owner), len(weights))
                self.assertEqual(owner[0], 0)
                self.assertTrue(all(b - a in (0, 1) for a, b in itertools.pairwise(owner)))
                self.assertLess(owner[-1], count)
                best = min(heaviest(weights, edges) for size in range(min(count, len(weights)))
                           for edges in itertools.combinations(range(1, len(weights)), size))
                self.assertEqual(heaviest(weights, cuts(owner)), best)


def cuts(owner: list[int]) -> tuple[int, ...]:
    return tuple(index for index in range(1, len(owner)) if owner[index] != owner[index - 1])


def heaviest(weights: list[int], edges: tuple[int, ...]) -> int:
    bounds = [0, *edges, len(weights)]
    return max(sum(weights[a:b]) for a, b in itertools.pairwise(bounds))


class Tree(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name, text in {"a/src/a.ts": "if (a) { b(); }\n" * 4, "a/src/deep/b.ts": "x === y;\n" * 4,
                           "b/src/c.ts": "'c';\n" * 8, "b/src/d.d.ts": "{\n" * 2, "tools/vectors.ts": "a < b;\n" * 8,
                           "tools/sizes.ts": "if (a) {}\n", "a/test/a.test.ts": "if (a) {}\n",
                           "a/README.md": "if\n", "src/e.ts": "if\n"}.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text)

    def answer(self, *argv: str) -> str:
        return shards.answer(list(argv), self.root)

    def test_the_files_are_those_the_configuration_mutates_in_the_order_of_their_paths(self):
        self.assertEqual(shards.files(self.root),
                         ["a/src/a.ts", "a/src/deep/b.ts", "b/src/c.ts", "b/src/d.d.ts", "tools/vectors.ts"])

    def test_each_file_is_one_shard_s_and_neighbours_share_one(self):
        self.assertEqual([self.answer("files", str(shard), "3") for shard in range(3)],
                         ["a/src/a.ts,a/src/deep/b.ts", "b/src/c.ts,b/src/d.d.ts", "tools/vectors.ts"])
        self.assertEqual(self.answer("files", "0", "1"),
                         "a/src/a.ts,a/src/deep/b.ts,b/src/c.ts,b/src/d.d.ts,tools/vectors.ts")
        self.assertEqual([self.answer("files", str(shard), "9") for shard in (5, 8)], ["", ""])

    def test_a_shard_takes_the_ranges_on_its_own_files(self):
        ranges = "a/src/a.ts:1-2,b/src/c.ts:3-3,tools/vectors.ts:5-8,a/src/a.ts:4-4,gone/src/x.ts:1-1"
        self.assertEqual(self.answer("ranges", "0", "3", ranges), "a/src/a.ts:1-2,a/src/a.ts:4-4")
        self.assertEqual(self.answer("ranges", "1", "3", ranges), "b/src/c.ts:3-3")
        self.assertEqual(self.answer("ranges", "2", "3", ranges), "tools/vectors.ts:5-8")
        self.assertEqual(self.answer("ranges", "1", "3", ""), "")

    def test_the_plan_runs_the_shards_that_hold_a_line_and_one_where_none_does(self):
        self.assertEqual(self.answer("plan", "3"), "[0,1,2]")
        self.assertEqual(self.answer("plan", "9"), "[0,1,2,3,4]")
        self.assertEqual(self.answer("plan", "3", "tools/vectors.ts:1-1,b/src/c.ts:1-1"), "[1,2]")
        self.assertEqual(self.answer("plan", "3", "gone/src/x.ts:1-1"), "[0]")
        self.assertEqual(self.answer("plan", "3", ""), "[0]")

    def test_what_cannot_be_read_is_refused(self):
        for argv in [["files", "3", "3"], ["files", "0", "0"], ["files", "-1", "2"], ["files", "0", "two"],
                     ["ranges", "0", "2", "a/src/a.ts"], ["ranges", "0", "2", "a/src/a.ts:1"],
                     ["ranges", "0", "2", ":1-2"], ["plan"], ["plan", "2", "x", "y"], ["shards", "2"], []]:
            with self.subTest(argv=argv):
                with self.assertRaises(ValueError):
                    self.answer(*argv)

    def test_the_script_prints_the_answer_and_exits_2_on_what_it_cannot_read(self):
        run = subprocess.run([sys.executable, str(HERE / "ts-shards.py"), "plan", "0"], capture_output=True,
                             text=True, check=False)
        self.assertEqual((run.returncode, run.stdout), (2, ""))
        self.assertIn("ts-shards: '0' is no count of shards", run.stderr)
        run = subprocess.run([sys.executable, str(HERE / "ts-shards.py"), "plan", "1"], capture_output=True,
                             text=True, check=True)
        self.assertEqual(run.stdout, "[0]\n")


class Packages(unittest.TestCase):
    def test_the_files_are_those_stryker_config_js_mutates(self):
        config = (ROOT / "packages/ts/stryker.config.js").read_text()
        found = re.search(r"^    mutate: \[(.*)\],$", config, re.M)
        self.assertIsNotNone(found)
        self.assertEqual(re.findall(r"'([^']*)'", found.group(1)), shards.MUTATE)

    def test_ci_runs_the_shards_ts_mutants_sh_plans(self):
        job = ci_ts_job()
        self.assertIn('      mutants: .github/scripts/ts-mutants.sh "$BASE"\n', job)
        self.assertIn('      mutants-plan: .github/scripts/ts-mutants.sh --plan "$BASE"\n', job)

    def test_every_file_is_mutated_by_one_of_ci_s_shards_and_none_weighs_too_much(self):
        count = asked()
        owned = shards.owners(count)
        self.assertEqual(sorted(owned), shards.files())
        self.assertEqual(json.loads(shards.answer(["plan", str(count)])), list(range(count)))
        weights: dict[int, int] = {}
        for name, owner in owned.items():
            weights[owner] = weights.get(owner, 0) + shards.weight((shards.PACKAGES / name).read_text())
        heaviest_shard = max(weights, key=weights.__getitem__)
        self.assertLessEqual(weights[heaviest_shard], MOST,
                             f"shard {heaviest_shard} of {count} weighs {weights[heaviest_shard]}, more than a "
                             f"shard tests in its time: raise ci.yml's mutants-shards")


if __name__ == "__main__":
    unittest.main()
