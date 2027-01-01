"""The files compiled for wasm32-unknown-unknown or wasm32-wasip2 alone,
each mutated by one run of mutants.sh, as .cargo/mutants-wasm.toml lists
them:
python3 -m unittest discover .github/scripts"""
import contextlib
import fnmatch
import io
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
import unittest.mock

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
wasm = __import__("mutants-wasm")

# The attributes of a module the workspace builds for wasm32-unknown-unknown
# or wasm32-wasip2 alone, on the line before its `mod`.
UNKNOWN = '#[cfg(all(target_family = "wasm", target_os = "unknown"))]'
WASIP2 = '#[cfg(all(target_os = "wasi", target_env = "p2"))]'
ALONE = {UNKNOWN, WASIP2}
# The image of the Postgres server of adapters.yml's spin job.
IMAGE = re.compile(r"postgres:[^\s@]+@sha256:[0-9a-f]{64}")
MODULE = re.compile(r"^\s*(?:pub(?:\([a-z]+\))? )?mod ([a-z_0-9]+);$")
# What a call of the fake cargo writes, an argument to a field.
SEPARATOR = "\x1f"


def wasm_alone(root: pathlib.Path) -> set[str]:
    """Every file of the workspace's sources that a module built for
    wasm32-unknown-unknown or wasm32-wasip2 alone is in: its own, and every
    one below its directory."""
    found: set[str] = set()
    for source in sorted([*root.glob("crates/*/src/**/*.rs"), *root.glob("bindings/*/src/**/*.rs"),
                          *root.glob("bindings/*/*/src/**/*.rs")]):
        lines = source.read_text().splitlines()
        for before, line in zip(lines, lines[1:]):
            if before.strip() not in ALONE or not (match := MODULE.match(line)):
                continue
            directory = source.parent if source.name in {"lib.rs", "main.rs", "mod.rs"} else source.with_suffix("")
            name = match.group(1)
            for file in [directory / f"{name}.rs", directory / name / "mod.rs", *(directory / name).rglob("*.rs")]:
                if file.is_file():
                    found.add(file.relative_to(root).as_posix())
    return found


def excluded(root: pathlib.Path) -> list[str]:
    """The globs .cargo/mutants.toml leaves out of every run."""
    return tomllib.loads((root / ".cargo/mutants.toml").read_text()).get("exclude_globs", [])


