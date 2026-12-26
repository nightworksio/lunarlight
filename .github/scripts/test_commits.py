"""The commits commits.sh builds, and the workspaces it builds each in, over a history made for the test:
python3 -m unittest discover .github/scripts"""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = pathlib.Path(__file__).resolve().parent
# The history is the test's own, so the person running it is not asked for
# what their git configuration asks of a commit.
ISOLATED = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


class Chosen(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.root / ".github/scripts").mkdir(parents=True)
        for script in ["commits.sh", "workspaces.py"]:
            shutil.copy(SCRIPTS / script, self.root / ".github/scripts" / script)
        self.git("init", "-q")
        self.commit({"README.md": "a"}, "base")

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True,
                              check=True, env=ISOLATED).stdout.strip()

    def commit(self, files: dict[str, str], message: str) -> str:
        for name, text in files.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text)
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", message)
        return self.git("rev-parse", "HEAD")

    def listed(self, base: str) -> list[tuple[str, str]]:
        """Each commit after `base` with a workspace it is built in."""
        run = subprocess.run(["bash", str(self.root / ".github/scripts/commits.sh"), "--list", base],
                             cwd=self.root, capture_output=True, text=True, check=True, env=ISOLATED)
        return [tuple(line.split(" ", 1)) for line in run.stdout.splitlines()]

    def test_the_commits_that_change_what_the_workspace_builds_from_are_checked_in_order(self):
        base = self.git("rev-parse", "HEAD")
        crate = self.commit({"crates/lunarlight-a/src/lib.rs": "x"}, "a crate")
        self.commit({"README.md": "b", "packages/ts/a.ts": "x"}, "the docs")
        lock = self.commit({"Cargo.lock": "x"}, "a lockfile")
        toolchain = self.commit({"rust-toolchain.toml": "x", ".cargo/config.toml": "x"}, "the toolchain")
        self.assertEqual(self.listed(base), [(crate, "."), (lock, "."), (toolchain, ".")])

    def test_a_range_that_builds_nothing_lists_nothing(self):
        base = self.git("rev-parse", "HEAD")
        self.commit({"docs.md": "x"}, "the docs")
        self.assertEqual(self.listed(base), [])
        self.assertEqual(self.listed(self.git("rev-parse", "HEAD")), [])

    def test_what_is_no_commit_is_refused(self):
        head = self.git("rev-parse", "HEAD")
        for named in ["--all", "HEAD", head[:12], f"{head}\n-n1"]:
            run = subprocess.run([sys.executable, str(self.root / ".github/scripts/workspaces.py")], input=named,
                                 cwd=self.root, capture_output=True, text=True, env=ISOLATED)
            self.assertEqual((run.returncode, run.stdout), (2, ""), named)
        run = subprocess.run(["bash", str(self.root / ".github/scripts/commits.sh"), "--list", "--all"],
                             cwd=self.root, capture_output=True, text=True, env=ISOLATED)
        self.assertEqual((run.returncode != 0, run.stdout), (True, ""))


def package(name: str, more: str = "") -> str:
    return f'[package]\nname = "{name}"\n{more}'


# A repository of the shape of this one: the bridge and the C ABI in the root
# workspace, and beside it workspaces of their own.
REPOSITORY = {
    "Cargo.toml": """[workspace]
members = ["crates/*", "bindings/*"]
exclude = ["bindings/php", "bindings/python"]
[workspace.dependencies]
bridge = { path = "bindings/bridge" }
engine = { path = "crates/engine" }
""",
    "Cargo.lock": "",
    "crates/engine/Cargo.toml": package("engine"),
    "crates/engine/src/lib.rs": "",
    "crates/engine/src/reference.rs": "",
    "bindings/bridge/Cargo.toml": package("bridge", "[dependencies]\nengine.workspace = true\n"),
    "bindings/bridge/src/lib.rs": "",
    "bindings/bridge/tests/runner.rs": "",
    "bindings/c/Cargo.toml": package("c", "[dependencies]\nbridge.workspace = true\n"),
    "bindings/c/tests/main.rs": '#[path = "../../bridge/tests/runner.rs"]\nmod runner;\n',
    "bindings/python/Cargo.toml": package(
        "python", "[workspace]\n[workspace.dependencies]\nbridge = { path = \"../bridge\" }\n"
                  "[dependencies]\nbridge.workspace = true\n"),
    "bindings/python/Cargo.lock": "",
    "bindings/python/src/lib.rs": "",
    "bindings/php/Cargo.toml": package("php", "[workspace]\n"),
    "bindings/php/Cargo.lock": "",
    "bindings/php/src/lib.rs": "",
    "fuzz/Cargo.toml": package("fuzz", "[dependencies]\nengine = { path = \"../crates/engine\" }\n"),
    "fuzz/Cargo.lock": "",
    "fuzz/targets/a.rs": '#[path = "../../crates/engine/src/reference.rs"]\nmod reference;\n',
    "standalone/rules.rs": "mod deeper;\n",
    "standalone/deeper.rs": "mod still;\n",
    "standalone/deeper/still.rs": 'const TEXT: &str = include_str!(\n    "../../texts/a.txt"\n);\n',
    "texts/a.txt": "",
    "texts/b.txt": "",
}
for one in ("one", "two"):
    REPOSITORY |= {
        f"standalone/{one}/Cargo.toml": package(one, "[workspace]\n"),
        f"standalone/{one}/Cargo.lock": "",
        f"standalone/{one}/tests/rules.rs": '#[path = "../../rules.rs"]\nmod rules;\n',
    }


