"""set_version.py, which writes a release's version into each place and
lockfile, over a repository made for the test, with the listing, cargo,
uv and composer stood in for: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
# A tool that says how it was called, one call to a line of CALLS.
TOOL = '#!/usr/bin/env bash\necho "$(basename "$0") $*" >> "$CALLS"\n'
FILES = {
    "Cargo.toml": '[workspace.package]\nversion = "0.0.0"\n',
    "Cargo.lock": "lock\n",
    "fuzz/Cargo.toml": '[package]\nversion = "0.0.0"\n',
    "fuzz/Cargo.lock": "lock\n",
    "examples/ci/rust/Cargo.lock": "lock\n",
    "packages/python/a/pyproject.toml": 'version = "0.0.0"\ndependencies = ["lunarlight-b==0.0.0", "lunarlight-c==0.0.0"]\n',
    "packages/python/uv.lock": "lock\n",
    "packages/php/a/composer.json": '{\n  "require": { "ext-a": "0.0.0" },\n  "x": "10.0.0.0"\n}\n',
    "packages/php/a/composer.lock": "lock\n",
    "packages/php/b/composer.lock": "lock\n",
}
LISTING = ("Cargo.toml\t2\t0.0.0\nfuzz/Cargo.toml\t2\t0.0.0\npackages/python/a/pyproject.toml\t1\t0.0.0\n"
           "packages/python/a/pyproject.toml\t2\t0.0.0\npackages/python/a/pyproject.toml\t2\t0.0.0\n"
           "packages/php/a/composer.json\t2\t0.0.0\n")


class SetVersion(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.root / ".github/scripts").mkdir(parents=True)
        shutil.copy(HERE / "set_version.py", self.root / ".github/scripts")
        for path, text in FILES.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True, env={**os.environ, **ISOLATED})
        subprocess.run(["git", "add", "--all"], cwd=self.root, check=True, env={**os.environ, **ISOLATED})
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for tool in ["cargo", "uv", "composer"]:
            (self.bin / tool).write_text(TOOL)
            (self.bin / tool).chmod(0o755)
        self.calls = self.root / "calls"

    def set(self, version: str, listing: str = LISTING) -> subprocess.CompletedProcess:
        (self.root / "listing").write_text(listing)
        return subprocess.run([sys.executable, str(self.root / ".github/scripts/set_version.py"), version],
                              capture_output=True, text=True, check=False,
                              env={**os.environ, **ISOLATED, "PATH": f"{self.bin}:{os.environ['PATH']}",
                                   "CALLS": str(self.calls), "VERSIONS": f"cat {self.root / 'listing'}"})

    def test_each_place_says_the_version_and_each_lockfile_of_ours_is_written_again(self):
        run = self.set("0.1.0")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.root / "Cargo.toml").read_text(), '[workspace.package]\nversion = "0.1.0"\n')
        self.assertEqual((self.root / "packages/python/a/pyproject.toml").read_text(),
                         'version = "0.1.0"\ndependencies = ["lunarlight-b==0.1.0", "lunarlight-c==0.1.0"]\n')
        self.assertEqual((self.root / "packages/php/a/composer.json").read_text(),
                         '{\n  "require": { "ext-a": "0.1.0" },\n  "x": "10.0.0.0"\n}\n')
        self.assertEqual(self.calls.read_text().splitlines(), [
            "cargo metadata --format-version 1 --manifest-path Cargo.toml",
            "cargo metadata --format-version 1 --manifest-path fuzz/Cargo.toml",
            "uv lock --directory packages/python",
            "composer update --lock --no-install --no-scripts --no-plugins --ignore-platform-reqs --no-interaction "
            "--working-dir=packages/php/a",
        ])

    def test_a_release_candidate_is_written_as_any_version_and_its_release_after_it(self):
        self.assertEqual(self.set("0.1.0-rc.1").returncode, 0)
        self.assertEqual((self.root / "Cargo.toml").read_text(), '[workspace.package]\nversion = "0.1.0-rc.1"\n')
        python = self.root / "packages/python/a/pyproject.toml"
        self.assertIn('"lunarlight-b==0.1.0-rc.1"', python.read_text())
        run = self.set("0.1.0", LISTING.replace("0.0.0", "0.1.0-rc.1"))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.root / "Cargo.toml").read_text(), '[workspace.package]\nversion = "0.1.0"\n')
        self.assertNotIn("rc", python.read_text())

    def test_each_crate_of_ours_a_path_names_is_asked_for_at_the_version_the_listing_gives(self):
        manifest = ('[workspace.package]\nversion = "0.0.0"\n[workspace.dependencies]\n'
                    'lunarlight-a = { path = "crates/a", version = "0.0.0" }\n'
                    'lunarlight-testkit = { path = "crates/testkit" }\nserde = { version = "0.0.0" }\n')
        standalone = ('[workspace.package]\nversion = "0.0.0"\n[dependencies]\n'
                      'lunarlight-a = { path = "../../crates/a", version = "0.0.0", default-features = false }\n'
                      'lunarlight-b = { path = "../lunarlight-b", version = "0.0.0" }\n')
        for path, text in [("Cargo.toml", manifest), ("standalone/lunarlight-c/Cargo.toml", standalone),
                           ("standalone/lunarlight-c/Cargo.lock", "lock\n")]:
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)
        subprocess.run(["git", "add", "--all"], cwd=self.root, check=True, env={**os.environ, **ISOLATED})
        run = self.set("0.1.0", LISTING + "Cargo.toml\t4\t0.0.0\n" + "".join(
            f"standalone/lunarlight-c/Cargo.toml\t{line}\t0.0.0\n" for line in (2, 4, 5)))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.root / "Cargo.toml").read_text(),
                         manifest.replace('version = "0.0.0"', 'version = "0.1.0"', 2))
        self.assertEqual((self.root / "standalone/lunarlight-c/Cargo.toml").read_text(),
                         standalone.replace('version = "0.0.0"', 'version = "0.1.0"'))
        self.assertIn("cargo metadata --format-version 1 --manifest-path standalone/lunarlight-c/Cargo.toml",
                      self.calls.read_text().splitlines())

    def test_a_line_that_does_not_hold_the_version_as_often_as_listed_writes_nothing(self):
        run = self.set("0.1.0", LISTING + "packages/python/a/pyproject.toml\t2\t0.0.0\n")
        self.assertEqual(run.returncode, 1)
        self.assertIn("packages/python/a/pyproject.toml:2 does not say 0.0.0 3 times", run.stdout)
        self.assertEqual((self.root / "Cargo.toml").read_text(), FILES["Cargo.toml"])
        self.assertFalse(self.calls.exists())

    def test_a_listing_it_cannot_read_or_a_line_past_the_end_stops_it(self):
        for listing, said in [("Cargo.toml 2 0.0.0\n", "is not a file, a line and a version apart by tabs"),
                              ("Cargo.toml\t9\t0.0.0\n", "Cargo.toml has no line 9"),
                              ("\n", "no place a version is written was listed")]:
            with self.subTest(listing=listing):
                run = self.set("0.1.0", listing)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)

    def test_a_lockfile_that_cannot_be_written_stops_it(self):
        (self.bin / "uv").write_text("#!/usr/bin/env bash\necho 'no network' >&2\nexit 1\n")
        run = self.set("0.1.0")
        self.assertEqual(run.returncode, 1)
        self.assertIn("uv lock --directory packages/python failed: no network", run.stdout)

    def test_a_listing_that_fails_stops_it(self):
        run = subprocess.run([sys.executable, str(self.root / ".github/scripts/set_version.py"), "0.1.0"],
                             capture_output=True, text=True, check=False,
                             env={**os.environ, **ISOLATED, "VERSIONS": "false"})
        self.assertEqual(run.returncode, 1)
        self.assertIn("could not be listed", run.stdout)

    def test_a_version_that_is_no_x_y_z_is_refused(self):
        for version in ["0.1", "v0.1.0", "01.0.0", "0.\u0662.0", "0.1.0-rc.0", "0.1.0-rc1", "0.1.0-beta.1", "0.1.0rc1"]:
            with self.subTest(version=version):
                self.assertEqual(self.set(version).returncode, 2)


if __name__ == "__main__":
    unittest.main()