class EachFileIsMutatedByOneRun(unittest.TestCase):
    def test_every_file_built_for_a_wasm_target_alone_is_listed_and_none_is_left_out(self):
        # Every such file is mutated for its target: none is left out by
        # mutants.toml, which would leave it out of its own run too.
        listed = {file for crate in wasm.crates() for file in crate["files"]}
        globs = excluded(ROOT)
        alone = wasm_alone(ROOT)
        self.assertTrue(alone)
        for file in sorted(alone):
            with self.subTest(file=file):
                self.assertIn(file, listed, f"{file} is built for a wasm target alone, and is mutated by no run")
                self.assertFalse(any(fnmatch.fnmatchcase(file, glob) for glob in globs),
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
            (source / "lib.rs").write_text(
                f"{UNKNOWN}\nmod glue;\n{WASIP2}\npub mod component;\n#[cfg(test)]\nmod tests;\n"
                f'#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]\nmod both;\nmod plain;\n')
            for name in ["glue.rs", "glue/inner.rs", "component.rs", "tests.rs", "both.rs", "plain.rs"]:
                (source / name).write_text("")
            self.assertEqual(wasm_alone(root), {"crates/a/src/glue.rs", "crates/a/src/glue/inner.rs",
                                                "crates/a/src/component.rs"})

    def test_each_crate_tested_in_its_host_holds_a_test_that_is_ignored_unless_asked_for(self):
        # A run with `--run-ignored only` over a crate with no such test
        # would test nothing.
        for crate in wasm.crates():
            if crate["tests"] == "node":
                continue
            for package in crate.get("test-packages", [crate["package"]]):
                tests = [*ROOT.glob(f"crates/{package}/tests/*.rs"),
                         *ROOT.glob(f"bindings/*/tests/*.rs")]
                with self.subTest(package=package):
                    self.assertTrue(any(f'"{package}"' in (test.parents[1] / "Cargo.toml").read_text()
                                        and "#[ignore" in test.read_text() for test in tests),
                                    f"{package} holds no ignored test")

    def test_the_postgres_mutants_sh_starts_is_the_spin_job_s(self):
        adapters = (ROOT / ".github/workflows/adapters.yml").read_text()
        job = adapters[adapters.index("\n  spin:\n"):]
        job = job[:job.index("\n\n  # ")]
        self.assertEqual(IMAGE.findall((HERE / "mutants.sh").read_text()), IMAGE.findall(job))
        self.assertEqual(len(IMAGE.findall(job)), 1)


# The attribute that has cargo-mutants pass over a function.
SKIPPED = re.compile(r"\bmutants::skip\b")


def skips(root: pathlib.Path) -> list[str]:
    """Every place a mutant of the Rust sources is passed over: a pattern
    of a cargo-mutants config, or the attribute, each as where it is."""
    found = []
    configs = [*root.glob(".cargo/mutants*.toml"), *root.glob("*/*/.cargo/mutants*.toml")]
    for config in sorted(configs):
        for pattern in tomllib.loads(config.read_text()).get("exclude_re", []):
            found.append(f"{config.relative_to(root).as_posix()}: {pattern}")
    for top in ("crates", "bindings", "standalone"):
        for source in sorted((root / top).glob("**/src/**/*.rs")):
            for number, line in enumerate(source.read_text().splitlines(), 1):
                if SKIPPED.search(line):
                    found.append(f"{source.relative_to(root).as_posix()}:{number}: {line.strip()}")
    return found


class NoMutantIsPassedOver(unittest.TestCase):
    """As packages/ts/tools/mutants.test.ts holds of TypeScript: a mutant
    no test can kill is written out of the code, and none is skipped."""

    def test_no_config_and_no_source_passes_a_mutant_over(self):
        self.assertEqual(skips(ROOT), [])

    def test_a_pattern_and_the_attribute_are_found(self):
        with tempfile.TemporaryDirectory() as held:
            root = pathlib.Path(held)
            (root / ".cargo").mkdir()
            (root / ".cargo/mutants.toml").write_text("exclude_re = ['replace \\| with \\^']\n")
            (root / "bindings/c/.cargo").mkdir(parents=True)
            (root / "bindings/c/.cargo/mutants.toml").write_text("test_tool = 'nextest'\n")
            (root / "crates/a/src").mkdir(parents=True)
            (root / "crates/a/src/lib.rs").write_text("fn a() {}\n#[mutants::skip]\nfn b() {}\n")
            (root / "crates/a/tests").mkdir()
            (root / "crates/a/tests/t.rs").write_text("// mutants::skip is named here alone\n")
            self.assertEqual(skips(root), [
                ".cargo/mutants.toml: replace \\| with \\^",
                "crates/a/src/lib.rs:2: #[mutants::skip]",
            ])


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
        self.assertEqual(self.read(crate.replace("crates/a", "bindings/b"))[0]["files"], ["bindings/b/src/x.rs"])
        self.assertEqual(self.read(crate + 'test-packages = ["b", "c"]\n')[0]["test-packages"], ["b", "c"])
        said = 'unmutated = [{ why = "b", functions = ["crates/a/src/x.rs:f"] }]\n'
        self.assertEqual(self.read(crate + said)[0]["unmutated"][0]["why"], "b")
        for tests in sorted(wasm.TESTS):
            with self.subTest(tests=tests):
                self.assertEqual(self.read(crate.replace('"node"', f'"{tests}"'))[0]["tests"], tests)
        for text in ["", "crate = 1\n", crate.replace('"node"', '"browser"'),
                     crate.replace("crates/a/src/x.rs", "crates/a/x.rs"),
                     crate.replace("crates/a/src/x.rs", "crates/a/src/../../b/x.rs"),
                     crate + "test-packages = []\n", crate + 'test-packages = ["A b"]\n',
                     crate + 'test-packages = "b"\n',
                     crate.replace("x.rs", "x.txt"), crate.replace('["crates/a/src/x.rs"]', "[]"),
                     crate + 'unmutated = ["crates/a/src/x.rs:f"]\n',
                     crate + 'unmutated = [{ why = " ", functions = ["crates/a/src/x.rs:f"] }]\n',
                     crate + 'unmutated = [{ why = "b", functions = ["crates/a/src/y.rs:f"] }]\n',
                     crate + 'unmutated = [{ why = "b", functions = [] }]\n',
                     crate + 'unmutated = [{ functions = ["crates/a/src/x.rs:f"] }]\n',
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
                         [f"{crate['package']} {crate['tests']} {','.join(crate.get('test-packages', []))}"
                          for crate in crates])
        for tests in sorted(wasm.TESTS):
            with self.subTest(tests=tests):
                self.assertEqual(said("tested", tests).stdout.split(), wasm.tested(tests, crates))
                self.assertEqual(said("job", tests).stdout, f"{wasm.JOBS[tests]}\n")
        for argv in [("nothing",), ("tested", "browser"), ("job", "browser"), ("tested",)]:
            self.assertEqual(said(*argv).returncode, 2)

    def test_the_crates_whose_tests_test_a_kind_are_its_own_and_those_it_names(self):
        listed = [{"package": "b", "tests": "spin"}, {"package": "c", "tests": "spin", "test-packages": ["b", "a"]},
                  {"package": "d", "tests": "node"}]
        self.assertEqual(wasm.tested("spin", listed), ["a", "b"])
        self.assertEqual(wasm.tested("node", listed), ["d"])
        self.assertEqual(wasm.tested("deno", listed), [])


class EachFunctionHasAMutant(unittest.TestCase):
    """What no coverage measures is held by its mutants, so a function with
    none is named."""

    SOURCE = """use a::b;

// fn said() { in a comment }
trait Kept {
    fn declared(&self) -> [u8; 2];
    fn kept(&self) {}
}

const TEXT: &str = "fn quoted() { \\" }";
const RAW: &str = r#"fn raw() { " }"#;

pub async fn sent<'a>(of: &'a str, by: [u8; 2]) -> char
where
    Self: Sized,
{
    fn inner(one: u8) -> u8 {
        one + 1
    }
    '{'
}

fn last() { sent("}", [0; 2]) }
"""
    FILE = "crates/a/src/x.rs"

    def wrong(self, *mutants: str, **crate) -> list[str]:
        with tempfile.TemporaryDirectory() as directory:
            file = pathlib.Path(directory) / self.FILE
            file.parent.mkdir(parents=True)
            file.write_text(self.SOURCE)
            listed = [{"package": "a", "tests": "node", "files": [self.FILE], **crate}]
            return wasm.unmutated(listed, "".join(f"{mutant}\n" for mutant in mutants), pathlib.Path(directory))

    def test_a_function_is_found_with_its_body_and_none_in_a_comment_or_a_text(self):
        self.assertEqual(wasm.functions(self.SOURCE), [("sent", 12, 20), ("inner", 16, 18), ("last", 22, 22)])

    def test_every_listed_file_is_read_to_its_end(self):
        for crate in wasm.crates():
            for file in crate["files"]:
                with self.subTest(file=file):
                    code = wasm.code((ROOT / file).read_text())
                    self.assertEqual(code.count("{"), code.count("}"))

    def test_a_function_with_no_mutant_is_named(self):
        sent, inner, last = (f"{self.FILE}:{line}:5: replace it" for line in (15, 17, 22))
        self.assertEqual(self.wrong(sent, inner, last), [])
        self.assertEqual(self.wrong(sent, inner), [
            f"{self.FILE}:22: last has no mutant, so nothing shows that a test runs it"])
        # One in a function within another is the inner one's alone.
        self.assertEqual(self.wrong(inner, last), [
            f"{self.FILE}:12: sent has no mutant, so nothing shows that a test runs it"])
        self.assertEqual(len(self.wrong("crates/a/src/y.rs:22:1: replace last with ()")), 3)

    def test_a_function_named_with_what_runs_it_is_known_and_a_name_for_nothing_is_not(self):
        sent, inner, last = (f"{self.FILE}:{line}:5: replace it" for line in (15, 17, 22))
        why = [{"why": "every vector calls it", "functions": [f"{self.FILE}:last"]}]
        self.assertEqual(self.wrong(sent, inner, unmutated=why), [])
        said = [f"a says why {self.FILE}:last has no mutant, and it has one or is not there"]
        self.assertEqual(self.wrong(sent, inner, last, unmutated=why), said)
        gone = [{"why": "every vector calls it", "functions": [f"{self.FILE}:gone"]}]
        self.assertEqual(len(self.wrong(sent, inner, last, unmutated=gone)), 1)

    def test_a_method_new_is_passed_over_where_its_file_has_a_mutant(self):
        sent, inner = (f"{self.FILE}:{line}:5: replace it" for line in (15, 17))
        with unittest.mock.patch.object(self, "SOURCE", self.SOURCE.replace("fn last", "fn new")):
            self.assertEqual(self.wrong(sent, inner), [])
            self.assertEqual(len(self.wrong("crates/a/src/y.rs:1:1: replace it")), 3)

    def test_a_listing_of_nothing_is_no_answer(self):
        self.assertEqual(len(self.wrong()), 1)
        with unittest.mock.patch.object(wasm, "mutated", return_value=""), contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(wasm.main(["unmutated"]), 1)
        self.assertTrue(said.getvalue().startswith("::error::no mutant was listed"))

    def test_every_mutant_is_asked_of_mutants_sh_whatever_changed(self):
        with tempfile.TemporaryDirectory() as directory:
            script = pathlib.Path(directory) / "mutants.sh"
            script.write_text('#!/bin/sh\necho "$EVENT $*"\nexit "${FAILS:-0}"\n')
            script.chmod(0o755)
            with unittest.mock.patch.object(wasm, "HERE", pathlib.Path(directory)):
                self.assertEqual(wasm.mutated(), "everything --wasm --list\n")
                with unittest.mock.patch.dict(os.environ, FAILS="3"), self.assertRaises(wasm.Unreadable):
                    wasm.mutated()

    def test_the_scripts_job_asks_it_of_every_mutant(self):
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        job = workflow.split("\n  scripts:\n", 1)[1].split("\n\n", 1)[0]
        self.assertIn("        run: python3 .github/scripts/mutants-wasm.py unmutated", job)


class Fakes(unittest.TestCase):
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
printf 'runner=%s miniflare=%s postgres=%s pooling=%s\\n' "${{CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER:-}}" \
  "${{LUNARLIGHT_MINIFLARE:-}}" "${{LUNARLIGHT_TEST_POSTGRES:-}}" "${{SPIN_WASMTIME_POOLING:-}}" >> "$LOG"
case " $* " in
  *" --list "*) [ -z "$TAKEN" ] || echo "$TAKEN" ;;
  *" --workspace "*) exit "${{HOST_EXIT:-0}}" ;;