class Workspaces(unittest.TestCase):
    """The workspaces a commit is built in, by what it touches."""

    def setUp(self):
        Chosen.setUp(self)
        self.commit(REPOSITORY, "the repository")

    git = Chosen.git
    commit = Chosen.commit
    listed = Chosen.listed

    def built(self, *paths: str) -> list[str]:
        """The workspaces of a commit that adds a line to each of `paths`."""
        base = self.git("rev-parse", "HEAD")
        there = [self.root / path for path in paths]
        self.commit({path: f"{file.read_text() if file.exists() else ''}\n" for path, file in zip(paths, there)},
                    "a change")
        return [workspace for _, workspace in self.listed(base)]

    def test_a_commit_of_a_binding_alone_is_built_in_the_workspace_that_owns_it(self):
        self.assertEqual(self.built("bindings/c/tests/main.rs"), ["."])
        self.assertEqual(self.built("bindings/python/src/lib.rs"), ["bindings/python"])
        self.assertEqual(self.built("bindings/python/Cargo.lock"), ["bindings/python"])
        self.assertEqual(self.built("fuzz/targets/a.rs", "standalone/one/tests/rules.rs"),
                         ["fuzz", "standalone/one"])

    def test_a_commit_of_no_source_is_built_nowhere(self):
        self.assertEqual(self.built("README.md", "bindings/bridge/README.md", "bindings/python/a.py",
                                    "texts/b.txt", ".github/a.yml"), [])

    def test_a_package_reached_by_path_is_built_in_both_workspaces_but_for_its_tests(self):
        self.assertEqual(self.built("bindings/bridge/src/lib.rs"), [".", "bindings/python"])
        self.assertEqual(self.built("bindings/bridge/Cargo.toml"), [".", "bindings/python"])
        self.assertEqual(self.built("bindings/bridge/tests/runner.rs"), ["."])

    def test_a_source_two_workspaces_name_is_built_in_both(self):
        both = ["standalone/one", "standalone/two"]
        self.assertEqual(self.built("standalone/rules.rs"), both)
        self.assertEqual(self.built("standalone/deeper/still.rs"), both)
        self.assertEqual(self.built("texts/a.txt"), both)

    def test_a_file_a_commit_deletes_is_built_where_it_was_named(self):
        for gone, namer in [("texts/a.txt", {}), ("standalone/deeper.rs", {"standalone/rules.rs": ""})]:
            with self.subTest(gone=gone):
                base = self.git("rev-parse", "HEAD")
                (self.root / gone).unlink()
                commit = self.commit(namer, "a file gone")
                self.assertEqual(self.listed(base), [(commit, "standalone/one"), (commit, "standalone/two")])

    def test_a_crate_is_built_in_the_root_and_where_its_own_source_is_named(self):
        self.assertEqual(self.built("crates/engine/src/lib.rs"), ["."])
        self.assertEqual(self.built("crates/engine/README.md"), ["."])
        self.assertEqual(self.built("crates/engine/src/reference.rs"), [".", "fuzz"])

    def test_the_toolchain_is_every_workspace_s_and_a_configuration_that_of_what_is_below_it(self):
        everywhere = [".", "bindings/php", "bindings/python", "fuzz", "standalone/one", "standalone/two"]
        base = self.git("rev-parse", "HEAD")
        self.commit({"rust-toolchain.toml": "x"}, "the toolchain")
        self.assertEqual([workspace.split(" ")[0] for _, workspace in self.listed(base)], everywhere)
        self.assertEqual(self.built("standalone/one/.cargo/config.toml"), ["standalone/one"])

    def test_a_manifest_that_is_no_toml_is_built_and_so_fails(self):
        base = self.git("rev-parse", "HEAD")
        broken = self.commit({"bindings/python/Cargo.toml": "[workspace"}, "no manifest")
        self.assertEqual(self.listed(base), [(broken, "bindings/python")])

    def test_a_merge_is_read_against_each_parent(self):
        base = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "-b", "side")
        side = self.commit({"fuzz/targets/a.rs": "x"}, "a side")
        self.git("checkout", "-q", "-")
        main = self.commit({"bindings/c/tests/main.rs": "x"}, "a main")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "merge", "-q", "--no-ff", "-m", "both", "side")
        merge = self.git("rev-parse", "HEAD")
        self.assertCountEqual(self.listed(base), [(side, "fuzz"), (main, "."), (merge, "."), (merge, "fuzz")])

    def test_this_repository_s_shared_sources_are_read_from_it(self):
        """The bridge's vector runners, which the C ABI's compile, and the
        rules every workspace under standalone/ compiles."""
        script = ("import sys, workspaces as w; b = w.Blobs(); t = w.Tree('HEAD', b)\n"
                  "for p in sys.argv[1:]: print(*w.reached([p], t))\n"
                  "b.close()")
        run = subprocess.run([sys.executable, "-c", script, "standalone/rules.rs", "bindings/c/tests/vectors/main.rs",
                              "bindings/python/src/lib.rs"], cwd=SCRIPTS.parents[1], capture_output=True, text=True,
                             check=True, env={**ISOLATED, "PYTHONPATH": str(SCRIPTS)})
        shared, c, python = run.stdout.splitlines()
        self.assertEqual(shared.split(), sorted(f"standalone/{path.parent.name}" for path in
                                                (SCRIPTS.parents[1] / "standalone").glob("*/Cargo.toml")))
        self.assertEqual((c, python), (".", "bindings/python"))


