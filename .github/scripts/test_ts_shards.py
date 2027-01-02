"""The shards ts-shards.py cuts the TypeScript packages' source into, which
the shards of `ts / mutants` take, over trees made for the test and over the
packages: python3 -m unittest discover .github/scripts"""
import io
import itertools
import json
import pathlib
import random
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
shards = __import__("ts-shards")

# The minutes a shard may cost by RATE. Over the run RATE was measured on,
# what it foretold of a shard was no less than 0.8 of what the shard took, so
# a shard of 60 takes no more than some 75 of the 110 minutes its command is
# given, with its first run of the tests and the type checker's start inside
# the rest. ci.yml's `mutants-shards` is as many as keep the costliest shard
# at about 50, and grows when the packages outgrow it.
MOST = 60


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


class Cost(unittest.TestCase):
    def test_a_file_costs_its_weight_times_its_package_s_rate(self):
        source = "if (a) { b(); }\n"
        self.assertEqual(shards.cost("redact/src/json.ts", source), 2 * shards.RATE["redact"])
        self.assertEqual(shards.cost("tools/vectors.ts", source), 2 * shards.RATE["tools"])
        self.assertEqual(shards.cost("new/src/a.ts", source), 2 * shards.UNMEASURED)

    def test_a_package_that_is_measured_by_none_costs_more_than_most(self):
        measured = sorted(shards.RATE.values())
        self.assertGreater(shards.UNMEASURED, measured[len(measured) * 3 // 4])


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
        # Each file of the tree costs as much as its weight says.
        self.enterContext(mock.patch.dict(shards.RATE, {"tools": shards.UNMEASURED}))
        for name, text in {"a/src/a.ts": "if (a) { b(); }\n" * 4, "a/src/deep/b.ts": "x === y;\n" * 4,
                           "b/src/c.ts": "'c';\n" * 8, "b/src/d.d.ts": "{\n" * 2, "tools/vectors.ts": "a < b;\n" * 8,
                           "tools/sizes.ts": "if (a) {}\n", "a/test/a.test.ts": "if (a) {}\n",
                           "a/README.md": "if\n", "src/e.ts": "if\n"}.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text)

    def answer(self, *argv: str, given: str = "") -> str:
        return shards.answer(list(argv), self.root, io.StringIO(given))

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
        self.assertEqual(self.answer("ranges", "0", "3", given=ranges), "a/src/a.ts:1-2,a/src/a.ts:4-4")
        self.assertEqual(self.answer("ranges", "1", "3", given=ranges), "b/src/c.ts:3-3")
        self.assertEqual(self.answer("ranges", "2", "3", given=ranges), "tools/vectors.ts:5-8")
        self.assertEqual(self.answer("ranges", "1", "3"), "")

    def test_the_plan_runs_the_shards_that_hold_a_line_and_one_where_none_does(self):
        self.assertEqual(self.answer("plan", "3"), "[0,1,2]")
        self.assertEqual(self.answer("plan", "9"), "[0,1,2,3,4]")
        self.assertEqual(self.answer("plan", "3", "-", given="tools/vectors.ts:1-1,b/src/c.ts:1-1"), "[1,2]")
        self.assertEqual(self.answer("plan", "3", "-", given="gone/src/x.ts:1-1"), "[0]")
        self.assertEqual(self.answer("plan", "3", "-"), "[0]")

    def test_a_costly_package_s_files_are_dealt_over_more_shards(self):
        self.assertEqual([self.answer("files", str(shard), "3") for shard in range(3)],
                         ["a/src/a.ts,a/src/deep/b.ts", "b/src/c.ts,b/src/d.d.ts", "tools/vectors.ts"])
        with mock.patch.dict(shards.RATE, {"a": 10, "b": 90, "tools": 10}):
            self.assertEqual([self.answer("files", str(shard), "3") for shard in range(3)],
                             ["a/src/a.ts,a/src/deep/b.ts", "b/src/c.ts", "b/src/d.d.ts,tools/vectors.ts"])

    def test_the_rates_are_each_shard_s_minutes_over_its_weight(self):
        with mock.patch.dict(shards.RATE, {"a": 30, "b": 30, "tools": 30}):
            self.assertEqual(json.loads(self.answer("rates", "3", "12,5,4")), {"a": 1000, "b": 500, "tools": 500})
            self.assertEqual(json.loads(self.answer("rates", "3", "1.5,0,0")), {"a": 125, "b": 0, "tools": 0})

    def test_a_package_s_rate_is_most_that_of_the_shard_it_makes_up_most_of(self):
        root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name, text in {"p/src/1.ts": "{\n" * 30, "p/src/2.ts": "{\n" * 10, "q/src/3.ts": "{\n" * 10,
                           "r/src/4.ts": "\n"}.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text)
        with mock.patch.dict(shards.RATE, {"p": 1, "q": 1, "r": 1}):
            self.assertEqual([shards.answer(["files", str(shard), "2"], root) for shard in range(2)],
                             ["p/src/1.ts", "p/src/2.ts,q/src/3.ts,r/src/4.ts"])
            # Shard 0 takes 1,000 minutes for each 1,000 weight, and shard 1 2,000. p is all 30 of shard
            # 0, which says 30 of it, and half of the 20 of shard 1, which says half its 10: 5. So p is
            # (30 * 1,000 + 5 * 2,000) / 35, 1,143 rounded up. r weighs nothing and has no rate.
            self.assertEqual(shards.rates(2, [30, 40], root), {"p": 1143, "q": 2000})

    def test_what_cannot_be_read_is_refused(self):
        for argv in [["files", "3", "3"], ["files", "0", "0"], ["files", "-1", "2"], ["files", "0", "two"],
                     ["ranges", "0", "2", "a/src/a.ts:1-2"], ["plan"], ["plan", "2", "a/src/a.ts:1-2"],
                     ["plan", "2", "-", "-"], ["shards", "2"], [],
                     ["rates", "3", "1,2"], ["rates", "2", "1,2,3"], ["rates", "2", "1,-2"], ["rates", "2", "1,x"],
                     ["rates", "2", "1,nan"], ["rates", "2", "1,inf"], ["rates", "2", "1,"], ["rates", "0", ""]]:
            with self.subTest(argv=argv):
                with self.assertRaises(ValueError):
                    self.answer(*argv)

        for given in ["a/src/a.ts", "a/src/a.ts:1", ":1-2"]:
            for argv in [["ranges", "0", "2"], ["plan", "2", "-"]]:
                with self.subTest(argv=argv, given=given), self.assertRaises(ValueError):
                    self.answer(*argv, given=given)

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

    def test_every_file_is_mutated_by_one_of_ci_s_shards_and_none_costs_too_much(self):
        count = asked()
        owned = shards.owners(count)
        self.assertEqual(sorted(owned), shards.files())
        self.assertEqual(json.loads(shards.answer(["plan", str(count)])), list(range(count)))
        costs: dict[int, int] = {}
        for name, owner in owned.items():
            costs[owner] = costs.get(owner, 0) + shards.cost(name, (shards.PACKAGES / name).read_text())
        costliest = max(costs, key=costs.__getitem__)
        self.assertLessEqual(costs[costliest], MOST * 1000,
                             f"shard {costliest} of {count} costs {costs[costliest] / 1000:.0f} minutes, more "
                             f"than a shard tests in its time: raise ci.yml's mutants-shards")

    def test_each_rate_is_of_a_package_stryker_mutates(self):
        self.assertLessEqual(set(shards.RATE), {shards.package(name) for name in shards.files()})


if __name__ == "__main__":
    unittest.main()
