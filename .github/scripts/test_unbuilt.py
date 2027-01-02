"""The run of the tests past a crate whose own do not build (unbuilt.py), and
the run that only compiles (compile.sh), over a cargo that says what it is
asked: python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
CI = (HERE.parents[1] / ".github/workflows/ci.yml").read_text()
# It writes down what it is asked, answers the packages and what was built of
# them as the files beside it hold them, and ends a run of nextest that names
# the whole workspace, or the crate of ONLY, by NEXTEST.
CARGO = """#!/usr/bin/env bash
echo "${PWD##*/}: $*" >> "$TOP/ran"
case "$1" in
  metadata) cat "$TOP/metadata" ;;
  build) cat "$TOP/built"; exit 101 ;;
  nextest) if [[ " $* " == *" ${ONLY:---workspace} "* ]]; then exit "$NEXTEST"; fi ;;
  check) if [[ "$PWD/" == *"/${FAILS:-none}/"* ]]; then exit 101; fi ;;
esac
"""


def target(kind: str, name: str, *, test: bool = True) -> dict:
    return {"kind": [kind], "name": name, "test": test}


def artifact(package: str, of: dict, *, test: bool) -> str:
    return json.dumps({"reason": "compiler-artifact", "package_id": package, "target": of, "profile": {"test": test}})


class Scripts(unittest.TestCase):
    def setUp(self):
        self.top = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        (self.top / "bin").mkdir()
        for name, text in {"cargo": CARGO, "php-config": "#!/bin/sh\n"}.items():
            (self.top / "bin" / name).write_text(text)
            (self.top / "bin" / name).chmod(0o755)

    def run_script(self, *command: str, **env: str) -> tuple[subprocess.CompletedProcess, list[str]]:
        (self.top / "ran").write_text("")
        run = subprocess.run(command, cwd=self.top, capture_output=True, text=True, check=False,
                             env={**os.environ, "TOP": str(self.top), "DYLD_FALLBACK_LIBRARY_PATH": "/none",
                                  "PATH": f"{self.top}/bin:{os.environ['PATH']}", **env})
        return run, [line.split(": ", 1)[1] for line in (self.top / "ran").read_text().splitlines()]


class Unbuilt(Scripts):
    ASKED = ["nextest", "run", "--workspace", "--all-features", "--locked", "--profile", "ci"]
    # What each crate has, and what was not built of it: nothing of `good`
    # and of one with no test at all; of the others the library's tests, one
    # of two files of them, the program itself, and an example.
    PACKAGES = {"good": [target("lib", "good"), target("bench", "speed", test=False), target("bin", "tool"),
                         target("custom-build", "build-script-build", test=False), target("test", "vectors"),
                         target("example", "shown", test=False)],
                "bare": [target("proc-macro", "bare", test=False)],
                "lib": [target("lib", "lib")],
                "file": [target("lib", "file"), target("test", "one"), target("test", "two")],
                "program": [target("bin", "program")],
                "example": [target("example", "page", test=False)]}
    MISSING = {("lib", "lib", True), ("file", "two", True), ("program", "program", False), ("example", "page", False)}

    def setUp(self):
        super().setUp()
        (self.top / "metadata").write_text(json.dumps({"packages": [
            {"name": name, "id": f"path+{name}", "targets": targets} for name, targets in self.PACKAGES.items()]}))
        said = ["warning of a build script", json.dumps({"reason": "build-finished", "success": False})]
        for name, targets in self.PACKAGES.items():
            for each in targets:
                made = {"bench": [], "example": [False], "bin": [True, False]}.get(each["kind"][0], [each["test"]])
                said += [artifact(f"path+{name}", each, test=test) for test in made
                         if (name, each["name"], test) not in self.MISSING]
        (self.top / "built").write_text("\n".join(said))

    def asked(self, *command: str, **env: str) -> tuple[subprocess.CompletedProcess, list[str]]:
        return self.run_script(str(HERE / "unbuilt.py"), "cargo", *command, **env)

    def test_a_run_that_builds_is_the_command_and_nothing_else(self):
        for ends in ("0", "100", "4"):
            with self.subTest(ends=ends):
                run, ran = self.asked(*self.ASKED, NEXTEST=ends)
                self.assertEqual((run.returncode, ran, run.stdout), (int(ends), [" ".join(self.ASKED)], ""))

    def test_the_crates_whose_tests_build_are_tested_and_the_run_ends_red(self):
        run, ran = self.asked(*self.ASKED, NEXTEST="101")
        self.assertEqual(run.returncode, 101)
        self.assertEqual(len(ran), 4)
        self.assertEqual(ran[2], "build -p bare -p example -p file -p good -p lib -p program --all-features --locked "
                                 "--bins --tests --examples --keep-going --message-format=json-render-diagnostics")
        self.assertEqual(ran[3], "nextest run --all-features --locked --profile ci -p bare -p good")
        self.assertIn("::error::the tests of these do not build, and none of theirs ran: example file lib program\n",
                      run.stdout)

    def test_the_crates_a_change_reaches_are_the_ones_built_and_tested(self):
        named = ["nextest", "run", "-p", "good", "-p", "lib", "--all-features"]
        run, ran = self.asked(*named, NEXTEST="101", ONLY="lib")
        self.assertEqual((run.returncode, ran[3]), (101, "nextest run --all-features -p good"))
        self.assertTrue(ran[2].startswith("build -p good -p lib --all-features "), ran[2])
        # Where no crate's do, no test is asked for, which would ask all.
        run, ran = self.asked("nextest", "run", "-p", "lib", "--all-features", NEXTEST="101", ONLY="lib")
        self.assertEqual((run.returncode, len(ran)), (101, 3))

    def test_ci_runs_the_workspace_s_tests_so(self):
        self.assertIn("        .github/scripts/over.sh .github/scripts/unbuilt.py cargo nextest run --workspace "
                      "--all-features --locked --profile ci\n", CI)


class Compile(Scripts):
    WORKSPACES = [".", "bindings/php", "bindings/python", "fuzz", "standalone/one"]

    def test_every_workspace_is_checked_past_one_that_does_not_compile(self):
        for name in self.WORKSPACES:
            (self.top / name).mkdir(parents=True, exist_ok=True)
            (self.top / name / "Cargo.lock").write_text("")
        (self.top / ".github/scripts").mkdir(parents=True)
        for name in ("compile.sh", "steps.sh"):
            shutil.copy2(HERE / name, self.top / ".github/scripts" / name)
        shutil.copy2(HERE.parents[1] / "bindings/php/toolchain.sh", self.top / "bindings/php/toolchain.sh")
        asked = f"check --workspace --all-targets --all-features --locked --keep-going --target-dir {self.top}/target"
        script = str(self.top / ".github/scripts/compile.sh")
        run, ran = self.run_script(script)
        self.assertEqual((run.returncode, ran, run.stderr), (0, [asked] * 5, ""))
        for fails in ("bindings/php", "standalone/one"):
            with self.subTest(fails=fails):
                run, ran = self.run_script(script, FAILS=fails)
                self.assertEqual((run.returncode, ran), (1, [asked] * 5))
                self.assertEqual(run.stderr, f"compile: these failed:\n  {fails}\n")

    def test_a_run_by_hand_of_it_is_that_job_and_the_report_alone(self):
        text = CI.split("\njobs:\n", 1)[1]
        runs = set()
        for name, body in re.findall(r"(?m)^  ([\w-]+):\n((?:    .*\n|\n)*)", text):
            asked = re.search(r"(?m)^    if: \$\{\{ (.*) \}\}$", body)
            needs = re.search(r"(?m)^    needs: \[?([^\]\n]*)", body)
            held = bool(asked) and "inputs.jobs != 'compile' || github.ref == 'refs/heads/main'" in asked.group(1)
            waits = bool(needs) and not set(needs.group(1).split(", ")) <= runs
            if (asked and asked.group(1) == "always()") or not (held or waits):
                runs.add(name)
        self.assertEqual(runs, {"compile", "report"})
        # The release train reads a run of main by hand as it does a night.
        self.assertIn("  compile:\n    if: ${{ inputs.jobs == 'compile' && github.ref != 'refs/heads/main' }}\n", CI)


if __name__ == "__main__":
    unittest.main()
