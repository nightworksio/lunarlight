"""The shards shards.py deals a push's mutants over, the names it hands each,
and the kit's matrix that takes them: python3 -m unittest discover .github/scripts"""
import contextlib
import io
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock

import shards

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
ledger = __import__("kit-ledger")


class Shards(unittest.TestCase):
    def test_a_shard_takes_about_its_share(self):
        self.assertEqual(shards.shards(0), [0])
        self.assertEqual(shards.shards(1), [0])
        self.assertEqual(shards.shards(150), [0])
        self.assertEqual(shards.shards(151), [0, 1])
        self.assertEqual(len(shards.shards(411 * 8)), shards.MOST)

    def test_a_project_whose_mutants_take_longer_sets_fewer_to_a_shard(self):
        with unittest.mock.patch.dict(os.environ, {"MUTANTS_PER_SHARD": "40"}):
            self.assertEqual(shards.shards(40), [0])
            self.assertEqual(shards.shards(41), [0, 1])
            self.assertEqual(len(shards.shards(40 * shards.MOST + 1)), shards.MOST)
            self.assertEqual([len(own) for own in shards.deal([f"a:{line}:1: x" for line in range(81)])],
                             [27, 27, 27])
        with unittest.mock.patch.dict(os.environ, {"MUTANTS_PER_SHARD": ""}):
            self.assertEqual(shards.per_shard(), shards.PER_SHARD)
        for given in ["0", "forty", "-1"]:
            with self.subTest(given=given), unittest.mock.patch.dict(os.environ, {"MUTANTS_PER_SHARD": given}), \
                    self.assertRaises(ValueError):
                shards.shards(1)

    def test_a_project_whose_runners_take_more_jobs_sets_more_shards(self):
        with unittest.mock.patch.dict(os.environ, {"MUTANTS_MOST": "128"}):
            self.assertEqual(shards.shards(150), [0])
            self.assertEqual(len(shards.shards(15360)), 103)
            self.assertEqual(len(shards.shards(150 * 128 + 1)), 128)
        for given in ["", " "]:
            with unittest.mock.patch.dict(os.environ, {"MUTANTS_MOST": given}):
                self.assertEqual(shards.most(), 16)
        with unittest.mock.patch.dict(os.environ, {"MUTANTS_MOST": "256"}):
            self.assertEqual(shards.most(), shards.MATRIX)
        for given in ["0", "257", "many", "-1"]:
            with self.subTest(given=given), unittest.mock.patch.dict(os.environ, {"MUTANTS_MOST": given}), \
                    self.assertRaises(ValueError):
                shards.shards(1)

    def test_the_names_are_dealt_round_robin_as_cargo_mutants_deals(self):
        listed = [f"a:{line}:1: x" for line in range(1, shards.PER_SHARD * 3 + 1)]
        dealt = shards.deal(listed)
        self.assertEqual(len(dealt), 3)
        self.assertEqual(dealt[0][:2], ["a:1:1: x", "a:4:1: x"])
        self.assertEqual(dealt[1][:2], ["a:2:1: x", "a:5:1: x"])
        self.assertEqual(dealt[2][-1], listed[-1])
        self.assertEqual(sorted(sum(dealt, []), key=listed.index), listed)
        self.assertEqual(shards.deal([]), [[]])

    def test_a_shard_ends_well_within_its_minutes(self):
        # A baseline of about two minutes and about six seconds a mutant, as
        # CI's shards take, in a quarter of the minutes the command is given.
        kit = (ROOT / ".github/workflows/kit-rust.yml").read_text()
        minutes = int(re.search(r"(?m)^      mutants-minutes:\n(?:        .*\n)*?        default: (\d+)$",
                                kit).group(1))
        self.assertLessEqual(2 + shards.PER_SHARD * 6 / 60, minutes / 4)
        self.assertLess(minutes, int(re.search(r"(?m)^  mutants-shard:\n(?:    .*\n)*?    timeout-minutes: (\d+)$",
                                               kit).group(1)))

    def test_a_shard_s_names_are_fewer_than_cargo_mutants_is_known_to_compile(self):
        # 960 names compile into cargo-mutants' one expression, and 2400 do not.
        self.assertLessEqual(shards.PER_SHARD, 960)

    def test_a_push_s_cap_fills_every_shard_with_its_share(self):
        dealt = shards.deal([f"a:{line}:1: x" for line in range(ledger.CAP)])
        self.assertEqual([len(own) for own in dealt], [shards.PER_SHARD] * shards.MOST)


