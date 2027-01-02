"""The checks php-ext.sh, python.sh, alone.sh and standalone.sh run one after another, over
tools that say how they were called and fail where a test plants it: python3 -m
unittest discover .github/scripts"""
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
# A tool that writes down how it was called, and fails where that holds one
# of the lines of FAILS.
TOOL = """#!/usr/bin/env bash
said="${0##*/} $*"
echo "$said" >> "$RAN"
while IFS= read -r planted; do
  if [[ -n "$planted" && "$said" == *"$planted"* ]]; then exit 3; fi
done <<<"$FAILS"
case "$said" in
  "cargo metadata "*) echo '{"packages": [{"name": "one"}, {"name": "two"}, {"name": "lunarlight-testkit"}]}' ;;
  "cargo run "*) echo one ;;
  "tools.sh"*) echo "/tools" ;;
  "install-tool.sh --version "*) echo 1.2.3 ;;
  "viceroy --version") echo "viceroy ${VICEROY:-1.2.3}" ;;
esac
"""
# What each step of `check` calls, in order.
PHP = ["cargo fmt", "tools.sh", "php /tools/php-cs-fixer", "php bindings/php/tests/width.php", "cargo clippy",
       "cargo clippy", "cargo deny", "tools.sh", "php /tools/phpstan", "tools.sh packages/php/lunarlight",
       "php /tools/phpstan", "cargo test"]
UV = "--no-build --no-binary-package lunarlight-native --no-binary-package lunarlight-a --no-binary-package lunarlight-b"
PYTHON = ["cargo fmt", "uv run --locked --no-build --only-group lint ruff format", "cargo clippy", "cargo deny",
          "uv sync --all-packages", f"uv run --locked {UV} pytest",
          "uv run --locked --no-build --only-group lint ruff check", f"uv run --locked {UV} true",
          f"uv run --locked {UV} mypy ../../bindings/python", f"uv run --locked {UV} mypy a/src a/tests",
          f"uv run --locked {UV} mypy b/src b/tests"]
# What each step of standalone.sh's `check` calls, and what follows in Viceroy
# in each workspace.
APART = ["install-tool.sh --version viceroy", "cargo fmt", "cargo clippy", "cargo clippy", "cargo deny",
         "cargo nextest run --all-features --locked --no-fail-fast", "cargo llvm-cov", "viceroy --version",
         "cargo test --locked --lib --target wasm32-wasip1"]
HOSTED = {"lunarlight-egress-fastly": ["cargo nextest run --locked --no-fail-fast --run-ignored only"],
          "lunarlight-moth-fastly": ["node ../../crates/lunarlight-testkit/node/limited.mjs tests/viceroy.mjs",
                                     "node ../../crates/lunarlight-testkit/node/limited.mjs tests/conformance.mjs"],
          "lunarlight-store-fastly-kv": ["node ../../crates/lunarlight-testkit/node/limited.mjs --within=180,600"]}


