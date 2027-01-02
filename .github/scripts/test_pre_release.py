"""pre_release.py and packages-publish.yml, which put TypeScript packages on
GitHub Packages before a release, over a pnpm and an npm made here: python3 -m
unittest discover .github/scripts"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

import pre_release
from test_npm import PNPM

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORKFLOW = (ROOT / ".github/workflows/packages-publish.yml").read_text()
# An npm that holds nothing, or HELD at every version, and says how it was
# called and by which configuration.
NPM = """#!/usr/bin/env python3
import os, pathlib, sys
with open(os.environ["CALLS"], "a") as calls:
    calls.write(" ".join(sys.argv[1:]) + "\\n")
pathlib.Path(os.environ["CALLS"] + ".config").write_text(pathlib.Path(os.environ["NPM_CONFIG_USERCONFIG"]).read_text())
if sys.argv[1] == "view":
    if os.environ.get("HELD"):
        print(os.environ["HELD"])
        sys.exit(0)
    print("npm error code E404", file=sys.stderr)
    sys.exit(1)
"""


class PreRelease(unittest.TestCase):
    def setUp(self):
        self.top = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.root = self.top / "repository"
        (self.root / ".github/scripts").mkdir(parents=True)
        for script in ("pre_release.py", "npm.py", "licences.py", "third_party.py"):
            (self.root / ".github/scripts" / script).write_text((HERE / script).read_text())
        for name in ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md"):
            (self.root / name).write_text(f"{name}\n")
        needs = {"webhook": ["secret", "bytes"], "secret": ["bytes"], "bytes": [], "left": []}
        for name in {*pre_release.NAMED, *needs}:
            package = self.root / "packages/ts" / name
            package.mkdir(parents=True)
            (package / "package.json").write_text(json.dumps({
                "name": f"{pre_release.SCOPE}{name}", "version": "0.0.0",
                "dependencies": {f"{pre_release.SCOPE}{need}": "workspace:^" for need in needs.get(name, [])}},
                indent=2))
        (self.top / "bin").mkdir()
        for tool, text in (("pnpm", PNPM), ("npm", NPM)):
            (self.top / "bin" / tool).write_text(text)
            (self.top / "bin" / tool).chmod(0o755)
        self.calls, self.out = self.top / "calls", self.top / "out"

    def ran(self, *arguments: object, **variables: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, str(self.root / ".github/scripts/pre_release.py"),
                               *map(str, arguments)], capture_output=True, text=True, check=False, env={
            **os.environ, "PATH": f"{self.top / 'bin'}{os.pathsep}{os.environ['PATH']}", "CALLS": str(self.calls),
            "NODE_AUTH_TOKEN": "a-token", **variables})

    def packed(self) -> list[str]:
        self.assertEqual(self.ran("prepare", "0.1.0-pre.2").returncode, 0)
        ran = self.ran("pack", self.out)
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        return [line.split("lunarlight-")[1].removesuffix("-0.1.0-pre.2.tgz")
                for line in (self.out / "SHA256SUMS").read_text().splitlines()]

    def test_what_is_named_is_packed_with_what_it_depends_on_and_after_it(self):
        order = self.packed()
        self.assertEqual(sorted(order), sorted([*pre_release.NAMED, "bytes"]))
        self.assertLess(order.index("bytes"), order.index("secret"))
        self.assertLess(order.index("secret"), order.index("webhook"))

    def test_a_source_that_states_the_version_states_the_pre_release_s(self):
        source = self.root / "packages/ts/webhook/src/wasm.ts"
        source.parent.mkdir()
        source.write_text("export const VERSION = '0.0.0';\nconst ANY = '0.0.0';\n")
        self.assertEqual(self.ran("prepare", "0.1.0-pre.2").returncode, 0)
        self.assertEqual(source.read_text(), "export const VERSION = '0.1.0-pre.2';\nconst ANY = '0.0.0';\n")

    def test_each_is_published_as_next_to_github_packages_alone(self):
        order = self.packed()
        ran = self.ran("publish", self.out)
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        published = [line for line in self.calls.read_text().splitlines() if line.startswith("publish ")]
        self.assertEqual(len(published), len(order))
        for name, line in zip(order, published, strict=True):
            self.assertRegex(line, rf"lunarlight-{name}-0\.1\.0-pre\.2\.tgz --registry https://npm\.pkg\.github\.com "
                                   r"--tag next$")
        config = pathlib.Path(f"{self.calls}.config").read_text()
        self.assertIn("//npm.pkg.github.com/:_authToken=${NODE_AUTH_TOKEN}\n", config)
        self.assertNotIn("a-token", ran.stdout + ran.stderr + config)

    def test_a_version_there_already_of_other_bytes_fails_the_run(self):
        self.packed()
        ran = self.ran("publish", self.out, HELD=json.dumps({"version": "0.1.0-pre.2", "dist.shasum": "0" * 40}))
        self.assertEqual(ran.returncode, 1)
        self.assertNotIn("publish ", self.calls.read_text())

    def test_what_is_not_as_it_was_packed_is_not_published(self):
        self.packed()
        sums = (self.out / "SHA256SUMS").read_text()
        for why, text in (("another sum", "0" * 64 + sums[64:]), ("one unnamed", sums.split("\n", 1)[1]), ("none", ""),
                          ("elsewhere", sums.replace("  ", "  ../out/", 1))):
            with self.subTest(why):
                (self.out / "SHA256SUMS").write_text(text)
                self.assertEqual(self.ran("publish", self.out).returncode, 1)
        self.assertFalse(self.calls.exists())

    def test_only_a_pre_release_is_prepared_packed_or_published(self):
        for version in ("0.1.0", "0.1.0-rc.1", "0.1.0-pre.0", "0.1-pre.1", "v0.1.0-pre.1", "--tag=x"):
            with self.subTest(version=version):
                self.assertEqual(self.ran("prepare", version).returncode, 1)
        ran = self.ran("pack", self.out)
        self.assertEqual(ran.returncode, 1)
        self.assertIn("is packed at 0.0.0, which is no pre-release", ran.stdout)
        self.assertEqual(self.ran("yank", "x").returncode, 2)

    def test_the_repository_has_every_package_named(self):
        taken = [path.name for path in pre_release.taken()]
        self.assertLessEqual(set(pre_release.NAMED), set(taken))
        self.assertEqual(len(taken), len(set(taken)))

    def test_every_version_a_source_states_is_written_as_prepare_reads_it(self):
        for path in (ROOT / "packages/ts").glob("*/src/**/*.ts"):
            version = json.loads((ROOT / "packages/ts" / path.relative_to(ROOT / "packages/ts").parts[0]
                                  / "package.json").read_text())["version"]
            for line in path.read_text().splitlines():
                if re.match(r"(export )?const \w*VERSION\b", line) and version in line:
                    with self.subTest(path=str(path.relative_to(ROOT))):
                        self.assertEqual(line, f"export const VERSION = '{version}';")


class Workflow(unittest.TestCase):
    def job(self, name: str) -> str:
        return re.search(rf"(?m)^  {name}:\n((?:    .*\n|\n)*)", WORKFLOW).group(1)

    def test_the_token_is_the_publish_job_s_which_is_approved_and_builds_nothing(self):
        pack, publish = self.job("pack"), self.job("publish")
        self.assertNotIn("secrets.", pack)
        self.assertEqual(WORKFLOW.count("secrets."), 1)
        self.assertIn("    environment: publish\n", publish)
        self.assertNotIn("pnpm", publish)
        self.assertNotIn("id-token", publish)
        self.assertNotRegex(WORKFLOW, r"(?m)^\s+packages:")

    def test_it_publishes_from_main_where_it_is_asked_to_alone(self):
        self.assertRegex(WORKFLOW, r"(?m)^on:\n  workflow_dispatch:\n")
        self.assertIn("        type: boolean\n        default: false\n", WORKFLOW)
        self.assertIn("    if: github.ref == 'refs/heads/main'\n", self.job("pack"))
        self.assertIn("    if: github.ref == 'refs/heads/main' && inputs.publish\n", self.job("publish"))

    def test_what_is_published_is_attested_and_held_to_its_sums(self):
        pack = self.job("pack")
        self.assertLess(pack.index("pre_release.py pack"), pack.index("attest-build-provenance"))
        self.assertIn("run: .github/scripts/pre_release.py publish ", self.job("publish"))


if __name__ == "__main__":
    unittest.main()
