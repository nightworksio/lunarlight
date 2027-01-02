"""How the extension's mutants are built and tested, and that its own suite is
run whole: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import tomllib
import unittest

PHP = pathlib.Path(__file__).resolve().parents[2] / "bindings/php"
CONFIG = tomllib.loads((PHP / ".cargo/mutants.toml").read_text())
FEATURES = tomllib.loads((PHP / "Cargo.toml").read_text())["features"]
LAYERS = {"base", "values", "engines", "edges", "proof"}
# What the extension carries, each a component or a part of one.
CARRIED = {name for layer in LAYERS | {"default"} for name in FEATURES[layer]} - LAYERS
SUITE = (PHP / "tests/suite.rs").read_text()

# A PHP that says how it was started, and of what it is asked by `-r` that
# each constant is at VERSION, but ODD, which is not registered.
FAKE = """#!/usr/bin/env bash
echo "$*" | tr '\\n' ' ' >> "$RAN"; echo >> "$RAN"
if [[ "$1" == -n ]]; then
  while [[ "$1" != -- ]]; do shift; done
  shift
  for name in "$@"; do [[ "$name" == "${ODD:-}" ]] && echo "$name nothing" || echo "$name $VERSION"; done
elif [[ "$*" == *"${FAILS:-no such}"* ]]; then
  exit 1
fi
"""


class Config(unittest.TestCase):
    def test_a_mutant_runs_the_one_test_that_ends_at_the_first_failure(self):
        arguments = CONFIG["additional_cargo_test_args"]
        self.assertEqual(arguments[:3], ["--", "--ignored", "--exact"])
        [name] = arguments[3:]
        # A name no test has would run none, and every mutant would pass.
        found = re.search(rf"(?s)#\[ignore = [^\]]+\]\nfn {name}\(\) {{\n(.*?)\n}}", SUITE)
        self.assertIsNotNone(found, name)
        self.assertIn('passes(&["--first"])', found.group(1))

    def test_the_suite_s_own_run_asks_every_test(self):
        whole = SUITE.split("#[ignore", 1)[0]
        self.assertIn("passes(&[])", whole)
        self.assertIn('passes(&["--slow"])', whole)
        self.assertNotIn("--first", whole.split("fn passes", 1)[1])

    def test_a_mutant_is_built_as_dev_is_without_debug_information(self):
        profiles = tomllib.loads((PHP / "Cargo.toml").read_text())["profile"]
        self.assertEqual(profiles[CONFIG["profile"]], {"inherits": "dev", "debug": False})


class Vectors(unittest.TestCase):
    """vectors.sh in a tree of its manifests, with a PHP that runs nothing."""

    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name in ("tests", "packages/php/lunarlight", "bin"):
            (self.root / ("bindings/php/tests" if name == "tests" else name)).mkdir(parents=True)
        shutil.copy(PHP / "vectors.sh", self.root / "bindings/php/vectors.sh")
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n')
        shutil.copy(PHP / "Cargo.toml", self.root / "bindings/php/Cargo.toml")
        for component in CARRIED:
            manifest = self.root / f"crates/lunarlight-{component}/Cargo.toml"
            manifest.parent.mkdir(parents=True)
            manifest.write_text("version.workspace = true\n")
        for name, text in {"bindings/php/library.sh": "echo /the/library.so", "bin/php": FAKE,
                           "bindings/php/tests/tools.sh": 'echo "${1:-/own}/bin"'}.items():
            path = self.root / name
            path.write_text(text if text.startswith("#!") else f"#!/usr/bin/env bash\n{text}\n")
            path.chmod(0o755)

    def run_with(self, *arguments: str, **env: str) -> tuple[subprocess.CompletedProcess, list[str]]:
        ran = self.root / "ran"
        ran.write_text("")
        run = subprocess.run(["bash", str(self.root / "bindings/php/vectors.sh"), *arguments], capture_output=True,
                             text=True, check=False, env={**os.environ, "RAN": str(ran), "VERSION": "1.2.3",
                                                          "PATH": f"{self.root}/bin:{os.environ['PATH']}", **env})
        return run, [line for line in ran.read_text().splitlines() if line.strip()]

    def test_one_php_answers_for_every_version_and_each_suite_has_its_own(self):
        run, ran = self.run_with()
        self.assertEqual(run.returncode, 0, run.stderr)
        asked = [line for line in ran if line.startswith("-n ")]
        self.assertEqual(len(asked), 1)
        for constant in ("LUNARLIGHT_CRYPTO_RUSTCRYPTO_VERSION", "LUNARLIGHT_WEBHOOK_SIGN_VERSION",
                         "LUNARLIGHT_EGRESS_TOKIO_VERSION", "LUNARLIGHT_YAML_VERSION"):
            self.assertIn(f" {constant} ", f"{asked[0]} ")
        self.assertEqual(len(ran), 3)

    def test_a_part_that_is_missing_or_at_another_version_is_named(self):
        run, ran = self.run_with(ODD="LUNARLIGHT_WEBHOOK_SIGN_VERSION")
        self.assertEqual((run.returncode, len(ran)), (1, 1))
        self.assertEqual(run.stderr, "php: LUNARLIGHT_WEBHOOK_SIGN_VERSION is nothing, and the workspace is at 1.2.3\n")
        run, _ = self.run_with(VERSION="1.2.4")
        self.assertEqual(run.returncode, 1)
        self.assertIn("php: LUNARLIGHT_YAML_VERSION is 1.2.4, and the workspace is at 1.2.3\n", run.stderr)

    def test_the_first_failure_ends_a_mutant_s_run_alone(self):
        stops = {"--stop-on-defect", "--stop-on-deprecation", "--stop-on-notice", "--stop-on-skipped"}
        for arguments, stopped, group, suites in [(["--first"], stops, "--exclude-group=slow", 2),
                                                  ([], set(), "--exclude-group=slow", 2),
                                                  (["--slow"], set(), "--group=slow", 1)]:
            with self.subTest(arguments=arguments):
                run, ran = self.run_with(*arguments)
                self.assertEqual(run.returncode, 0, run.stderr)
                phpunit = [line.split() for line in ran if "phpunit" in line]
                self.assertEqual(len(phpunit), suites)
                self.assertIn(group, phpunit[0])
                for words in phpunit:
                    self.assertEqual({word for word in words if word.startswith("--stop")}, stopped)
        self.assertEqual(self.run_with("--all")[0].returncode, 2)

    def test_the_suite_that_fails_ends_a_mutant_s_run_alone(self):
        for arguments, fails, started in [(["--first"], "/own/bin/phpunit", 2), ([], "/own/bin/phpunit", 3),
                                          ([], "lunarlight/bin/phpunit", 3), (["--slow"], "/own/bin/phpunit", 2)]:
            with self.subTest(arguments=arguments, fails=fails):
                run, ran = self.run_with(*arguments, FAILS=fails)
                self.assertEqual((run.returncode, len(ran)), (1, started))


if __name__ == "__main__":
    unittest.main()