class Steps(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        for name in (".github/scripts", "bin", "bindings/php/tests", "bindings/python", "packages/python/a",
                     "packages/python/b"):
            (self.root / name).mkdir(parents=True)
        for name in ("steps.sh", "php-ext.sh", "python.sh", "alone.sh", "standalone.sh"):
            shutil.copy2(ROOT / ".github/scripts" / name, self.root / ".github/scripts" / name)
        shutil.copy2(ROOT / "bindings/php/toolchain.sh", self.root / "bindings/php/toolchain.sh")
        for name in HOSTED:
            (self.root / "standalone" / name).mkdir(parents=True)
            (self.root / "standalone" / name / "Cargo.toml").write_text("")
        for name in ("bin/cargo", "bin/php", "bin/uv", "bin/node", "bin/viceroy", "bindings/php/tests/tools.sh",
                     ".github/scripts/install-tool.sh"):
            (self.root / name).write_text(TOOL)
            (self.root / name).chmod(0o755)
        (self.root / "packages/python/pyproject.toml").write_text('[tool.uv.workspace]\nmembers = ["a", "b"]\n')
        for name in "ab":
            (self.root / f"packages/python/{name}/pyproject.toml").write_text(f'[project]\nname = "lunarlight-{name}"\n')

    def ran(self, script: str, *arguments: str, fails: str = "", **env: str) -> tuple[int, list[str], list[str]]:
        """How the script ended, what it called and what it says failed."""
        called = self.root / "ran"
        called.write_text("")
        run = subprocess.run([str(self.root / ".github/scripts" / script), *arguments], capture_output=True, text=True,
                             check=False, env={**os.environ, "RAN": str(called), "FAILS": fails, **env,
                                               "DYLD_FALLBACK_LIBRARY_PATH": "/none",
                                               "PATH": f"{self.root}/bin:{os.environ['PATH']}"})
        listed = [line.strip() for line in run.stderr.splitlines() if line.startswith("  ")]
        return run.returncode, called.read_text().splitlines(), listed

    def calls(self, called: list[str], wanted: list[str]) -> None:
        self.assertEqual([line[:len(want)] for line, want in zip(called, wanted)], wanted)
        self.assertEqual(len(called), len(wanted), called)

    def test_a_green_run_calls_each_check_once_and_lists_nothing(self):
        for script, wanted in (("php-ext.sh", PHP), ("python.sh", PYTHON)):
            with self.subTest(script=script):
                ended, called, listed = self.ran(script)
                self.assertEqual((ended, listed), (0, []))
                self.calls(called, wanted)

    def test_each_check_runs_past_one_that_failed_and_the_run_ends_red(self):
        for script, fails, wanted, names in [
            ("php-ext.sh", "php-cs-fixer", PHP, ["fmt of the PHP"]),
            ("php-ext.sh", "cargo fmt\ncargo test", PHP, ["fmt of the Rust", "vectors"]),
            ("php-ext.sh", "width.php\ncargo clippy\ncargo deny\nphpstan", PHP,
             ["fmt, the width of a line", "clippy", "clippy with every feature", "deny", "analyse of the tests",
              "analyse of the adapters"]),
            ("python.sh", "ruff format\ncargo clippy\ncargo deny", PYTHON, ["fmt of the Python", "clippy", "deny"]),
            ("python.sh", "cargo fmt\npytest\nruff check\nlunarlight_native\na/src", PYTHON,
             ["fmt of the Rust", "vectors", "lint, ruff", "lint, the types of the extension", "lint, the types of a"]),
        ]:
            with self.subTest(script=script, fails=fails):
                ended, called, listed = self.ran(script, fails=fails)
                self.assertEqual((ended, listed), (1, names))
                self.calls(called, wanted)

    def test_a_check_ends_where_what_it_needs_failed(self):
        # No tool is run that was not installed.
        ended, called, listed = self.ran("php-ext.sh", fails="tools.sh")
        self.assertEqual((ended, listed), (1, ["fmt of the PHP", "analyse of the tests", "analyse of the adapters"]))
        self.calls(called, [line for line in PHP if "/tools/" not in line])
        # Nor a test or a type read in an environment that was not made.
        ended, called, listed = self.ran("python.sh", fails="uv sync\n true")
        self.assertEqual((ended, listed), (1, ["vectors", "lint, the environment mypy reads the types in"]))
        self.calls(called, [line for line in PYTHON if "pytest" not in line and "mypy" not in line])

    def test_a_step_asked_by_name_ends_red_where_it_fails(self):
        for script, step, call in [("php-ext.sh", "features", "cargo hack"), ("php-ext.sh", "coverage", "cargo llvm-cov"),
                                   ("python.sh", "features", "cargo hack"), ("python.sh", "coverage", "uv run"),
                                   ("python.sh", "native-coverage", "cargo llvm-cov")]:
            with self.subTest(script=script, step=step):
                ended, called, listed = self.ran(script, step, fails=call)
                self.assertEqual((ended, listed), (1, [step]))
                self.assertIn(call, called[-1])
        for script in ("php-ext.sh", "python.sh"):
            self.assertEqual(self.ran(script, "nothing")[0], 2)

    def test_a_standalone_workspace_is_asked_every_check(self):
        for name, hosted in HOSTED.items():
            with self.subTest(name=name):
                ended, called, listed = self.ran("standalone.sh", name)
                self.assertEqual((ended, listed), (0, []))
                self.calls(called, APART + hosted)
        name, hosted = "lunarlight-moth-fastly", HOSTED["lunarlight-moth-fastly"]
        for fails, wanted, names in [
            ("cargo fmt\n--target wasm32-wasip1 --\nnextest run", APART + hosted,
             ["fmt", "clippy for wasm32-wasip1", "test"]),
            ("cargo deny\nllvm-cov\n--lib\nviceroy.mjs", APART + hosted,
             ["deny", "coverage", "viceroy, the library's tests", "viceroy, the example service"]),
            ("conformance.mjs", APART + hosted, ["viceroy, the suite of every host"]),
        ]:
            with self.subTest(fails=fails):
                ended, called, listed = self.ran("standalone.sh", name, fails=fails)
                self.assertEqual((ended, listed), (1, names))
                self.calls(called, wanted)
        # No test runs in another Viceroy than the one pinned.
        ended, called, listed = self.ran("standalone.sh", name, VICEROY="1.2.2")
        self.assertEqual((ended, listed), (1, ["viceroy"]))
        self.calls(called, APART[:-1])
        self.assertEqual(self.ran("standalone.sh", name, "nothing")[0], 2)

    def test_python_lists_its_packages_and_nothing_else(self):
        run = subprocess.run([str(self.root / ".github/scripts/python.sh"), "list"], capture_output=True, text=True,
                             check=False)
        self.assertEqual((run.returncode, run.stdout, run.stderr), (0, "a\nb\n", ""))

    def test_every_set_of_features_is_built_past_one_that_fails(self):
        for script, arguments, builds in [("php-ext.sh", ["features"], 1), ("python.sh", ["features"], 1),
                                          ("alone.sh", ["--on", "host"], 5)]:
            with self.subTest(script=script):
                ended, called, _ = self.ran(script, *arguments)
                hacked = [line for line in called if line.startswith("cargo hack ")]
                self.assertEqual((ended, len(hacked)), (0, builds))
                for line in hacked:
                    self.assertIn(" --each-feature --keep-going ", line.split(" -- ")[0])

    def test_alone_names_every_crate_that_failed(self):
        ended, called, listed = self.ran("alone.sh", "--on", "host", fails="-p one\n--doc")
        self.assertEqual((ended, listed), (1, ["lunarlight-testkit's doctests on host", "one on host"]))
        self.assertEqual(len([line for line in called if line.startswith("cargo hack ")]), 5)


if __name__ == "__main__":
    unittest.main()