esac""")
        self.tool("wasm-bindgen", "echo 'wasm-bindgen 0.2.1'")
        self.tool("wasm-bindgen-test-runner", "echo 'wasm-bindgen-test-runner 0.2.1'")
        for runtime in ["node", "deno", "bun"]:
            self.tool(runtime, "exit 0")

    def tool(self, name: str, body: str):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def run_mutants(self, *argv: str, **variables: str) -> tuple[subprocess.CompletedProcess, list[tuple]]:
        environment = {**{key: value for key, value in os.environ.items()
                          if key not in {"MUTANTS_SELECTED", "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER",
                                         "LUNARLIGHT_TEST_POSTGRES", "SPIN_WASMTIME_POOLING"}},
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


class MutantsSh(Fakes):
    """mutants.sh over a list of a crate tested in Node and one inside
    workerd."""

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

    def test_a_run_whose_baseline_fails_is_named_and_the_ledger_reads_every_other_run(self):
        # A cargo-mutants that writes each run's outcome where it is told
        # to, and whose run of b-worker fails its unmutated tree, as
        # cargo-mutants answers that: 4, and no outcome.
        self.tool("cargo", """out=mutants.out; package=workspace; before=
for argument in "$@"; do
  [ "$before" = --output ] && out="$argument/mutants.out"
  [ "$before" = --package ] && package="$argument"
  before="$argument"
