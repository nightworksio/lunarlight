"""advisories.sh reads every lockfile, and only it reads advisories:
python3 -m unittest discover .github/scripts

An advisory or a yanked crate published today turns one job red. Every
other check of the dependencies asks cargo deny for bans, licences and
sources, so the same finding does not turn five jobs red and hide what they
would have said."""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".github/scripts/advisories.sh"
LOCKFILE = re.compile(r"(\.lock|-lock\.json|-lock\.yaml|\.lockb)$")


def listed(root: pathlib.Path) -> subprocess.CompletedProcess:
    return subprocess.run(["bash", str(root / ".github/scripts/advisories.sh"), "--list"],
                          capture_output=True, text=True, check=False)


def tracked() -> list[str]:
    files = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True)
    return files.stdout.splitlines()


class Lockfiles(unittest.TestCase):
    def test_every_lockfile_git_tracks_has_a_reader(self):
        run = listed(ROOT)
        self.assertEqual(run.returncode, 0, run.stdout)
        lines = [line.split(" ") for line in run.stdout.splitlines()]
        read = {path: reader for reader, path, _ in lines}
        purposes = {path: purpose for _, path, purpose in lines}
        self.assertEqual(sorted(read), sorted(path for path in tracked()
                                              if LOCKFILE.search(path) and not path.startswith("vectors/")))
        for path in ["Cargo.lock", "bindings/php/Cargo.lock", "bindings/python/Cargo.lock", "fuzz/Cargo.lock",
                     "standalone/lunarlight-egress-fastly/Cargo.lock",
                     "standalone/lunarlight-moth-fastly/Cargo.lock",
                     "standalone/lunarlight-store-fastly-kv/Cargo.lock",
                     "packages/ts/redact/test/rust/probe/Cargo.lock", "packages/ts/pnpm-lock.yaml",
                     "packages/python/uv.lock",
                     "bindings/php/tests/composer.lock",
                     ".github/workerd/package-lock.json"]:
            self.assertIn(path, read)
        # What the extension's tests run on ships with no release.
        self.assertEqual(purposes["bindings/php/tests/composer.lock"], "tooling")
        self.assertEqual(read["fuzz/Cargo.lock"], "cargo")
        self.assertEqual(read["packages/ts/pnpm-lock.yaml"], "pnpm")
        self.assertEqual(read["packages/python/uv.lock"], "uv")
        # The projects kit.yml holds the kit to are tooling, whatever their kind.
        for path in ["examples/ci/rust/Cargo.lock", "examples/ci/ts/pnpm-lock.yaml", "examples/ci/php/composer.lock"]:
            self.assertEqual(purposes[path], "tooling")
        # What a user installs is told apart from the tools that build and test it.
        self.assertEqual({path for path, purpose in purposes.items() if purpose == "shipped"}, {
            "Cargo.lock", "bindings/php/Cargo.lock", "bindings/python/Cargo.lock",
            "standalone/lunarlight-egress-fastly/Cargo.lock", "standalone/lunarlight-moth-fastly/Cargo.lock",
            "standalone/lunarlight-store-fastly-kv/Cargo.lock",
            "packages/ts/pnpm-lock.yaml", "packages/python/uv.lock", "packages/php/lunarlight/composer.lock"})
        self.assertEqual(read["packages/php/lunarlight/composer.lock"], "composer")

    def test_a_shipped_lockfile_is_read_for_what_it_ships_and_for_its_tools_and_a_tooling_one_once(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / ".github/scripts").mkdir(parents=True)
            shutil.copy(SCRIPT, root / ".github/scripts/advisories.sh")
            for package in ["package", "examples/ci/php"]:
                (root / package).mkdir(parents=True)
                (root / package / "composer.lock").write_text("{}")
            for package in ["web", ".github/tool"]:
                (root / package).mkdir(parents=True)
                (root / package / "pnpm-lock.yaml").write_text("")
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "add", "."], cwd=root, check=True)
            # A composer and a pnpm that pass what is required alone and
            # find an advisory in anything more.
            (root / "bin").mkdir()
            for tool, passes in [("composer", "*--no-dev*"), ("pnpm", "*--prod*")]:
                (root / "bin" / tool).write_text(
                    f'#!/bin/sh\necho "{tool} $*" >> "$(dirname "$0")/ran"\n'
                    f'case "$*" in {passes}) exit 0 ;; *) exit 1 ;; esac\n')
                (root / "bin" / tool).chmod(0o755)
            run = subprocess.run([root / ".github/scripts/advisories.sh"], cwd=root, capture_output=True, text=True,
                                 env={**os.environ, "PATH": f"{root / 'bin'}{os.pathsep}{os.environ['PATH']}"})
            self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
            # A shipped lockfile twice, and a tooling one once, for all it
            # names.
            self.assertEqual(sorted((root / "bin/ran").read_text().splitlines()), sorted([
                "composer audit --locked --no-dev --working-dir package",
                "composer audit --locked --working-dir package",
                "composer audit --locked --working-dir examples/ci/php",
                "pnpm --dir web audit --prod", "pnpm --dir web audit --dev",
                "pnpm --dir .github/tool audit"]))
            errors = [line for line in run.stdout.splitlines() if line.startswith("::error")]
            self.assertEqual(sorted(errors), sorted(
                f"::error file={lockfile}::advisories (tooling): {lockfile} names a dependency with an advisory, "
                "or one that is yanked"
                for lockfile in ["package/composer.lock", "examples/ci/php/composer.lock", "web/pnpm-lock.yaml",
                                 ".github/tool/pnpm-lock.yaml"]))

    def test_a_lockfile_no_reader_knows_fails_the_run(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / ".github/scripts").mkdir(parents=True)
            shutil.copy(SCRIPT, root / ".github/scripts/advisories.sh")
            (root / "Cargo.lock").write_text("")
            (root / "web").mkdir()
            (root / "web/yarn.lock").write_text("")
            # A vector is data, whatever it is named.
            (root / "vectors/forge").mkdir(parents=True)
            (root / "vectors/forge/a-branch-named-as-a-lock.json").write_text("{}")
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "add", "."], cwd=root, check=True)
            run = listed(root)
        self.assertEqual(run.returncode, 1)
        self.assertIn("web/yarn.lock", run.stdout)
        self.assertNotIn("vectors/", run.stdout)