# cargo, answered by the tree it is run in: a commit holding `broken` does
# not build, one holding `interrupted` stops as a cancelled check does, and
# every other builds. Each call writes to CALLS the commit it ran at, and to
# PLACES the workspace it ran in and the target directory it was given.
CARGO = """#!/bin/sh
git rev-parse HEAD >> "$CALLS"
echo "$(git rev-parse --show-prefix) $*" >> "$PLACES"
[ ! -e interrupted ] || exit 130
[ ! -e broken ] || exit 101
"""


class Ledger(unittest.TestCase):
    """What a run hands the next through LEDGER, and that it passes no
    commit that was not built."""

    def setUp(self):
        Chosen.setUp(self)
        self.base = self.git("rev-parse", "HEAD")
        self.outside = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.outside / "bin").mkdir()
        (self.outside / "bin/cargo").write_text(CARGO)
        (self.outside / "bin/cargo").chmod(0o755)
        self.ledger = self.outside / "ledger"

    git = Chosen.git
    commit = Chosen.commit

    def run_commits(self, base: str, **env: str) -> tuple[bool, list[str], str]:
        """Whether the run passed, the commits it built and what it said."""
        calls = self.outside / "calls"
        calls.unlink(missing_ok=True)
        environment = {key: value for key, value in ISOLATED.items() if key != "RUSTFLAGS"}
        environment |= {"PATH": f"{self.outside / 'bin'}{os.pathsep}{os.environ['PATH']}",
                        "CALLS": str(calls), "PLACES": str(self.outside / "places"), "LEDGER": str(self.ledger), **env}
        run = subprocess.run(["bash", str(self.root / ".github/scripts/commits.sh"), base],
                             cwd=self.root, capture_output=True, text=True, env=environment)
        built = calls.read_text().split() if calls.exists() else []
        return run.returncode == 0, built, run.stdout

    def toolchain(self, answer: str) -> None:
        """The extension's toolchain, whose look for a php-config runs `answer`."""
        path = self.root / "bindings/php/toolchain.sh"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(f"needs_php_config() {{ {answer}; }}\nfinds_libclang() {{ true; }}\n")

    def held(self) -> list[str]:
        """The commits the ledger holds as built in the root workspace."""
        return [line.removesuffix(" .") for line in self.ledger.read_text().splitlines()[1:]]

    def test_a_commit_that_built_is_kept_and_one_that_did_not_is_built_and_named_again(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        broken = self.commit({"crates/a.rs": "2", "broken": ""}, "does not build")
        (self.root / "broken").unlink()
        last = self.commit({"crates/a.rs": "3"}, "builds again")
        passed, built, _ = self.run_commits(self.base)
        self.assertFalse(passed)
        self.assertEqual(built, [first, broken, last])
        self.assertEqual(self.held(), [first, last])
        passed, built, said = self.run_commits(self.base)
        self.assertFalse(passed)
        self.assertEqual(built, [broken])
        self.assertIn("does not build", said)
        self.assertIn("2 of the 3 builds passed in an earlier run", said)
        self.assertEqual(self.git("rev-parse", "HEAD"), last)

    def test_a_check_cut_short_is_not_kept(self):
        cut = self.commit({"crates/a.rs": "1", "interrupted": ""}, "cut short")
        passed, built, _ = self.run_commits(self.base)
        self.assertFalse(passed)
        self.assertEqual(self.held(), [])
        self.assertEqual(self.run_commits(self.base)[1], [cut])

    def test_a_range_the_ledger_holds_whole_passes_without_a_build(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        second = self.commit({"Cargo.lock": "1"}, "builds too")
        self.assertEqual(self.run_commits(self.base)[:2], (True, [first, second]))
        self.assertEqual(self.run_commits(self.base)[:2], (True, []))

    def test_a_ledger_of_another_question_is_dropped(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        self.run_commits(self.base)
        self.assertEqual(self.run_commits(self.base, RUSTFLAGS="-D warnings")[1], [first])
        self.assertIn("RUSTFLAGS=-D warnings", self.ledger.read_text().splitlines()[0])
        self.assertEqual(self.run_commits(self.base)[1], [first])

    def test_the_ledger_keeps_the_range_alone(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        second = self.commit({"crates/a.rs": "2"}, "builds too")
        self.run_commits(self.base)
        self.assertEqual(self.held(), [first, second])
        self.assertEqual(self.run_commits(first)[1], [])
        self.assertEqual(self.held(), [second])

    def test_a_ledger_that_is_not_one_holds_nothing(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        self.ledger.write_text(f"{first} .\n{first} .\n")
        self.assertEqual(self.run_commits(self.base)[1], [first])

    def test_without_a_ledger_every_commit_is_built_and_none_is_kept(self):
        first = self.commit({"crates/a.rs": "1"}, "builds")
        self.run_commits(self.base, LEDGER="")
        self.assertEqual(self.run_commits(self.base, LEDGER="")[1], [first])
        self.assertFalse(self.ledger.exists())

    def test_each_workspace_of_a_commit_is_asked_and_kept_by_itself(self):
        self.commit(REPOSITORY, "the repository")
        base = self.git("rev-parse", "HEAD")
        both = self.commit({"bindings/bridge/src/lib.rs": "1", "bindings/python/broken": ""}, "builds in one")
        passed, built, said = self.run_commits(base)
        self.assertFalse(passed)
        self.assertEqual(built, [both, both])
        self.assertIn("builds in one does not build in bindings/python", said)
        self.assertNotIn("does not build in .", said)
        self.assertEqual(self.ledger.read_text().splitlines()[1:], [f"{both} ."])
        places = (self.outside / "places").read_text().splitlines()
        self.assertEqual([place.split(" ")[0] for place in places], ["", "bindings/python/"])
        target = f"--target-dir {self.root}/target"
        for place in places:
            self.assertTrue(place.endswith(f"--all-targets --all-features --locked {target}"), place)
        self.assertEqual(self.run_commits(base)[1], [both])

    def test_the_php_extension_is_built_where_there_is_a_php_config(self):
        self.commit(REPOSITORY, "the repository")
        base = self.git("rev-parse", "HEAD")
        extension = self.commit({"bindings/php/src/lib.rs": "1"}, "the extension")
        self.toolchain("exit 1")
        self.assertEqual(self.run_commits(base)[:2], (False, []))
        self.assertFalse(self.ledger.exists())
        self.toolchain("true")
        self.assertEqual(self.run_commits(base)[:2], (True, [extension]))
        self.assertEqual((self.outside / "places").read_text().split(" ")[0], "bindings/php/")

    def test_a_range_that_reaches_no_extension_asks_for_no_php(self):
        self.commit(REPOSITORY, "the repository")
        base = self.git("rev-parse", "HEAD")
        fuzz = self.commit({"fuzz/src/lib.rs": "1"}, "a fuzz target")
        self.toolchain("exit 1")
        self.assertEqual(self.run_commits(base)[:2], (True, [fuzz]))


if __name__ == "__main__":
    unittest.main()
