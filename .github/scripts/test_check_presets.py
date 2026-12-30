"""The presets of lunarlight-check's tools, which a project that builds on
Lunarlight extends: each read by its own tool's format, taken from the
commit a project pins or installed as the npm or the Composer package a
release carries from 0.1.0, and the Renovate preset
reading Forgejo's workflows and the version from the tags check-release.sh
publishes under:
python3 -m unittest discover .github/scripts"""
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import unittest
import zipfile

import licences

ROOT = pathlib.Path(__file__).resolve().parents[2]
PRESETS = ROOT / "crates/lunarlight-check/presets"
FILES = ["gitleaks.toml", "nextest.toml", "renovate.json"]
MANIFESTS = ["composer.json", "package.json"]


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

    def test_the_presets_are_taken_by_their_commit_or_as_a_package_of_the_release(self):
        """A project fetches a file from the commit it pins, and extends
        it from where it keeps it, or installs the npm or the Composer
        package a check-v release carries from 0.1.0."""
        self.assertEqual(sorted(path.name for path in PRESETS.iterdir()),
                         sorted(["README.md", *FILES, *MANIFESTS]))
        readme = (PRESETS / "README.md").read_text()
        fetched = re.search(r"https://raw\.githubusercontent\.com/nightworksio/lunarlight/<commit>/"
                            r"crates/lunarlight-check/presets/(\S+)", readme)
        self.assertIn(fetched.group(1), FILES)
        kept = re.search(r"-o (\S+)", readme).group(1)
        self.assertIn(f'path = "{kept}"', (PRESETS / "gitleaks.toml").read_text())
        released = "https://github.com/nightworksio/lunarlight/releases/download/check-v<version>/"
        for package in ["lunarlight-check-presets-check-v<version>.tgz", "lunarlight-check-presets-check-v<version>.zip"]:
            with self.subTest(package=package):
                self.assertIn(released + package, readme)
        for path in [ROOT / "crates/lunarlight-check/README.md", ROOT / "crates/lunarlight-check/src/lib.rs",
                     ROOT / ".docs/guides/ci-baseline.md"]:
            with self.subTest(path=path.name):
                self.assertIn("npm package", path.read_text().replace("\n//! ", " ").replace("\n", " "))
                self.assertNotIn("They are no package", path.read_text())

    def test_each_package_names_the_presets_and_both_licences(self):
        npm = json.loads((PRESETS / "package.json").read_text())
        composer = json.loads((PRESETS / "composer.json").read_text())
        self.assertEqual(npm["name"], "@nightworksio/lunarlight-check-presets")
        self.assertEqual(composer["name"], "nightworksio/lunarlight-check-presets")
        self.assertEqual(sorted(npm["files"]), sorted(["README.md", *FILES, *licences.CARRIED]))
        self.assertEqual(npm["license"], "MIT OR Apache-2.0")
        self.assertEqual(composer["license"], ["MIT", "Apache-2.0"])
        self.assertEqual(npm["version"], composer["version"])
        self.assertNotIn("private", npm)

    def test_the_release_packs_the_presets_from_0_1_0_and_releases_them(self):
        script = (ROOT / ".github/scripts/check-release.sh").read_text()
        self.assertIn('"$version" == 0.0.*', script)
        for name in ["lunarlight-check-presets-*.tgz", "lunarlight-check-presets-*.zip"]:
            with self.subTest(name=name):
                self.assertIn(f"-name '{name}'", script)
                self.assertIn(f"-name '{name}.sha256'", script)
        workflow = (ROOT / ".github/workflows/check-release.yml").read_text()
        self.assertIn("check-release.sh presets", workflow)
        self.assertIn("needs: [build, presets]", workflow)

    @unittest.skipUnless(all(shutil.which(tool) for tool in ["cargo", "jq", "npm", "zip", "shasum"]),
                         "packing needs cargo, jq, npm, zip and shasum")
    def test_a_dry_run_packs_both_packages_with_the_presets_and_the_licences(self):
        with tempfile.TemporaryDirectory() as temporary:
            out = pathlib.Path(temporary) / "out"
            environment = {**os.environ, "DRY_RUN": "1", "TAG": "check-v0.0.0", "TMPDIR": temporary,
                           "GITHUB_OUTPUT": str(pathlib.Path(temporary) / "output")}
            environment.pop("RUNNER_TEMP", None)
            subprocess.run([str(ROOT / ".github/scripts/check-release.sh"), "presets", str(out)],
                           env=environment, check=True, capture_output=True)
            npm, = out.glob("*.tgz")
            composer, = out.glob("*.zip")
            with tarfile.open(npm) as opened:
                packed = sorted(name.removeprefix("package/") for name in opened.getnames())
            self.assertEqual(packed, sorted(["package.json", "README.md", *FILES, *licences.CARRIED]))
            with zipfile.ZipFile(composer) as opened:
                packed = sorted(name.removeprefix("./") for name in opened.namelist())
            self.assertEqual(packed, sorted(["composer.json", "README.md", *FILES, *licences.CARRIED]))
            for package in [npm, composer]:
                said = (out / f"{package.name}.sha256").read_text().split()
                self.assertEqual(said, [hashlib.sha256(package.read_bytes()).hexdigest(), package.name])
            self.assertIn(f"packages={out}/lunarlight-check-presets-check-v0.0.0",
                          (pathlib.Path(temporary) / "output").read_text())

if __name__ == "__main__":
    unittest.main()
