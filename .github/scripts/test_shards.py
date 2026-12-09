"""The shards shards.py deals a push's mutants over, and the matrix that
takes them: python3 -m unittest discover .github/scripts"""
import pathlib
import unittest

import shards

ROOT = pathlib.Path(__file__).resolve().parents[2]


class Shards(unittest.TestCase):
    def test_a_shard_takes_about_its_share(self):
        self.assertEqual(shards.shards(0), [0])
        self.assertEqual(shards.shards(1), [0])
        self.assertEqual(shards.shards(60), [0])
        self.assertEqual(shards.shards(61), [0, 1])
        self.assertEqual(len(shards.shards(411 * 8)), shards.MOST)

    def test_the_matrix_takes_the_count_the_bases_job_works_out(self):
        text = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn("shard: ${{ fromJSON(needs.bases.outputs.shards) }}", text)
        self.assertIn("python3 .github/scripts/shards.py", text)


if __name__ == "__main__":
    unittest.main()
