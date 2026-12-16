"""The presets of lunarlight-check's tools, which a project that builds on
Lunarlight extends: each read by its own tool's format, the npm package
carrying every one of them, and the Renovate preset reading Forgejo's
workflows and the version from the tags check-release.sh publishes under:
python3 -m unittest discover .github/scripts"""
import json
import pathlib
import re
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
PRESETS = ROOT / "crates/lunarlight-check/presets"
FILES = ["gitleaks.toml", "nextest.toml", "renovate.json"]


class Presets(unittest.TestCase):
    def test_gitleaks_extends_its_own_rules_and_allows_nothing(self):
        text = (PRESETS / "gitleaks.toml").read_text()
        self.assertEqual(tomllib.loads(text), {"extend": {"useDefault": True}})
        # What a project allows it writes in its own file, as the preset
        # shows: each allowlist narrow, and with its reason.
        shown = "\n".join(line.removeprefix("#   ") for line in text.splitlines() if line.startswith("#   "))
        example = tomllib.loads(shown)
        self.assertTrue(example["extend"]["path"].endswith("/gitleaks.toml"))
        for allowed in example["allowlists"]:
            self.assertGreaterEqual(len(allowed["description"].split()), 5)
            self.assertEqual(allowed["condition"], "AND")
            self.assertTrue(allowed["paths"] and allowed["regexes"] and allowed["targetRules"])

    def test_nextest_holds_the_profiles_the_kit_asks_for_as_lunarlight_does(self):
        preset = tomllib.loads((PRESETS / "nextest.toml").read_text())["profile"]
        own = tomllib.loads((ROOT / ".config/nextest.toml").read_text())["profile"]
        self.assertEqual(sorted(preset), ["ci", "mutants"])
        self.assertEqual(preset["ci"], own["ci"])
        self.assertEqual(preset["mutants"]["fail-fast"], own["mutants"]["fail-fast"])

    def test_renovate_reads_lunarlight_check_s_version_from_its_tags(self):
        preset = json.loads((PRESETS / "renovate.json").read_text())
        manager, = preset["customManagers"]
        self.assertEqual(manager["extractVersionTemplate"], "^check-v(?<version>.+)$")
        self.assertIn('"check-v${version}"', (ROOT / ".github/scripts/check-release.sh").read_text())
        pattern = re.compile(manager["matchStrings"][0].replace("?<", "?P<"))
        for wrapper in ["forgejo.yml", "gitlab.yml"]:
            with self.subTest(wrapper=wrapper):
                lines = (ROOT / "crates/lunarlight-check/wrappers" / wrapper).read_text().splitlines()
                pinned = [line for line in lines if not line.lstrip().startswith("#") and pattern.search(line)]
                self.assertEqual(len(pinned), 1)

    def test_renovate_reads_forgejo_s_workflows_as_github_s(self):
        preset = json.loads((PRESETS / "renovate.json").read_text())
        patterns = [re.compile(pattern.strip("/")) for pattern in preset["github-actions"]["managerFilePatterns"]]
        for path in [".forgejo/workflows/lunarlight-check.yml", "tools/.forgejo/workflows/ci.yaml"]:
            with self.subTest(path=path):
                self.assertTrue(any(pattern.search(path) for pattern in patterns))
        self.assertFalse(any(pattern.search(".forgejo/actions/x/action.yml") for pattern in patterns))

    def test_the_npm_package_carries_every_preset_and_no_composer_package_is_claimed(self):
        """Composer installs no package from a directory of a repository,
        so the presets are no Composer package, and none is claimed."""
        npm = json.loads((PRESETS / "package.json").read_text())
        self.assertEqual(sorted(npm["files"]), sorted(["README.md", *FILES]))
        self.assertEqual(sorted(path.name for path in PRESETS.iterdir()),
                         sorted(["README.md", "package.json", *FILES]))
        for path in [PRESETS / "README.md", ROOT / "crates/lunarlight-check/README.md",
                     ROOT / "crates/lunarlight-check/src/lib.rs", ROOT / ".docs/guides/ci-baseline.md"]:
            with self.subTest(path=path.name):
                self.assertNotIn("Composer package", path.read_text())

if __name__ == "__main__":
    unittest.main()
