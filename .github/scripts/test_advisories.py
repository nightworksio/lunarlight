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
LOCKFILE = re.compile(r"(\.lock|-lock\.json|-lock\.yaml|\.lockb|\.lockfile|(^|/)go\.mod|/gradle/verification-metadata\.xml)$")


def listed(root: pathlib.Path) -> subprocess.CompletedProcess:
    return subprocess.run(["bash", str(root / ".github/scripts/advisories.sh"), "--list"],
                          capture_output=True, text=True, check=False)


def tracked() -> list[str]:
    files = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True)
    return files.stdout.splitlines()


# The ecosystem Dependabot moves a lockfile of each reader's kind in.
ECOSYSTEMS = {"cargo": "cargo", "composer": "composer", "uv": "uv", "npm": "npm", "pnpm": "npm",
              "osv": "gomod"}


def watched() -> set[tuple[str, str]]:
    """Each ecosystem and directory .github/dependabot.yml proposes updates
    for."""
    found = set()
    text = (ROOT / ".github/dependabot.yml").read_text()
    for entry in re.split(r"(?m)^  - package-ecosystem: ", text)[1:]:
        ecosystem = entry.split()[0]
        directories = re.findall(r"(?m)^    directory: (\S+)$", entry)
        if "    directories:" in entry:
            directories += re.findall(r"(?m)^      - (/\S*)$", entry.split("    directories:")[1])
        found.update((ecosystem, directory) for directory in directories)
    return found


class Lockfiles(unittest.TestCase):
    def test_every_lockfile_and_the_gradle_build_is_watched_by_dependabot(self):
        run = listed(ROOT)
        self.assertEqual(run.returncode, 0, run.stdout)
        seen = watched()
        self.assertIn(("gradle", "/packages/jvm"), seen)
        for reader, path, _ in (line.split(" ") for line in run.stdout.splitlines()):
            parent = str(pathlib.PurePosixPath(path).parent)
            directory = "/" if parent == "." else "/" + parent
            with self.subTest(lockfile=path):
                if path.endswith("/gradle/verification-metadata.xml"):
                    self.assertIn(("gradle", directory.removesuffix("/gradle")), seen)
                else:
                    self.assertIn((ECOSYSTEMS[reader], directory), seen)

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
                     "packages/python/uv.lock", "packages/go/go.mod",
                     "packages/jvm/gradle/verification-metadata.xml",
                     "bindings/php/tests/composer.lock",
                     ".github/workerd/package-lock.json"]:
            self.assertIn(path, read)
        # What the extension's tests run on ships with no release.
        self.assertEqual(purposes["bindings/php/tests/composer.lock"], "tooling")
        self.assertEqual(read["fuzz/Cargo.lock"], "cargo")
        self.assertEqual(read["packages/ts/pnpm-lock.yaml"], "pnpm")
        self.assertEqual(read["packages/python/uv.lock"], "uv")
        self.assertEqual(read["packages/go/go.mod"], "osv")
        self.assertEqual(read["packages/jvm/gradle/verification-metadata.xml"], "osv")
        # The projects kit.yml holds the kit to are tooling, whatever their kind.
        for path in ["examples/ci/rust/Cargo.lock", "examples/ci/ts/pnpm-lock.yaml", "examples/ci/php/composer.lock"]:
            self.assertEqual(purposes[path], "tooling")
        # What a user installs is told apart from the tools that build and test it.
        self.assertEqual({path for path, purpose in purposes.items() if purpose == "shipped"}, {
            "Cargo.lock", "bindings/php/Cargo.lock", "bindings/python/Cargo.lock",
            "standalone/lunarlight-egress-fastly/Cargo.lock", "standalone/lunarlight-moth-fastly/Cargo.lock",
            "standalone/lunarlight-store-fastly-kv/Cargo.lock",
            "packages/ts/pnpm-lock.yaml", "packages/python/uv.lock", "packages/php/lunarlight/composer.lock",
            "packages/go/go.mod", "packages/jvm/gradle/verification-metadata.xml"})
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

    def test_go_s_and_gradle_s_are_read_by_osv_scanner(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / ".github/scripts").mkdir(parents=True)
            shutil.copy(SCRIPT, root / ".github/scripts/advisories.sh")
            locked = ["go/go.mod", "jvm/gradle/verification-metadata.xml", "other/gradle.lockfile"]
            for path in [*locked, "notes/verification-metadata.xml", "go/go.sum"]:
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text("")
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "add", "."], cwd=root, check=True)
            (root / "bin").mkdir()
            (root / "bin/osv-scanner").write_text(
                '#!/bin/sh\necho "$*" >> "$(dirname "$0")/ran"\n'
                'case "$*" in *go.mod) echo "| https://osv.dev/GO-2026-4918 |"; exit 1 ;; esac\n')
            (root / "bin/osv-scanner").chmod(0o755)
            run = subprocess.run([root / ".github/scripts/advisories.sh"], cwd=root, capture_output=True, text=True,
                                 env={**os.environ, "PATH": f"{root / 'bin'}{os.pathsep}{os.environ['PATH']}"})
            self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
            self.assertEqual(sorted((root / "bin/ran").read_text().splitlines()),
                             [f"scan source --no-call-analysis=go --lockfile {path}" for path in locked])
            self.assertEqual([line.split("::")[1] for line in run.stdout.splitlines() if line.startswith("::error")],
                             ["error file=go/go.mod"])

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


