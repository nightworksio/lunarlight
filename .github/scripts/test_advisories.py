"""advisories.sh reads every lockfile, and only it reads advisories:
python3 -m unittest discover .github/scripts

An advisory or a yanked crate published today turns one job red. Every
other check of the dependencies asks cargo deny for bans, licences and
sources, so the same finding does not turn five jobs red and hide what they
would have said."""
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
            "packages/ts/pnpm-lock.yaml", "packages/python/uv.lock"})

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


if __name__ == "__main__":
    unittest.main()