done
case " $* " in
  *" --list "*) echo "$package:1:1: replace f with ()" ;;
  *) [ "$package" = b-worker ] && exit 4
     mkdir -p "$out"; echo "$package:1:1: replace f with ()" > "$out/caught.txt" ;;
esac""")
        run, _ = self.run_mutants("--in-place")
        self.assertEqual(run.returncode, 4)
        self.assertIn("the unmutated tree of b-worker, tested by workerd, fails its tests", run.stderr)
        self.assertIn("mutants.out/b-worker/mutants.out/log/baseline.log", run.stderr)
        results = self.root / "mutants.out"
        self.assertEqual((results / "b-worker/mutants.out/baseline-failed.txt").read_text(),
                         "b-worker:1:1: replace f with ()\n")
        why = ("the unmutated tree of b-worker, tested by workerd, fails its tests, "
               "and the job `adapters / workerd` tells which")
        self.assertEqual((results / "b-worker/mutants.out/baseline-said.txt").read_text(),
                         f"{why}\tb-worker:1:1: replace f with ()\n")
        selection = self.root / "selection"
        selection.mkdir()
        (selection / "selected.txt").write_text(
            "".join(f"{package}:1:1: replace f with ()\n" for package in ["workspace", "a-js", "b-worker"]))
        ledger = __import__("kit-ledger")
        told = (results / "b-worker/mutants.out/baseline-said.txt").read_text().splitlines()
        with unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as said:
            self.assertEqual(ledger.settle(selection, results, self.root / "backlog.txt", told), 1)
        self.assertIn(f"::error::{why}: 1 of its mutants is left untested", said.getvalue())
        self.assertIn("2 of 3 mutants taken were proven", said.getvalue())
        self.assertIn("1 baseline failed, 0 timed out, 0 not reported", said.getvalue())

    def test_the_host_s_run_whose_baseline_fails_writes_what_it_took(self):
        self.tool("cargo", """case " $* " in
  *" --list "*) case " $* " in *" --workspace "*) echo "workspace:1:1: replace f with ()" ;; esac ;;
  *" --workspace "*) exit 4 ;;