class Since(unittest.TestCase):
    """--since over a repository whose composer names the advisories a lockfile holds, one to a line."""

    COMPOSER = ("#!/bin/sh\n"
                'while [ "$#" -gt 1 ]; do shift; done\n'
                'echo "$PWD/$1" >> "$RAN"\n'
                '[ ! -s "$OFFLINE" ] || { sed -i.old 1d "$OFFLINE"; echo "the registry did not answer"; exit 100; }\n'
                'grep -v "^#" "$1/composer.lock" && exit 1\n'
                "exit 0\n")
    OLD, NEW = "PKSA-b3p7-s4gx-q5h5", "GHSA-3hfg-7jjg-93f8"

    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.repository = self.root / "repository"
        (self.repository / ".github/scripts").mkdir(parents=True)
        shutil.copy(SCRIPT, self.repository / ".github/scripts/advisories.sh")
        (self.root / "bin").mkdir()
        (self.root / "bin/composer").write_text(self.COMPOSER)
        (self.root / "bin/composer").chmod(0o755)
        self.git("init", "-q")

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.repository, capture_output=True, text=True, check=True,
                              env={**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
                              ).stdout.strip()

    def commit(self, files: dict[str, str]) -> str:
        for name, text in files.items():
            (self.repository / name).parent.mkdir(parents=True, exist_ok=True)
            (self.repository / name).write_text(text)
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "c")
        return self.git("rev-parse", "HEAD")

    def read(self, *arguments: str, offline: int = 0, **more) -> subprocess.CompletedProcess:
        for name in ["ran", "summary"]:
            (self.root / name).write_text("")
        (self.root / "offline").write_text("x\n" * offline)
        run = subprocess.run(["bash", str(self.repository / ".github/scripts/advisories.sh"), *arguments],
                             cwd=self.repository, capture_output=True, text=True, check=False,
                             env={**os.environ, "PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}",
                                  "RAN": str(self.root / "ran"), "OFFLINE": str(self.root / "offline"),
                                  "GITHUB_STEP_SUMMARY": str(self.root / "summary"), "ADVISORIES_PAUSE": "0", **more})
        # The tree of the commit before is left nowhere.
        self.assertEqual(len(self.git("worktree", "list").splitlines()), 1)
        return run

    def ran(self) -> int:
        return len((self.root / "ran").read_text().splitlines())

    LOCK = "examples/ci/php/composer.lock"

    def test_one_published_since_is_told_of_a_change_that_has_nothing_to_do_with_it(self):
        """Run 51979504522: two advisories of a package the change left alone."""
        base = self.commit({self.LOCK: f"| {self.OLD} |\n"})
        self.commit({"README.md": "x"})
        run = self.read("--since", base)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(f"::warning file={self.LOCK}::advisories (tooling): {self.LOCK} had this before the change, "
                      f"which does not fail for it: {self.OLD}", run.stdout)
        self.assertIn(f"| `{self.LOCK}` | tooling | {self.OLD} |", (self.root / "summary").read_text())
        self.assertNotIn("::error", run.stdout)
        self.assertEqual(self.ran(), 1)
        # Every other run fails for it.
        for arguments in [[], ["--since", ""], ["--since", "0" * 40]]:
            with self.subTest(arguments=arguments):
                run = self.read(*arguments)
                self.assertEqual(run.returncode, 1)
                self.assertIn(f"::error file={self.LOCK}::advisories (tooling)", run.stdout)
                self.assertEqual((self.root / "summary").read_text(), "")

    def test_one_the_change_brings_fails_and_is_named_apart_from_what_was_there(self):
        clean, old = (self.commit({self.LOCK: text}) for text in ["# none\n", f"{self.OLD}\n"])
        self.commit({self.LOCK: f"{self.OLD}\n{self.NEW}\n"})
        run = self.read("--since", old)
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn(f"the change brings {self.NEW} to {self.LOCK}", run.stdout)
        self.assertEqual((self.root / "summary").read_text(), "")
        run = self.read("--since", clean)
        self.assertEqual(run.returncode, 1)
        self.assertIn(f"the change brings {self.NEW} {self.OLD} to {self.LOCK}", run.stdout)

    def test_a_lockfile_changed_for_something_else_or_mended_in_part_is_told(self):
        base = self.commit({self.LOCK: f"{self.OLD}\n{self.NEW}\n"})
        self.commit({self.LOCK: f"# another\n{self.OLD}\n"})
        run = self.read("--since", base)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(f"which does not fail for it: {self.OLD}", run.stdout)
        self.assertEqual(self.ran(), 2)

    def test_a_new_lockfile_brings_what_it_holds(self):
        base = self.commit({"README.md": "x"})
        self.commit({self.LOCK: f"{self.OLD}\n"})
        run = self.read("--since", base)
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn(f"the change brings {self.OLD} to {self.LOCK}", run.stdout)

    def test_a_change_of_what_the_reader_passes_over_is_a_change_of_what_it_finds(self):
        base = self.commit({self.LOCK: "# none\n", "examples/ci/php/composer.json": "{}"})
        (self.repository / "examples/ci/php/composer.json").write_text('{"config": {}}')
        self.commit({self.LOCK: "a finding with no id\n"})
        self.assertEqual(self.read("--since", base).returncode, 1)

    def test_a_finding_with_no_id_fails_only_where_what_it_reads_changed(self):
        base = self.commit({self.LOCK: "quarantined\n"})
        self.commit({"README.md": "x"})
        run = self.read("--since", base)
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertIn("the reading failed and named none", run.stdout)
        self.commit({self.LOCK: "quarantined\n# more\n"})
        self.assertEqual(self.read("--since", base).returncode, 1)

    def test_a_reading_nobody_answered_is_made_again_and_one_that_found_something_is_not(self):
        self.commit({self.LOCK: "# none\n"})
        run = self.read(offline=2, ADVISORIES_TRIES="3")
        self.assertEqual((run.returncode, self.ran()), (0, 3), run.stdout)
        run = self.read(offline=3, ADVISORIES_TRIES="3")
        self.assertEqual((run.returncode, self.ran()), (1, 3), run.stdout)
        run = self.read(offline=1)
        self.assertEqual((run.returncode, self.ran()), (1, 1), run.stdout)
        self.commit({self.LOCK: f"{self.OLD}\n"})
        run = self.read(ADVISORIES_TRIES="3")
        self.assertEqual((run.returncode, self.ran()), (1, 1), run.stdout)

    def test_a_project_below_the_root_is_held_against_its_own_directory(self):
        base = self.commit({"app/composer.lock": f"{self.OLD}\n", "app/composer.json": "{}"})
        self.commit({"app/composer.lock": f"{self.OLD}\n#\n"})
        run = self.read("--since", base, ADVISORIES_ROOT=str(self.repository / "app"))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(run.stdout.count("::warning file=composer.lock::"), 2)

    def test_arguments_it_does_not_know_are_refused(self):
        self.commit({self.LOCK: "# none\n"})
        for arguments in [["--since"], ["--since", "a", "b"], ["--everything"], ["HEAD"]]:
            with self.subTest(arguments=arguments):
                self.assertEqual(self.read(*arguments).returncode, 2)