class Main(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)

    def run_main(self, *argv: str) -> tuple[int, str]:
        output = self.root / "output"
        output.unlink(missing_ok=True)
        with unittest.mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(output)}), contextlib.chdir(self.root), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            code = shards.main(list(argv))
        return code, output.read_text() if output.is_file() else ""

    def test_each_shard_s_names_are_written_to_its_own_file(self):
        count = shards.PER_SHARD + 1
        (self.root / "selected.txt").write_text("".join(f"a:{line}:1: x\n" for line in range(count)) + "\n")
        code, output = self.run_main(str(self.root / "selected.txt"), str(self.root / "out"))
        self.assertEqual(code, 0)
        self.assertEqual(output, "shards=[0,1]\n")
        first = (self.root / "out/shard-0.txt").read_text().splitlines()
        second = (self.root / "out/shard-1.txt").read_text().splitlines()
        self.assertEqual((len(first), len(second)), (count - count // 2, count // 2))
        self.assertEqual(first[:2], ["a:0:1: x", "a:2:1: x"])
        self.assertFalse((self.root / "out/shard-2.txt").exists())

    def test_with_no_mutant_the_one_shard_is_handed_none(self):
        (self.root / "selected.txt").write_text("")
        code, output = self.run_main(str(self.root / "selected.txt"), str(self.root / "out"))
        self.assertEqual((code, output), (0, "shards=[0]\n"))
        self.assertEqual((self.root / "out/shard-0.txt").read_text(), "")

    def test_what_it_cannot_read_or_a_wrong_call_exits_2(self):
        self.assertEqual(self.run_main(str(self.root / "missing.txt"), str(self.root / "out")), (2, ""))
        self.assertEqual(self.run_main(), (2, ""))
        (self.root / "selected.txt").write_text("a:1:1: x\n")
        with unittest.mock.patch.dict(os.environ, {"MUTANTS_PER_SHARD": "none"}):
            self.assertEqual(self.run_main(str(self.root / "selected.txt"), str(self.root / "out")), (2, ""))

    def test_the_list_and_the_shards_are_below_the_working_directory_alone(self):
        (self.root / "plan").mkdir()
        (self.root / "plan/selected.txt").write_text("a:1:1: x\n")
        (self.root / "here").mkdir()
        (self.root / "here/linked").symlink_to(self.root / "plan", target_is_directory=True)
        for listed, out in [("../plan/selected.txt", "out"), (str(self.root / "plan/selected.txt"), "out"),
                            ("linked/selected.txt", "out"), ("selected.txt", "../out"), ("selected.txt", "linked")]:
            with self.subTest(listed=listed, out=out):
                (self.root / "here/selected.txt").write_text("a:1:1: x\n")
                with contextlib.chdir(self.root / "here"), contextlib.redirect_stdout(io.StringIO()), \
                        contextlib.redirect_stderr(io.StringIO()) as said:
                    self.assertEqual(shards.main([listed, out]), 2)
                self.assertIn("is not below the working directory", said.getvalue())
        self.assertFalse((self.root / "out").exists())
        self.assertFalse((self.root / "plan/shard-0.txt").exists())
        self.assertEqual(self.run_main("plan/selected.txt", "plan"), (0, "shards=[0]\n"))
        self.assertEqual((self.root / "plan/shard-0.txt").read_text(), "a:1:1: x\n")

    def test_a_shard_s_command_is_handed_its_own_names_alone(self):
        count = shards.PER_SHARD + 1
        (self.root / "selected.txt").write_text("".join(f"a:{line}:1: x\n" for line in range(count)))
        self.assertEqual(self.run_main(str(self.root / "selected.txt"), str(self.root / "out"))[0], 0)
        (self.root / "a").write_text("".join(f"line {line}\n" for line in range(1, count + 1)))
        run = subprocess.run(["bash", str(HERE / "kit-mutants.sh"), "printf", "%s\\n"], capture_output=True,
                             text=True, check=False, cwd=self.root,
                             env={**os.environ, "RUNNER_TEMP": str(self.root),
                                  "MUTANTS_SELECTED": str(self.root / "out/shard-1.txt")})
        self.assertEqual(run.returncode, 0, run.stderr)
        *handed, in_diff, diff = run.stdout.splitlines()
        self.assertEqual(set(handed[::2]), {"--re"})
        patterns = handed[1::2]
        # And the lines its names are on, the odd ones, as cargo-mutants' `--in-diff`.
        self.assertEqual(in_diff, "--in-diff")
        self.assertEqual([line for line in pathlib.Path(diff).read_text().splitlines() if line.startswith("+line")],
                         [f"+line {line}" for line in range(1, count, 2)])
        # A hundred names to a pattern.
        self.assertEqual(len(patterns), -(-(count // 2) // ledger.PER_PATTERN))
        for line in range(count):
            taken = any(re.fullmatch(pattern, f"a:{line}:1: x") for pattern in patterns)
            self.assertEqual(taken, line % 2 == 1, line)


class Workflows(unittest.TestCase):
    def test_the_matrix_takes_the_count_the_bases_job_works_out(self):
        kit = (ROOT / ".github/workflows/kit-rust.yml").read_text()
        self.assertIn("shard: ${{ fromJSON(needs.bases.outputs.shards) }}", kit)
        # It deals the mutants the ledger took, not every one the change brings.
        self.assertIn('(cd "$RUNNER_TEMP" && python3 "${KIT}/.github/scripts/shards.py" '
                      'mutants-selection/selected.txt mutants-selection)', kit)
        # The gate lists its mutants as mutants.sh takes them.
        ci = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn("      mutants-list: .github/scripts/mutants.sh --list\n", ci)

    def test_a_project_that_says_nothing_has_sixteen_shards_at_most(self):
        kit = (ROOT / ".github/workflows/kit-rust.yml").read_text()
        default = re.search(r"(?m)^      mutants-most:\n(?:        .*\n)*?        default: (\d+)$", kit).group(1)
        self.assertEqual((int(default), shards.MOST), (16, 16))

    def test_the_steps_that_deal_and_that_settle_read_the_same_shards(self):
        # A cap one of them did not read would carry what the shards test, or
        # call a backlog they can prove one they cannot.
        kit = (ROOT / ".github/workflows/kit-rust.yml").read_text()
        both = ("          MUTANTS_MOST: ${{ inputs.mutants-most }}\n"
                "          MUTANTS_PER_SHARD: ${{ inputs.mutants-per-shard }}\n")
        steps = re.split(r"(?m)^      - ", kit)
        for command in ["kit-ledger.py\" plan ", "kit-ledger.py\" settle "]:
            [step] = [step for step in steps if command in step]
            self.assertIn(both, step, command)

    def test_no_matrix_of_lunarlight_is_more_than_github_makes(self):
        most = {name: [int(found) for found in re.findall(r"(?m)^      mutants-(?:most|shards): (\d+)$",
                                                          (ROOT / ".github/workflows" / name).read_text())]
                for name in ["ci.yml", "php.yml", "python.yml"]}
        self.assertEqual(most, {"ci.yml": [128, 66], "php.yml": [128], "python.yml": [128]})
        for name, counts in most.items():
            for count in counts:
                self.assertLessEqual(count, shards.MATRIX, name)

    def test_a_shard_takes_its_own_names_and_deals_them_no_further(self):
        kit = (ROOT / ".github/workflows/kit-rust.yml").read_text()
        self.assertIn("          MUTANTS_SELECTED: ${{ runner.temp }}/mutants-selection/shard-${{ matrix.shard }}.txt\n"
                      "          # The names are dealt already, so a command that deals by `--shard`\n"
                      "          # takes them whole.\n"
                      "          SHARD: 0\n"
                      "          SHARDS: 1\n", kit)
        # Neither the kit's own command nor the gate's deals again.
        default = re.search(r"(?m)^      mutants:\n(?:        .*\n)*?        default: (.*)$", kit).group(1)
        self.assertIn("cargo mutants --workspace --no-shuffle --in-place", default)
        ci = (ROOT / ".github/workflows/ci.yml").read_text()
        [command] = re.findall(r"(?m)^      mutants: (\.github/scripts/mutants\.sh.*)$", ci)
        for said in [default, command]:
            self.assertNotIn("--shard", said)


if __name__ == "__main__":
    unittest.main()
