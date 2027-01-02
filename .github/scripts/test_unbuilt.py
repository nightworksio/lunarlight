"""The run that only compiles (compile.sh), over a cargo that says what it is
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