class Findings(unittest.TestCase):
    def test_what_each_reader_says_is_read(self):
        body = re.search(r"(?ms)^findings\(\) \{.*?^\}", SCRIPT.read_text()).group(0)
        said = ("warning[advisory-not-detected]: advisory was not encountered\n  12 | \"RUSTSEC-2023-0071\"\n\n"
                "ID:        \x1b[1mRUSTSEC-2024-0002\x1b[0m\n"
                "Crate:     foo\nVersion:   1.0.0\nWarning:   yanked\n\n"
                "Crate:     bar\nVersion:   2.0.0\nWarning:   unmaintained\nID:        RUSTSEC-2024-0003\n"
                "| PKSA-nd2j-dhbc-377c | sibling of CVE-2026-141398 / CVE-2026-140253 |\n"
                "https://github.com/advisories/GHSA-5cvh-686p-h46c\nPYSEC-2024-1\n"
                "| https://osv.dev/GO-2026-4918 | 7.5 |\n")
        run = subprocess.run(["bash", "-c", f"{body}\nfindings"], input=said, capture_output=True, text=True,
                             check=True, env={**os.environ, "LC_ALL": "C"})
        self.assertEqual(run.stdout.splitlines(), [
            "CVE-2026-140253", "CVE-2026-141398", "GHSA-5cvh-686p-h46c", "GO-2026-4918", "PKSA-nd2j-dhbc-377c", "PYSEC-2024-1",
            "RUSTSEC-2024-0002", "RUSTSEC-2024-0003", "yanked foo@1.0.0"])


