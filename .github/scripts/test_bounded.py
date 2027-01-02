"""bounded.sh's bound of memory on each test, and the mutants commands that run
under it: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RUNNER = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER"


class Bounded(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)
        # A PATH of the tools bounded.sh and the tests' commands need, and no
        # other, so a test says whether prlimit is on it.
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for tool in ["bash", "sed", "tr", "env", "dirname"]:
            (self.bin / tool).symlink_to(shutil.which(tool))
        self.tool("rustc", "printf 'rustc 1.0.0\\nhost: x86_64-unknown-linux-gnu\\n'")

    def tool(self, name: str, body: str):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def run_bounded(self, *command: str, script: str = "bounded.sh",
                    **variables: str) -> subprocess.CompletedProcess:
        environment = {"PATH": str(self.bin), "HOME": str(self.root), **variables}
        return subprocess.run([str(self.bin / "bash"), str(HERE / script), *command], capture_output=True,
                              text=True, check=False, cwd=self.root, env=environment)

    def runner(self, run: subprocess.CompletedProcess) -> str | None:
        self.assertEqual(run.returncode, 0, run.stderr)
        found = [line.split("=", 1)[1] for line in run.stdout.splitlines() if line.startswith(f"{RUNNER}=")]
        return found[0] if found else None

    def test_prlimit_is_the_runner_of_the_host_s_target_with_2_gib_of_data(self):
        self.tool("prlimit", "exit 0")
        run = self.run_bounded("env")
        self.assertEqual(self.runner(run), "prlimit --data=2147483648 --")
        self.assertEqual(run.stderr, "")

    def test_mutants_memory_sets_another_bound(self):
        self.tool("prlimit", "exit 0")
        self.assertEqual(self.runner(self.run_bounded("env", MUTANTS_MEMORY="unlimited")),
                         "prlimit --data=unlimited --")

    def test_the_command_runs_with_its_arguments(self):
        run = self.run_bounded("bash", "-c", 'echo "$1 $2"', "_", "a b", "c")
        self.assertEqual((run.returncode, run.stdout), (0, "a b c\n"))

    def test_without_prlimit_it_runs_unbounded_and_says_so(self):
        run = self.run_bounded("env")
        self.assertIsNone(self.runner(run))
        self.assertIn("prlimit is missing", run.stderr)

    def test_without_a_host_it_runs_unbounded_and_says_so(self):
        self.tool("prlimit", "exit 0")
        self.tool("rustc", "exit 1")
        run = self.run_bounded("env")
        self.assertIsNone(self.runner(run))
        self.assertIn("rustc names no host", run.stderr)

    def test_a_runner_set_already_is_kept(self):
        self.tool("prlimit", "exit 0")
        run = self.run_bounded("env", **{RUNNER: "qemu-x86_64"})
        self.assertEqual(self.runner(run), "qemu-x86_64")
        self.assertIn(f"{RUNNER} is set already", run.stderr)

    def test_with_no_command_it_exits_2(self):
        self.assertEqual(self.run_bounded().returncode, 2)

    def test_kit_mutants_runs_its_command_under_the_bound(self):
        self.tool("prlimit", "exit 0")
        (self.root / "a").write_text("line 1\n")
        (self.root / "selected.txt").write_text("a:1:1: x\n")
        (self.bin / "python3").symlink_to(sys.executable)
        (self.bin / "mktemp").symlink_to(shutil.which("mktemp"))
        (self.bin / "grep").symlink_to(shutil.which("grep"))
        run = self.run_bounded("bash", "-c", f'echo "{RUNNER}=${RUNNER}"', "_", script="kit-mutants.sh",
                               MUTANTS_SELECTED=str(self.root / "selected.txt"), RUNNER_TEMP=str(self.root))
        self.assertEqual(self.runner(run), "prlimit --data=2147483648 --")

    def test_every_mutants_command_runs_under_the_bound(self):
        # The kit's commands go through kit-mutants.sh, and mutants.sh, the
        # gate's and whole.yml's, through that; standalone.sh's, each
        # workspace's under standalone/, calls it itself.
        self.assertIn('exec "${here}/bounded.sh" "$@" ',
                      (HERE / "kit-mutants.sh").read_text())
        text = (HERE / "mutants.sh").read_text()
        self.assertIn('"${here}/kit-mutants.sh" "${host[@]}" ', text)
        self.assertIn('"${here}/kit-mutants.sh" "${run[@]}" ', text)
        for line in text.splitlines():
            if not line.lstrip().startswith("#") and any(
                    command in line for command in ["cargo mutants", '"${host[@]}"', '"${run[@]}"']):
                with self.subTest(line=line):
                    self.assertTrue('"${here}/kit-mutants.sh" ' in line
                                    or line.strip().startswith(("host=(cargo mutants ", "run=(cargo mutants ")))
        self.assertIn("mutants) try mutants env NEXTEST_PROFILE=mutants ../../.github/scripts/bounded.sh cargo mutants ",
                      (HERE / "standalone.sh").read_text())

    @unittest.skipUnless(platform.system() == "Linux" and shutil.which("prlimit"), "prlimit is Linux's")
    def test_a_test_that_allocates_past_the_bound_fails_and_one_within_it_passes(self):
        (self.bin / "prlimit").symlink_to(shutil.which("prlimit"))
        (self.bin / "python3").symlink_to(sys.executable)
        mib = 1 << 20
        command = f'${RUNNER} python3 -c "import sys; bytearray(int(sys.argv[1]))" "$1"'
        within = self.run_bounded("bash", "-c", command, "_", str(64 * mib), MUTANTS_MEMORY=str(256 * mib))
        self.assertEqual(within.returncode, 0, within.stderr)
        past = self.run_bounded("bash", "-c", command, "_", str(1024 * mib), MUTANTS_MEMORY=str(256 * mib))
        self.assertNotEqual(past.returncode, 0)
        self.assertIn("MemoryError", past.stderr)


if __name__ == "__main__":
    unittest.main()
