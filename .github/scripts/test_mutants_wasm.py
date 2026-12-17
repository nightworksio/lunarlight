"""The files compiled for wasm32-unknown-unknown alone, each mutated by one
run of mutants.sh, as .cargo/mutants-wasm.toml lists them:
python3 -m unittest discover .github/scripts"""
import fnmatch
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
wasm = __import__("mutants-wasm")

# The attribute of a module the workspace builds for wasm32-unknown-unknown
# alone, on the line before its `mod`.
ALONE = '#[cfg(all(target_family = "wasm", target_os = "unknown"))]'
MODULE = re.compile(r"^\s*(?:pub(?:\([a-z]+\))? )?mod ([a-z_0-9]+);$")
# What a call of the fake cargo writes, an argument to a field.
SEPARATOR = "\x1f"


def wasm_alone(root: pathlib.Path) -> set[str]:
    """Every file of the workspace's sources that a module built for
    wasm32-unknown-unknown alone is in: its own, and every one below its
    directory."""
    found: set[str] = set()
    for source in sorted([*root.glob("crates/*/src/**/*.rs"), *root.glob("bindings/*/src/**/*.rs")]):
        lines = source.read_text().splitlines()
        for before, line in zip(lines, lines[1:]):
            if before.strip() != ALONE or not (match := MODULE.match(line)):
                continue
            directory = source.parent if source.name in {"lib.rs", "main.rs", "mod.rs"} else source.with_suffix("")
            name = match.group(1)
            for file in [directory / f"{name}.rs", directory / name / "mod.rs", *(directory / name).rglob("*.rs")]:
                if file.is_file():
                    found.add(file.relative_to(root).as_posix())
    return found


def excluded(root: pathlib.Path) -> list[str]:
    """The globs .cargo/mutants.toml leaves out of every run."""
    return tomllib.loads((root / ".cargo/mutants.toml").read_text())["exclude_globs"]


