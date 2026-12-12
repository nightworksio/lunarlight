"""flags.py's reading of the flags the scripts pass, and its judging of them
against Infection's options: python3 -m unittest discover .github/scripts

Asking the tools themselves is flags.py's own run, in the scripts job."""
import pathlib
import tempfile
import unittest

import flags

OPTIONS = {
    "threads": {"name": "--threads", "accept_value": True, "is_value_required": True},
    "no-progress": {"name": "--no-progress", "accept_value": False, "is_value_required": False},
    "ignore-msi-with-no-mutations": {"name": "--ignore-msi-with-no-mutations", "accept_value": True,
                                     "is_value_required": False},
}


class Reading(unittest.TestCase):
    def test_every_workflow_that_mutates_is_read_with_a_shard_named(self):
        found = flags.mutant_sets(flags.ROOT)
        self.assertEqual(sorted({name for name, _ in found}),
                         [".github/actions/mutants/action.yml", ".github/workflows/ci.yml"])
        # whole.yml's shards deal by `--shard`; the kit's are each handed
        # their own names, and deal no further.
        [shard] = [argv for _, argv in found if "--shard" in argv]
        self.assertIn("--in-place", shard)
        self.assertEqual(shard[shard.index("--shard") + 1], "0/8")
        self.assertIn((".github/workflows/ci.yml", ["--in-place"]), found)
        # The kit's bases job lists the push's mutants, and pipes them on.
        self.assertIn((".github/workflows/ci.yml", ["--list"]), found)

    def test_a_shard_is_handed_a_field_s_mutant_and_one_of_another_line(self):
        every = ["src/a.rs:1:1: replace f with 0", "src/a.rs:2:5: replace g with 1",
                 "src/a.rs:2:9: delete field x from struct Self expression in g", "src/b.rs:2:1: replace h with 2"]
        self.assertEqual(flags.handed(every), [every[2], every[0]])
        self.assertEqual(flags.handed(every[1:]), [every[2], every[3]])

    def test_a_value_flags_py_cannot_name_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / ".github/workflows").mkdir(parents=True)
            (root / ".github/workflows/x.yml").write_text(
                '        run: .github/scripts/mutants.sh --shard "${OTHER}/8"\n')
            with self.assertRaises(ValueError):
                flags.mutant_sets(root)

    def test_fastly_kv_s_mutants_step_is_read(self):
        self.assertIn("--in-place", flags.fastly_kv(flags.ROOT))

    def test_php_ext_s_features_step_is_read_with_its_manifest(self):
        argv = flags.hack_features(flags.ROOT)
        self.assertEqual(argv[:3], ["clippy", "--manifest-path", "bindings/php/Cargo.toml"])
        self.assertIn("--each-feature", argv)

    def test_every_flag_run_sh_passes_infection_is_read(self):
        found = flags.infection_flags(flags.ROOT)
        for flag in ["--threads=", "--no-progress", "--git-diff-lines", "--git-diff-base=", "--coverage="]:
            self.assertIn(flag, found)


class Judging(unittest.TestCase):
    def test_a_known_flag_given_as_it_takes_a_value_passes(self):
        self.assertEqual(flags.refused(OPTIONS, ["--threads=", "--no-progress",
                                                 "--ignore-msi-with-no-mutations"]), [])

    def test_an_unknown_flag_or_a_value_out_of_place_is_refused(self):
        self.assertEqual(flags.refused(OPTIONS, ["--jobs=", "--no-progress=", "--threads"]), [
            "Infection has no option --jobs",
            "Infection's --no-progress takes no value, and run.sh gives it one",
            "Infection's --threads needs a value, and run.sh gives it none",
        ])


if __name__ == "__main__":
    unittest.main()