class Workflows(unittest.TestCase):
    def test_a_change_is_held_against_its_base_and_a_night_against_nothing(self):
        for kit in ["rust", "ts", "php"]:
            text = (ROOT / f".github/workflows/kit-{kit}.yml").read_text()
            with self.subTest(kit=kit):
                self.assertIn('/.github/scripts/advisories.sh" --since "$BASE"\n', text)
                job = text[text.index("\n  supply-chain:\n"):]
                job = job[:job.index("      - *verdict\n")]
                self.assertIn("      - *history\n", job)
                self.assertIn('kit-base.sh" supply-chain "${CALLER} / supply-chain"', job)
                self.assertIn("          BASE: ${{ steps.base.outputs.supply-chain }}\n", job)
                self.assertIn("          ADVISORIES_TRIES: 3\n", job)
        gate = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn('        .github/scripts/advisories.sh --since "$BASE"\n', gate)
        self.assertIn("      supply-chain-tools: cargo-deny cargo-audit uv osv-scanner\n", gate)
        self.assertRegex(gate, r"(?m)^  schedule:$")
        # The train takes no commit the nightly gate did not pass on.
        self.assertRegex((ROOT / ".github/workflows/train.yml").read_text(), r"(?m)^      sweeps: ci\.yml ")


class OnlyHere(unittest.TestCase):
    def callers(self) -> list[tuple[str, str]]:
        """Each line of a workflow, a script or the justfile that runs a
        dependency check, and its file."""
        files = [*sorted((ROOT / ".github/workflows").glob("*.yml")),
                 *sorted((ROOT / ".github/scripts").glob("*.sh")), ROOT / "justfile"]
        return [(path.name, line.strip()) for path in files
                for line in path.read_text().splitlines()
                if re.search(r"\bcargo (deny|audit)\b|\bosv-scanner scan\b|\b(pnpm|npm|composer)\b.* audit\b", line)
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