esac""")
        run, _ = self.run_mutants("--in-place")
        self.assertEqual(run.returncode, 4)
        self.assertIn("the unmutated tree of the host's run fails its tests", run.stderr)
        self.assertEqual((self.root / "mutants.out/baseline-failed.txt").read_text(),
                         "workspace:1:1: replace f with ()\n")
        self.assertIn("the job `rust / test` tells which", (self.root / "mutants.out/baseline-said.txt").read_text())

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


class MutantsShHosts(Fakes):
    """mutants.sh over a list of a crate of each host, with fakes of each
    host's tools that write down how they were called."""

    HOSTS = ["deno", "wasmtime", "spin", "vectors"]
    TAKEN = "crates/x/src/x.rs:1:1: replace f with ()"

    def setUp(self):
        super().setUp()
        (self.root / ".cargo/mutants-wasm.toml").write_text(
            "".join(f'[[crate]]\npackage = "c-{host}"\ntests = "{host}"\nfiles = ["crates/c-{host}/src/x.rs"]\n'
                    for host in self.HOSTS)
            + '[[crate]]\npackage = "d-js"\ntests = "workerd"\ntest-packages = ["e", "f"]\n'
              'files = ["crates/d-js/src/x.rs"]\n')
        self.tools = self.root / "tools.log"
        for tool in ["deno", "wasmtime", "wac", "pnpm", "wasm-opt", "docker"]:
            self.tool(tool, f'echo "{tool} $*" >> "{self.tools}"\n' + {
                "docker": 'case "$1" in run) echo server ;; port) echo 127.0.0.1:54321 ;; esac'}.get(tool, ""))
        self.tool("spin", f'echo "spin $*" >> "{self.tools}"\n'
                          '[ "$1 $2" = "plugins list" ] && echo "trigger-cron 0.3.0 [installed]"\nexit 0')
        (self.root / "packages/ts/node_modules").mkdir(parents=True)

    def said(self) -> list[str]:
        return self.tools.read_text().splitlines() if self.tools.exists() else []

    def test_each_host_s_crate_runs_its_ignored_tests_alone(self):
        run, calls = self.run_mutants("--wasm", "--list")
        self.assertEqual(run.returncode, 0, run.stderr)
        for argv, _ in calls:
            with self.subTest(package=argv[argv.index("--package") + 1]):
                self.assertEqual(argv[argv.index("--cargo-test-arg=--run-ignored") + 1], "--cargo-test-arg=only")
                self.assertNotIn("--test-tool", argv)
        tested = calls[-1][0]
        self.assertEqual([flag for flag in tested if flag.startswith("--cargo-arg=--package=")],
                         ["--cargo-arg=--package=e", "--cargo-arg=--package=f"])
        self.assertTrue(all(not flag.startswith("--cargo-arg=--package=") for argv, _ in calls[:-1] for flag in argv))

    def test_a_crate_s_test_packages_are_named_to_cargo_for_its_baseline_too(self):
        # cargo-mutants 27 runs the unmutated tree's tests in the mutated
        # crate alone, whatever `--test-package` names: a crate of glue with
        # no ignored test of its own failed that baseline with no test to
        # run, and none of its mutants was tested. Its listing and its run
        # each name the crates to cargo, which every build and test takes.
        run, calls = self.run_mutants("--wasm", "d-js", "--in-place", TAKEN=self.TAKEN)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(len(calls), 2)
        for argv, _ in calls:
            with self.subTest(argv=argv):
                self.assertNotIn("--test-package", argv)
                self.assertNotIn("--test-workspace", argv)
                self.assertEqual([flag for flag in argv if flag.startswith("--cargo-arg=")],
                                 ["--cargo-arg=--package=e", "--cargo-arg=--package=f"])
                self.assertEqual(argv[argv.index("--package") + 1], "d-js")

    def test_a_host_s_tools_are_installed_only_where_a_mutant_is_taken(self):
        run, _ = self.run_mutants("--wasm", "--in-place")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.said(), [])

    def test_a_spin_crate_is_tested_over_the_postgres_it_is_given(self):
        run, calls = self.run_mutants("--wasm", "c-spin", "--in-place", TAKEN=self.TAKEN,
                                      LUNARLIGHT_TEST_POSTGRES="postgres://given")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("postgres=postgres://given", calls[-1][1])
        self.assertEqual(self.said(), ["spin plugins list --installed"])

    def test_a_spin_crate_s_spin_starts_with_no_pool_that_outgrows_the_bound(self):
        run, calls = self.run_mutants("--wasm", "--in-place", TAKEN=self.TAKEN,
                                      LUNARLIGHT_TEST_POSTGRES="postgres://given")
        self.assertEqual(run.returncode, 0, run.stderr)
        pooling = {argv[argv.index("--package") + 1]: after.split("pooling=")[1]
                   for argv, after in calls if "--list" not in argv}
        self.assertEqual(pooling["c-deno"], "")
        self.assertEqual(pooling["c-spin"], "0")

    def test_a_spin_crate_starts_a_postgres_of_its_own_and_stops_it(self):
        run, calls = self.run_mutants("--wasm", "c-spin", "--in-place", TAKEN=self.TAKEN)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("postgres=postgres://postgres@localhost:54321/postgres?sslmode=disable", calls[-1][1])
        docker = [line for line in self.said() if line.startswith("docker ")]
        self.assertRegex(docker[0], r"^docker run .*--publish 127\.0\.0\.1::5432 postgres:.*@sha256:")
        self.assertEqual(docker[-1], "docker stop server")

    def test_a_spin_crate_with_no_postgres_and_no_docker_fails_saying_so(self):
        (self.bin / "docker").unlink()
        for tool in ["bash", "python3", "dirname", "sed", "tr", "awk", "mkdir", "env", "grep"]:
            (self.bin / tool).symlink_to(shutil.which(tool))
        run, _ = self.run_mutants("--wasm", "c-spin", TAKEN=self.TAKEN, PATH=str(self.bin))
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("set LUNARLIGHT_TEST_POSTGRES, or have docker", run.stderr)

    def test_a_missing_tool_is_installed_as_it_is_pinned(self):
        # A PATH of the fakes and the tools the scripts need, and no wasmtime.
        (self.bin / "wasmtime").unlink()
        for tool in ["bash", "python3", "dirname", "sed", "tr", "awk", "mkdir", "env", "grep"]:
            (self.bin / tool).symlink_to(shutil.which(tool))
        installer = self.root / ".github/scripts/install-tool.sh"
        installer.write_text(f'#!/bin/sh\necho "install-tool.sh $*" >> "{self.tools}"\n')
        installer.chmod(0o755)
        run, _ = self.run_mutants("--wasm", "c-wasmtime", "--in-place", TAKEN=self.TAKEN, PATH=str(self.bin))
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.said(), ["install-tool.sh wasmtime"])

    def test_the_vectors_crate_installs_the_packages_where_they_are_missing(self):
        (self.root / "packages/ts/node_modules").rmdir()
        run, _ = self.run_mutants("--wasm", "c-vectors", "--in-place", TAKEN=self.TAKEN)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.said(), ["pnpm --dir packages/ts install --frozen-lockfile"])


if __name__ == "__main__":
    unittest.main()
