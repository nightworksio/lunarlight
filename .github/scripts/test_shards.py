"""The shards shards.py deals a push's mutants over, and the kit's matrix
that takes them: python3 -m unittest discover .github/scripts"""
import pathlib
import unittest

import shards

ROOT = pathlib.Path(__file__).resolve().parents[2]


class Shards(unittest.TestCase):
    def test_a_shard_takes_about_its_share(self):
        self.assertEqual(shards.shards(0), [0])
        self.assertEqual(shards.shards(1), [0])
        self.assertEqual(shards.shards(150), [0])
        self.assertEqual(shards.shards(151), [0, 1])
        self.assertEqual(len(shards.shards(411 * 8)), shards.MOST)

    def test_the_matrix_takes_the_count_the_bases_job_works_out(self):
        kit = (ROOT / ".github/workflows/kit-rust.yml").read_text()
        self.assertIn("shard: ${{ fromJSON(needs.bases.outputs.shards) }}", kit)
        # It counts the mutants the ledger took, not every one the change brings.
        self.assertIn('python3 "${KIT}/.github/scripts/shards.py" < "${plan}/selected.txt"', kit)
        # The gate lists its mutants as mutants.sh takes them.
        ci = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn("      mutants-list: .github/scripts/mutants.sh --list\n", ci)


if __name__ == "__main__":
    unittest.main()
