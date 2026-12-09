"""The lines ts-mutants.sh hands Stryker from a diff:
python3 -m unittest discover .github/scripts"""
import pathlib
import subprocess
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


if __name__ == "__main__":
    unittest.main()