class EachFileIsMutatedByOneRun(unittest.TestCase):
    def test_every_file_built_for_the_target_alone_is_listed_or_excluded_and_never_both(self):
        listed = {file for crate in wasm.crates() for file in crate["files"]}
        globs = excluded(ROOT)
        alone = wasm_alone(ROOT)
        self.assertTrue(alone)
        for file in sorted(alone):
            left_out = any(fnmatch.fnmatchcase(file, glob) for glob in globs)
            with self.subTest(file=file):
                self.assertTrue(file in listed or left_out,
                                f"{file} is built for wasm32-unknown-unknown alone, and is mutated by no run")
                self.assertFalse(file in listed and left_out,
                                 f"{file} is in .cargo/mutants-wasm.toml, and mutants.toml leaves it out of that run too")

    def test_every_file_listed_is_built_for_the_target_alone(self):
        alone = wasm_alone(ROOT)
        for crate in wasm.crates():
            for file in crate["files"]:
                with self.subTest(file=file):
                    self.assertIn(file, alone, f"{file} is built for the host, whose run leaves it out")

    def test_a_file_built_for_the_target_alone_is_found(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source = root / "crates/a/src"
            (source / "glue").mkdir(parents=True)
            (source / "lib.rs").write_text(f"{ALONE}\nmod glue;\n#[cfg(test)]\nmod tests;\nmod plain;\n")
            for name in ["glue.rs", "glue/inner.rs", "tests.rs", "plain.rs"]:
                (source / name).write_text("")
            self.assertEqual(wasm_alone(root), {"crates/a/src/glue.rs", "crates/a/src/glue/inner.rs"})


class TheGate(unittest.TestCase):
    def test_a_push_s_shards_list_and_mutate_both_runs_and_have_node(self):
        # The kit's bases job lists with `mutants-list` and each shard runs
        # `mutants`, so both name mutants.sh with neither side alone, and a
        # shard sets up the node the wasm run tests in.
        ci = (ROOT / ".github/workflows/ci.yml").read_text()
        for tier in ["mutants-list", "mutants"]:
            with self.subTest(tier=tier):
                called = re.search(rf"(?m)^      {tier}: \.github/scripts/mutants\.sh (.*)$", ci)
                self.assertIsNotNone(called)
                self.assertNotRegex(called.group(1), r"--host|--wasm")
        self.assertRegex(ci, r"(?m)^      mutants-setup: (?:.* )?node(?: .*)?$")


class TheList(unittest.TestCase):
    def read(self, text: str) -> list[dict]:
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "mutants-wasm.toml"
            path.write_text(text)
            return wasm.crates(path)

    def test_the_list_is_read(self):
        packages = [crate["package"] for crate in wasm.crates()]
        self.assertIn("lunarlight-crypto-webcrypto", packages)
        self.assertEqual(len(packages), len(set(packages)))

    def test_what_is_not_a_list_of_crates_is_refused(self):
        crate = '[[crate]]\npackage = "a"\ntests = "node"\nfiles = ["crates/a/src/x.rs"]\n'
        self.assertEqual(self.read(crate)[0]["package"], "a")
        for text in ["", "crate = 1\n", crate.replace('"node"', '"browser"'),
                     crate.replace("crates/a/src/x.rs", "crates/b/src/x.rs"),
                     crate.replace("x.rs", "x.txt"), crate.replace('["crates/a/src/x.rs"]', "[]"),
                     crate + crate, crate + 'more = "x"\n', crate.replace('"a"', '"A b"'), "[[crate\n"]:
            with self.subTest(text=text), self.assertRaises(wasm.Unreadable):
                self.read(text)

    def test_the_script_writes_the_files_and_the_crates(self):
        def said(*argv: str) -> subprocess.CompletedProcess:
            return subprocess.run([sys.executable, str(HERE / "mutants-wasm.py"), *argv], capture_output=True,
                                  text=True, check=False)

        crates = wasm.crates()
        self.assertEqual(said("files").stdout.split(), [file for crate in crates for file in crate["files"]])
        self.assertEqual(said("files", crates[0]["package"]).stdout.split(), crates[0]["files"])
        self.assertEqual(said("files", "no-such-crate").stdout, "")
        self.assertEqual(said("crates").stdout.splitlines(),
                         [f"{crate['package']} {crate['tests']}" for crate in crates])
        self.assertEqual(said("nothing").returncode, 2)


class MutantsSh(unittest.TestCase):
    """mutants.sh run with a cargo that writes down how it was called, in a
    copy of the scripts and the list, so no run writes into the tree."""

    SCRIPTS = ["mutants.sh", "mutants-wasm.py", "kit-mutants.sh", "kit-diff.sh", "kit-ledger.py", "shards.py",
               "bounded.sh", "wasm-bindgen.sh", "miniflare.sh"]

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)
        (self.root / ".github/scripts").mkdir(parents=True)
        (self.root / ".cargo").mkdir()
        for script in self.SCRIPTS:
            shutil.copy2(HERE / script, self.root / ".github/scripts" / script)
        (self.root / ".cargo/mutants-wasm.toml").write_text(
            '[[crate]]\npackage = "a-js"\ntests = "node"\nfiles = ["crates/a-js/src/x.rs", "crates/a-js/src/y.rs"]\n'
            '[[crate]]\npackage = "b-worker"\ntests = "workerd"\nfiles = ["crates/b-worker/src/z.rs"]\n')
        (self.root / "Cargo.lock").write_text('[[package]]\nname = "wasm-bindgen"\nversion = "0.2.1"\n')
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.log = self.root / "cargo.log"
        self.tool("cargo", f"""printf '%s{SEPARATOR}' "$@" >> "$LOG"
printf 'runner=%s miniflare=%s\\n' "${{CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER:-}}" "${{LUNARLIGHT_MINIFLARE:-}}" >> "$LOG"
case " $* " in
  *" --list "*) [ -z "$TAKEN" ] || echo "$TAKEN" ;;
  *" --workspace "*) exit "${{HOST_EXIT:-0}}" ;;
esac""")
        self.tool("wasm-bindgen", "echo 'wasm-bindgen 0.2.1'")
        self.tool("node", "exit 0")

    def tool(self, name: str, body: str):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def run_mutants(self, *argv: str, **variables: str) -> tuple[subprocess.CompletedProcess, list[tuple]]:
        environment = {**{key: value for key, value in os.environ.items()
                          if key not in {"MUTANTS_SELECTED", "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER"}},
                       "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}", "LOG": str(self.log),
                       "EVENT": "everything", "TAKEN": "", "LUNARLIGHT_MINIFLARE": "/miniflare", **variables}
        run = subprocess.run(["bash", str(self.root / ".github/scripts/mutants.sh"), *argv], capture_output=True,
                             text=True, check=False, env=environment)
        calls = []
        if self.log.exists():
            for line in self.log.read_text().splitlines():
                *argv_, after = line.split(SEPARATOR)
                calls.append((argv_, after))
        return run, calls

    def test_the_host_s_run_leaves_every_listed_file_out_and_each_crate_s_run_takes_its_own(self):
        run, calls = self.run_mutants("--list")
        self.assertEqual(run.returncode, 0, run.stderr)
        host, js, worker = (argv for argv, _ in calls)
        self.assertEqual(host[:2], ["mutants", "--workspace"])
        self.assertEqual([host[at + 1] for at, flag in enumerate(host) if flag == "--exclude"],
                         ["crates/a-js/src/x.rs", "crates/a-js/src/y.rs", "crates/b-worker/src/z.rs"])
        self.assertNotIn("--file", host)
        self.assertEqual(js[:3], ["mutants", "--package", "a-js"])
        self.assertEqual([js[at + 1] for at, flag in enumerate(js) if flag == "--file"],
                         ["crates/a-js/src/x.rs", "crates/a-js/src/y.rs"])
        self.assertIn("--cargo-arg=--target=wasm32-unknown-unknown", js)
        self.assertEqual(js[js.index("--test-tool") + 1], "cargo")
        self.assertEqual([worker[at + 1] for at, flag in enumerate(worker) if flag == "--file"],
                         ["crates/b-worker/src/z.rs"])
        self.assertEqual(worker[worker.index("--package") + 1], "b-worker")
        self.assertIn("--cargo-test-arg=--run-ignored", worker)
        self.assertEqual(worker[worker.index("--cargo-test-arg=--run-ignored") + 1], "--cargo-test-arg=only")
        self.assertNotIn("--exclude", js + worker)
        for argv in [host, js, worker]:
            self.assertEqual(argv[-1], "--list")

    def test_a_crate_with_no_mutant_taken_sets_nothing_up_and_runs_nothing(self):
        self.tool("wasm-bindgen", "exit 1")
        run, calls = self.run_mutants("--in-place")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual([argv[-1] for argv, _ in calls], ["--in-place", "--list", "--list"])
        self.assertIn("no mutant of a-js is taken", run.stderr)
        self.assertIn("no mutant of b-worker is taken", run.stderr)
        self.assertFalse((self.root / "mutants.out").exists())

    def test_a_crate_s_mutants_are_tested_where_its_list_says_and_kept_below_the_host_s(self):
        run, calls = self.run_mutants("--wasm", "--in-place", TAKEN="crates/a-js/src/x.rs:1:1: replace f with ()")
        self.assertEqual(run.returncode, 0, run.stderr)
        runs = [(argv, after) for argv, after in calls if "--list" not in argv]
        self.assertEqual(len(runs), 2)
        (js, js_env), (worker, worker_env) = runs
        self.assertEqual(js[js.index("--output") + 1], "mutants.out/a-js")
        self.assertEqual(worker[worker.index("--output") + 1], "mutants.out/b-worker")
        self.assertEqual(js[-1], "--in-place")
        self.assertIn("runner=wasm-bindgen-test-runner", js_env)
        self.assertIn("miniflare=/miniflare", worker_env)
        self.assertTrue((self.root / "mutants.out/a-js").is_dir())

    def test_a_wasm_bindgen_of_another_version_is_refused_before_a_mutant_is_built(self):
        self.tool("wasm-bindgen", "echo 'wasm-bindgen 0.2.0'")
        self.tool("cargo", f"""printf '%s{SEPARATOR}' "$@" >> "$LOG"; echo >> "$LOG"
case " $* " in *" --list "*) echo "$TAKEN" ;; *" install "*) exit 1 ;; esac""")
        run, calls = self.run_mutants("--wasm", "a-js", TAKEN="crates/a-js/src/x.rs:1:1: replace f with ()")
        self.assertNotEqual(run.returncode, 0)
        self.assertEqual([argv[0] for argv, _ in calls], ["mutants", "install"])

    def test_node_is_needed_where_a_mutant_is_taken(self):
        # A PATH of the fakes and the tools the scripts need, and no node.
        (self.bin / "node").unlink()
        for tool in ["bash", "python3", "dirname", "sed", "tr", "awk", "mkdir", "env"]:
            (self.bin / tool).symlink_to(shutil.which(tool))
        run, _ = self.run_mutants("--wasm", "a-js", TAKEN="crates/a-js/src/x.rs:1:1: replace f with ()",
                                  PATH=str(self.bin))
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("node, which is missing", run.stderr)

    def test_every_run_is_made_and_the_first_that_fails_is_the_answer(self):
        run, calls = self.run_mutants("--in-place", HOST_EXIT="2",
                                      TAKEN="crates/a-js/src/x.rs:1:1: replace f with ()")
        self.assertEqual(run.returncode, 2)
        self.assertEqual(len([argv for argv, _ in calls if "--list" not in argv]), 3)

    def test_a_side_or_a_package_takes_its_own_runs_alone(self):
        def packages(*argv: str) -> list[str]:
            self.log.unlink(missing_ok=True)
            run, calls = self.run_mutants(*argv, "--list")
            self.assertEqual(run.returncode, 0, run.stderr)
            return [argv_[argv_.index("--package") + 1] if "--package" in argv_ else "workspace"
                    for argv_, _ in calls]

        self.assertEqual(packages("--host"), ["workspace"])
        self.assertEqual(packages("--wasm"), ["a-js", "b-worker"])
        self.assertEqual(packages("b-worker"), ["b-worker", "b-worker"])
        self.assertEqual(packages("other"), ["other"])
        self.assertEqual(packages("--wasm", "a-js"), ["a-js"])


if __name__ == "__main__":
    unittest.main()
