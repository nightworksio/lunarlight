"""flags.py's reading of the flags the scripts pass:
python3 -m unittest discover .github/scripts

Asking the tools themselves is flags.py's own run, in the scripts job."""
import pathlib
import tempfile
import unittest

import flags

class Reading(unittest.TestCase):
    def test_every_workflow_that_mutates_is_read_with_a_shard_named(self):
        found = flags.mutant_sets(flags.ROOT)
        self.assertEqual(sorted({name for name, _ in found}),
                         [".github/workflows/ci.yml", ".github/workflows/whole.yml"])
        # whole.yml's shards deal by `--shard`, in the command they hand the
        # mutants action, the host's and the wasm glue's each; the kit's are
        # each handed their own names, and deal no further.
        shards = [argv for _, argv in found if "--shard" in argv]
        self.assertEqual([shard[0] for shard in shards], ["--host", "--wasm"])
        for shard in shards:
            self.assertIn("--in-place", shard)
            self.assertEqual(shard[shard.index("--shard") + 1], "0/8")
        self.assertEqual([argv for name, argv in found if name == ".github/workflows/whole.yml"], shards)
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

    def test_vectors_waived_s_flags_are_read(self):
        self.assertEqual(flags.waived_mutants(flags.ROOT), ["--in-place", "--no-shuffle", "--cargo-test-arg=--test=vectors"])
        with tempfile.TemporaryDirectory() as temp:
            root = pathlib.Path(temp)
            (root / ".github/scripts").mkdir(parents=True)
            (root / ".github/scripts/vectors-waived.sh").write_text("cargo mutants --in-place\n")
            with self.assertRaises(ValueError):
                flags.waived_mutants(root)

    def test_standalone_s_mutants_step_is_read(self):
        self.assertIn("--in-place", flags.standalone_mutants(flags.ROOT))

    def test_each_features_step_is_read_with_its_manifest(self):
        for script, manifest in flags.FEATURES.items():
            with self.subTest(script=script):
                argv = flags.hack_features(flags.ROOT, script)
                self.assertEqual(argv[:3], ["clippy", "--manifest-path", manifest])
                self.assertIn("--each-feature", argv)


if __name__ == "__main__":
    unittest.main()