class OnlyHere(unittest.TestCase):
    def callers(self) -> list[tuple[str, str]]:
        """Each line of a workflow, a script or the justfile that runs a
        dependency check, and its file."""
        files = [*sorted((ROOT / ".github/workflows").glob("*.yml")),
                 *sorted((ROOT / ".github/scripts").glob("*.sh")), ROOT / "justfile"]
        return [(path.name, line.strip()) for path in files
                for line in path.read_text().splitlines()
                if re.search(r"\bcargo (deny|audit)\b|\b(pnpm|npm|composer)\b.* audit\b", line)
                and not line.strip().startswith("#")]

    def test_cargo_deny_elsewhere_checks_bans_licences_and_sources_only(self):
        found = self.callers()
        self.assertTrue(found)
        for name, line in found:
            if name == "advisories.sh" or "cargo deny" not in line:
                continue
            with self.subTest(name=name, line=line):
                self.assertTrue(line.rstrip(" );").endswith("check bans licenses sources"))

    def test_no_audit_runs_outside_advisories_sh(self):
        self.assertEqual([(name, line) for name, line in self.callers()
                          if name != "advisories.sh" and "cargo deny" not in line], [])


class Scorecard(unittest.TestCase):
    """OpenSSF Scorecard reads the repository through the archive GitHub
    serves, and its vulnerability check runs osv-scanner over it."""

    def test_the_archive_holds_the_workflows_the_fuzz_targets_and_the_security_policy(self):
        ignored = [line.split()[0] for line in (ROOT / ".gitattributes").read_text().splitlines()
                   if line.strip().endswith("export-ignore")]
        for path in ["/.github", "/fuzz", "/SECURITY.md"]:
            with self.subTest(path=path):
                self.assertNotIn(path, ignored)

    def test_osv_scanner_ignores_exactly_what_deny_toml_ignores(self):
        def advisories(name: str) -> list[str]:
            return sorted(re.findall(r"RUSTSEC-[0-9]+-[0-9]+", (ROOT / name).read_text()))
        self.assertEqual(advisories("osv-scanner.toml"), advisories("deny.toml"))


if __name__ == "__main__":
    unittest.main()
