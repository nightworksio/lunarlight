"""The lines ts-mutants.sh hands Stryker from a diff, and the shards it
plans: python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "ts-mutants.sh"


def ranges(diff: str) -> str:
    return subprocess.run(["bash", str(SCRIPT), "--ranges"], input=diff, capture_output=True, text=True,
                          check=True).stdout


DIFF = """diff --git a/packages/ts/http/src/link.ts b/packages/ts/http/src/link.ts
--- a/packages/ts/http/src/link.ts
+++ b/packages/ts/http/src/link.ts
@@ -10,2 +10,3 @@ class Reader {
+a
@@ -40 +41 @@ class Reader {
+b
@@ -60,4 +62,0 @@ class Reader {
diff --git a/packages/ts/http/test/link.test.ts b/packages/ts/http/test/link.test.ts
--- a/packages/ts/http/test/link.test.ts
+++ b/packages/ts/http/test/link.test.ts
@@ -1 +1,2 @@
+c
diff --git a/packages/ts/tools/vectors.ts b/packages/ts/tools/vectors.ts
--- a/packages/ts/tools/vectors.ts
+++ b/packages/ts/tools/vectors.ts
@@ -5,0 +6,2 @@
+d
diff --git a/packages/ts/tools/sizes.ts b/packages/ts/tools/sizes.ts
--- a/packages/ts/tools/sizes.ts
+++ b/packages/ts/tools/sizes.ts
@@ -5,0 +6,2 @@
+e
diff --git a/packages/ts/secret/src/gone.ts b/packages/ts/secret/src/gone.ts
--- a/packages/ts/secret/src/gone.ts
+++ /dev/null
@@ -1,3 +0,0 @@
"""


class Ranges(unittest.TestCase):
    def test_the_added_lines_of_what_stryker_mutates_are_handed_over(self):
        self.assertEqual(ranges(DIFF), "http/src/link.ts:10-12,http/src/link.ts:41-41,tools/vectors.ts:6-7")

    def test_a_diff_that_touches_nothing_mutated_hands_nothing(self):
        self.assertEqual(ranges(""), "")
        self.assertEqual(ranges("diff --git a/x b/x\n--- a/x\n+++ b/README.md\n@@ -1 +1 @@\n"), "")

    def test_the_configuration_mutates_what_the_ranges_take(self):
        config = (SCRIPT.parents[2] / "packages/ts/stryker.config.js").read_text()
        self.assertIn("mutate: ['*/src/**/*.ts', 'tools/vectors.ts']", config)


class Timeouts(unittest.TestCase):
    """A mutant whose tests time out runs again alone (kit-stryker.sh),
    which reads the report the configuration writes."""

    def test_the_configuration_writes_the_report_kit_stryker_sh_reads(self):
        config = (SCRIPT.parents[2] / "packages/ts/stryker.config.js").read_text()
        self.assertIn("    reporters: ['clear-text', 'progress-append-only', 'json'],\n", config)
        self.assertIn("    jsonReporter: { fileName: 'reports/mutation/mutation.json' },\n", config)
        self.assertIn('report="${REPORT:-reports/mutation/mutation.json}"\n',
                      (SCRIPT.parent / "kit-stryker.sh").read_text())

    def test_every_run_of_stryker_is_under_kit_stryker_sh_in_the_packages_directory(self):
        script = SCRIPT.read_text()
        self.assertIn('    cd packages/ts\n    exec "${here}/kit-stryker.sh"\n', script)
        self.assertTrue(script.endswith('cd packages/ts\nexec "${here}/kit-stryker.sh" --mutate "$mutate"\n'))
        self.assertEqual(script.count("kit-stryker.sh\""), 2)
        self.assertNotIn("pnpm", script)


def sharded(*arguments: str, **env: str) -> subprocess.CompletedProcess:
    return subprocess.run(["bash", str(SCRIPT), *arguments], capture_output=True, text=True, check=False,
                          env={**os.environ, **env})


class Shards(unittest.TestCase):
    def test_everything_is_planned_over_every_shard(self):
        run = sharded("--plan", SHARDS="3")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout), [0, 1, 2])
        run = sharded("--plan", "", SHARDS="3")
        self.assertEqual(json.loads(run.stdout), [0, 1, 2])

    def test_no_change_is_planned_as_one_shard_which_says_so_and_passes(self):
        run = sharded("--plan", "HEAD", SHARDS="3")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout), [0])
        run = sharded("HEAD", SHARD="0", SHARDS="3")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("no line Stryker mutates in shard 0 of 3 changed since HEAD", run.stdout)

    def test_a_change_of_more_ranges_than_an_argument_holds_is_planned_and_taken(self):
        # Linux hands a program no argument of 131,072 bytes, whatever the
        # machine this runs on takes, so each program here refuses one as
        # long. The change is on a file of each shard, as a large one is.
        root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        shards = [str(shard) for shard in range(4)]
        own = [subprocess.run([sys.executable, str(SCRIPT.with_name("ts-shards.py")), "files", shard, "4"],
                              capture_output=True, text=True, check=True).stdout.split(",")[0] for shard in shards]
        diffs = [f"+++ b/packages/ts/{name}\n" + "".join(f"@@ -{at} +{at} @@\n+a\n" for at in range(1, 6_001, 2))
                 for name in own]
        wanted = [ranges(diff).strip() for diff in diffs]
        self.assertGreater(len(",".join(wanted)), 131_072)
        (root / "diff").write_text("".join(diffs))
        refuses = 'for each in "$@"; do [ "${#each}" -lt 131072 ] || exit 126; done\n'
        for name, text in {"git": 'cat "$TOP/diff"', "python3": f'{refuses}exec {sys.executable} "$@"',
                           "pnpm": f'{refuses}printf "%s" "$*" > "$TOP/stryker"'}.items():
            (root / name).write_text(f"#!/usr/bin/env bash\n{text}\n")
            (root / name).chmod(0o755)
        env = {"TOP": str(root), "PATH": f"{root}:{os.environ['PATH']}", "SHARDS": "4",
               "REPORT": str(root / "report.json")}
        run = sharded("--plan", "base", **env)
        self.assertEqual((run.returncode, run.stdout), (0, "[0,1,2,3]\n"), run.stderr)
        run = sharded("--plan", "base", **{**env, "SHARDS": "0"})
        self.assertEqual(run.returncode, 2)
        for shard in shards:
            with self.subTest(shard=shard):
                run = sharded("base", **env, SHARD=shard)
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertEqual((root / "stryker").read_text(), f"exec stryker run --mutate {wanted[int(shard)]}")

    def test_a_shard_that_is_none_of_the_count_fails(self):
        for env in [{"SHARD": "3", "SHARDS": "3"}, {"SHARD": "0", "SHARDS": "0"}, {"SHARD": "x", "SHARDS": "3"}]:
            with self.subTest(env=env):
                run = sharded("HEAD", **env)
                self.assertEqual(run.returncode, 2, run.stdout)
                self.assertIn("ts-shards: ", run.stderr)


if __name__ == "__main__":
    unittest.main()
