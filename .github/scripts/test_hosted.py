"""The tests of the glue .cargo/mutants-wasm.toml lists, run once as they
are inside their hosts, by hosted.sh and by a job of CI each:
python3 -m unittest discover .github/scripts"""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
wasm = __import__("mutants-wasm")

# What each job runs, by the kind of the tests.
RUNS = {"node": ".github/scripts/hosted.sh node --install", "workerd": ".github/scripts/workerd.sh --install",
        "deno": ".github/scripts/hosted.sh deno --install", "wasmtime": ".github/scripts/wasmtime.sh",
        "spin": ".github/scripts/hosted.sh spin", "vectors": '.github/scripts/vectors-reached.sh "$BASE"'}


def job(name: str) -> str:
    """The text of the job of CI called `name`, as its report calls it."""
    called, _, inner = name.partition(" / ")
    text = (ROOT / f".github/workflows/{'adapters' if called == 'adapters' else 'ci'}.yml").read_text()
    wanted = inner if called == "adapters" else called
    return re.search(rf"(?m)^  {re.escape(wanted)}:\n((?:    .*\n|\n)*)", text).group(1)


class Jobs(unittest.TestCase):
    def test_every_kind_of_tests_has_a_job_that_runs_them_as_they_are(self):
        self.assertEqual(set(RUNS), wasm.TESTS)
        self.assertEqual(set(wasm.JOBS), wasm.TESTS)
        for tests, run in RUNS.items():
            with self.subTest(tests=tests):
                self.assertEqual(job(wasm.JOBS[tests]).count(run), 1)

    def test_no_job_runs_them_twice(self):
        texts = [path.read_text() for path in sorted((ROOT / ".github/workflows").glob("*.yml"))]
        for tests in ("node", "deno", "spin"):
            with self.subTest(tests=tests):
                self.assertEqual(sum(text.count(f"hosted.sh {tests}") for text in texts), 1)
        # Those whose tests run in a host. One that only the tests of others
        # reach there, as testkit, has tests of its own a job may ask for.
        for package in {name for tests in wasm.TESTS for name in wasm.tested(tests, wasm.crates())}:
            for text in texts:
                self.assertNotRegex(text, rf"-p {package}(?![\w-])")

    def test_the_scripts_that_find_their_crates_themselves_find_the_listed_ones(self):
        # wasmtime.sh runs each crate and binding that holds a tests/wasmtime.mjs, and
        # vectors/run.sh the module of bindings/wasm.
        found = {path.parts[-3] for path in ROOT.glob("crates/*/tests/wasmtime.mjs")}
        found |= {f"lunarlight-{path.parts[-3]}" for path in ROOT.glob("bindings/*/tests/wasmtime.mjs")}
        self.assertEqual(found, set(wasm.tested("wasmtime", wasm.crates())))
        self.assertIn('run "${binding}" "${binding}/vectors.sh"', (ROOT / "vectors/run.sh").read_text())
        self.assertEqual(wasm.tested("vectors", wasm.crates()), ["lunarlight-wasm"])
        self.assertIn("mutants-wasm.py tested workerd", (HERE / "workerd.sh").read_text())


class HostedSh(unittest.TestCase):
    """hosted.sh over a list of its own, with a cargo that writes down how it
    was called and fails where it is told to."""

    LIST = "".join(f'[[crate]]\npackage = "{package}"\ntests = "{tests}"\nfiles = ["crates/{package}/src/x.rs"]\n'
                   for package, tests in [("a-js", "node"), ("b-js", "node"), ("c-spin", "spin"), ("d-spin", "spin")])

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)
        (self.root / ".github/scripts").mkdir(parents=True)
        (self.root / ".cargo").mkdir()
        (self.root / "bin").mkdir()
        for script in ["hosted.sh", "mutants-wasm.py", "wasm-bindgen.sh"]:
            shutil.copy2(HERE / script, self.root / ".github/scripts" / script)
        (self.root / ".cargo/mutants-wasm.toml").write_text(self.LIST)
        (self.root / "Cargo.lock").write_text('[[package]]\nname = "wasm-bindgen"\nversion = "0.2.1"\n')
        self.tool("cargo", 'echo "$* [${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER:-}] [${RUSTFLAGS:-}]" >> "$LOG"\n'
                           'case " $* " in *" ${FAILS:-none} "*) exit 100 ;; esac')
        self.tool("wasm-bindgen", "echo 'wasm-bindgen 0.2.1'")
        self.tool("wasm-bindgen-test-runner", "echo 'wasm-bindgen-test-runner 0.2.1'")

    def tool(self, name: str, body: str):
        path = self.root / "bin" / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def ran(self, *argv: str, **variables: str) -> tuple[subprocess.CompletedProcess, list[str]]:
        log = self.root / "cargo.log"
        log.unlink(missing_ok=True)
        kept = {key: value for key, value in os.environ.items()
                if key not in {"RUSTFLAGS", "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER"}}
        environment = {**kept, "PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}", "LOG": str(log),
                       **variables}
        run = subprocess.run(["bash", str(self.root / ".github/scripts/hosted.sh"), *argv], capture_output=True,
                             text=True, check=False, env=environment)
        return run, log.read_text().splitlines() if log.exists() else []

    def test_node_runs_every_listed_crate_at_once_as_its_mutants_are_tested(self):
        run, calls = self.ran("node")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(calls, ["test --locked --all-features --no-fail-fast --target wasm32-unknown-unknown "
                                 "-p a-js -p b-js [wasm-bindgen-test-runner] [-D warnings]"])

    def test_a_test_that_fails_fails_the_run(self):
        self.assertEqual(self.ran("node", FAILS="b-js")[0].returncode, 100)

    def test_spin_runs_each_crate_by_itself_and_every_one(self):
        run, calls = self.ran("spin", FAILS="c-spin")
        self.assertEqual(run.returncode, 1)
        self.assertEqual(calls, [f"nextest run --locked --no-fail-fast -p {crate} --run-ignored only [] []"
                                 for crate in ("c-spin", "d-spin")])

    def test_a_host_with_no_crate_is_refused_and_so_is_none(self):
        run, calls = self.ran("deno")
        self.assertEqual((run.returncode, calls), (1, []))
        self.assertIn("lists no crate for deno", run.stderr)
        for argv in [(), ("browser",), ("workerd",)]:
            with self.subTest(argv=argv):
                self.assertEqual(self.ran(*argv)[0].returncode, 2)

    def test_a_wasm_bindgen_of_another_version_is_refused_before_anything_is_built(self):
        self.tool("wasm-bindgen", "echo 'wasm-bindgen 0.2.0'")
        run, calls = self.ran("node")
        self.assertEqual((run.returncode, calls), (1, []))


if __name__ == "__main__":
    unittest.main()
