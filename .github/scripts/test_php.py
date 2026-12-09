"""How php.py deals the PHP packages out, and php.yml holding to it:
python3 -m unittest discover .github/scripts"""
import pathlib
import re
import tempfile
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
        self.assertEqual(php.shards(["a", "b"], 3), [{"shard": 0, "packages": "a"}, {"shard": 1, "packages": "b"}])


class Chosen(unittest.TestCase):
    def test_only_the_packages_named_are_dealt_or_all_without_a_list(self):
        self.assertEqual(php.chosen(["glob", "redact", "yaml"], None), ["glob", "redact", "yaml"])
        self.assertEqual(php.chosen(["glob", "redact", "yaml"], "yaml glob"), ["glob", "yaml"])
        self.assertEqual(php.chosen(["glob", "redact"], ""), [])
        self.assertEqual(php.shards([]), [])


class Variants(unittest.TestCase):
    def tree(self) -> pathlib.Path:
        root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name, source in {"redact": "Extension::answers('redact')", "webhook": "Extension::answers('webhook')",
                             "glob": "nothing"}.items():
            (root / "packages/php" / name / "src").mkdir(parents=True)
            (root / "packages/php" / name / "composer.json").write_text("{}")
            (root / "packages/php" / name / "src/A.php").write_text(source)
        (root / "bindings/php").mkdir(parents=True)
        (root / "bindings/php/Cargo.toml").write_text('webhook-sign = ["webhook"]\nredact = []\nglob-x = []\n')
        return root

    def test_a_handing_package_and_each_of_its_parts_is_a_variant(self):
        self.assertEqual(php.variants(self.tree()), ["redact", "webhook", "webhook-sign"])

    def test_the_guarded_packages_hand_their_work_over(self):
        self.assertTrue(set(php.GUARDED) <= set(php.handing(php.ROOT)))


class Workflow(unittest.TestCase):
    def test_each_guard_mode_run_sh_knows_is_a_job(self):
        modes = re.search(r"mode: \[(.*)\]", WORKFLOW).group(1).split(", ")
        run = (php.ROOT / "packages/php/tools/run.sh").read_text()
        known = re.search(r'"" \| (.*)\) ;;', run).group(1).split(" | ")
        self.assertEqual(sorted(modes), sorted(known))

    def test_the_mutants_base_reads_every_package_job(self):
        self.assertIn('green-base.sh "php .*"', WORKFLOW)
        names = re.findall(r"^    name: (php .*)$", WORKFLOW, re.M)
        self.assertTrue(names)
        self.assertTrue(all(re.fullmatch(r"php .*", name) for name in names))


if __name__ == "__main__":
    unittest.main()
