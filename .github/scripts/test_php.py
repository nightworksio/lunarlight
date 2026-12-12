"""How php.py deals the PHP packages out, and php.yml holding to it:
python3 -m unittest discover .github/scripts"""
import re
import unittest

import php
import whole

WORKFLOW = (php.ROOT / ".github/workflows/php.yml").read_text()


class Shards(unittest.TestCase):
    def test_every_package_is_in_exactly_one_shard(self):
        names = whole.packages(php.ROOT)
        dealt = [name for shard in php.shards(names) for name in str(shard["packages"]).split()]
        self.assertEqual(sorted(dealt), names)
        self.assertLessEqual(len(php.shards(names)), php.SHARDS)

    def test_a_shard_with_nothing_in_it_is_left_out(self):
        self.assertEqual(php.shards(["a", "b"], 3),
                         [{"name": "shard 0", "packages": "a"}, {"name": "shard 1", "packages": "b"}])


class Chosen(unittest.TestCase):
    def test_only_the_packages_named_are_dealt_or_all_without_a_list(self):
        self.assertEqual(php.chosen(["glob", "redact", "yaml"], None), ["glob", "redact", "yaml"])
        self.assertEqual(php.chosen(["glob", "redact", "yaml"], "yaml glob"), ["glob", "yaml"])
        self.assertEqual(php.chosen(["glob", "redact"], ""), [])
        self.assertEqual(php.shards([]), [])


class Workflow(unittest.TestCase):
    def test_a_push_s_base_reads_every_package_job(self):
        jobs = re.search(r'green-base\.sh "([^"]+)"', WORKFLOW).group(1)
        kit = (php.ROOT / ".github/workflows/kit-php.yml").read_text()
        self.assertRegex(WORKFLOW, r"(?m)^  packages:\n(?:    .*\n)*?    uses: \./\.github/workflows/kit-php\.yml\b")
        self.assertIn("      caller: packages\n", WORKFLOW)
        names = re.findall(r"^    name: (php .*)$", WORKFLOW, re.M)
        names += [f"packages / {name}" for name in re.findall(r"^    name: (php .*)$", kit, re.M)]
        self.assertEqual(len(names), 1)
        for name in names:
            with self.subTest(name=name):
                self.assertRegex(name, rf"^({jobs})$")

    def test_until_p4_0_the_gate_runs_each_package_s_suite_and_neither_its_coverage_bar_nor_its_mutants(self):
        shard = (php.ROOT / ".github/scripts/php-shard.sh").read_text()
        run = (php.ROOT / "packages/php/tools/run.sh").read_text()
        known = set(re.findall(r"(?m)^    ([a-z]+)\)", run))
        for steps in re.findall(r"steps=\((.*)\)", shard):
            with self.subTest(steps=steps):
                self.assertIn("suite", steps.split())
                self.assertTrue(set(steps.split()) <= known - {"test", "mutants", "check"}, steps)
        self.assertNotIn("pcov", WORKFLOW)
        self.assertNotIn("infection", WORKFLOW.lower())

    def test_each_group_has_the_name_the_kit_s_test_jobs_are_named_by(self):
        kit = (php.ROOT / ".github/workflows/kit-php.yml").read_text()
        self.assertIn("    name: php ${{ matrix.php }} ${{ matrix.group.name }}\n", kit)
        self.assertIn("      groups: ${{ needs.plan.outputs.shards }}\n", WORKFLOW)
        self.assertTrue(all("name" in shard for shard in php.shards(["a", "b", "c"])))

if __name__ == "__main__":
    unittest.main()
