"""kit.yml, the projects in examples/ci it holds the kit to, their twins,
and kit-outcomes.py, which reads how each call ended:
python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
KIT = ROOT / ".github/workflows/kit.yml"
PROJECTS = ROOT / "examples/ci"
LANGUAGES = ["rust", "ts", "php"]
# Each twin, the tier it breaks, and the step of that tier that must fail:
# the kit's own checks for a misspelling, the tier's commands for the rest.
TWINS = {"mutant": "mutants", "uncovered": "coverage", "secret": "secrets", "typo": "smoke"}
STEPS = {"mutant": "run", "uncovered": "run", "secret": "run", "typo": "checks"}
# The Rust kit says why its mutants failed (kit-ledger.py settle).
STEPS_OF = {("rust", "mutant"): "run:missed"}
ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


def calls() -> dict[str, dict[str, str]]:
    """Each job of kit.yml that calls a kit workflow of tiers, its `uses` and
    `with`. The release train's calls are test_kit_train_workflows.py's."""
    text = KIT.read_text()
    found = {}
    for match in re.finditer(r"^  ([a-z-]+):\n((?:    .*\n)+)", text, re.M):
        body = match.group(2)
        uses = re.search(r"^    uses: \./\.github/workflows/(kit-(?:rust|ts|php)\.yml)", body, re.M)
        if uses is None:
            continue
        given = dict(re.findall(r"^      ([a-z-]+): (.*)$", body, re.M))
        found[match.group(1)] = {"uses": uses.group(1), **given}
    return found


def expected() -> list[str]:
    outcomes = KIT.read_text().split("\n  outcomes:\n", 1)[-1]
    block = re.search(r"^          EXPECTED: \|\n((?:            .*\n)+)", outcomes, re.M)
    if block is None:
        raise AssertionError("kit.yml's outcomes job has no EXPECTED")
    return [line.strip() for line in block.group(1).splitlines()]


def outcomes(needs: object, wanted: str) -> subprocess.CompletedProcess:
    env = {**os.environ, "NEEDS": needs if isinstance(needs, str) else json.dumps(needs), "EXPECTED": wanted}
    return subprocess.run([sys.executable, str(HERE / "kit-outcomes.py")], capture_output=True, text=True,
                          check=False, env=env)


def matches(path: str, pattern: str) -> bool:
    """Whether a workflow's `paths` pattern takes `path`: `**` is any part of
    a path, and `*` any part of one name."""
    expression = re.escape(pattern).replace(r"\*\*", "\0").replace(r"\*", "[^/]*").replace("\0", ".*")
    return re.fullmatch(expression, path) is not None


class Outcomes(unittest.TestCase):
    WANTED = "rust test success\nrust-mutant mutants failure run:missed\n"

    def needs(self, rust: str = "success", mutants: str = "failure", result: str = "success",
              failed: str = "run:missed") -> dict:
        return {"rust": {"result": result, "outputs": {"test": rust, "test-failed": "", "coverage": ""}},
                "rust-mutant": {"result": "success", "outputs": {"mutants": mutants, "mutants-failed": failed}}}

    def test_a_twin_that_fails_at_another_step_fails_the_run(self):
        for failed in ["run:unreported", "checks run:missed", ""]:
            with self.subTest(failed=failed):
                run = outcomes(self.needs(failed=failed), self.WANTED)
                self.assertEqual(run.returncode, 1)
                self.assertIn("and run:missed is the step that checks what it breaks", run.stdout)

    def test_every_tier_as_expected_passes(self):
        run = outcomes(self.needs(), self.WANTED)
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertIn("2 tiers ended as expected", run.stdout)

    def test_a_landed_job_beside_the_calls_is_no_call(self):
        landed = {"result": "success", "outputs": {"commit": ""}}
        self.assertEqual(outcomes({**self.needs(), "landed": landed}, self.WANTED).returncode, 0)
        run = outcomes({**self.needs(), "landed": {"result": "failure", "outputs": {}}}, self.WANTED)
        self.assertEqual(run.returncode, 1)

    def test_a_twin_that_passes_its_tier_fails_the_run(self):
        run = outcomes(self.needs(mutants="success"), self.WANTED)
        self.assertEqual(run.returncode, 1)
        self.assertIn("rust-mutant's tier mutants ended success, and failure is expected", run.stdout)

    def test_a_tier_that_did_not_run_fails_the_run(self):
        run = outcomes(self.needs(rust=""), self.WANTED)
        self.assertEqual(run.returncode, 1)
        self.assertIn("rust's tier test ended nothing", run.stdout)

    def test_a_call_that_did_not_pass_fails_the_run(self):
        run = outcomes(self.needs(result="failure"), self.WANTED)
        self.assertEqual(run.returncode, 1)
        self.assertIn("rust ended failure", run.stdout)

    def test_a_tier_that_ran_with_no_line_fails_the_run(self):
        needs = self.needs()
        needs["rust"]["outputs"]["coverage"] = "success"
        run = outcomes(needs, self.WANTED)
        self.assertEqual(run.returncode, 1)
        self.assertIn("rust's tier coverage ended success with no line", run.stdout)

    def test_a_call_expected_and_not_needed_fails_the_run(self):
        run = outcomes(self.needs(), self.WANTED + "php smoke success\n")
        self.assertEqual(run.returncode, 1)
        self.assertIn("php is expected but kit.yml's outcomes job does not need it", run.stdout)

    def test_what_cannot_be_read_is_told_apart(self):
        for needs, wanted in [("not json", self.WANTED), ([], self.WANTED), (self.needs(), "rust test passed"),
                              (self.needs(), "rust test\n"), (self.needs(), self.WANTED + "rust test success\n"),
                              (self.needs(), "rust test failure\n"), (self.needs(), "rust test success run\n")]:
            with self.subTest(needs=needs, wanted=wanted):
                self.assertEqual(outcomes(needs, wanted).returncode, 2)

    def test_blank_lines_and_comments_are_passed_over(self):
        self.assertEqual(outcomes(self.needs(), f"# the Rust project\n\n{self.WANTED}").returncode, 0)


class Workflow(unittest.TestCase):
    def test_each_language_s_project_and_each_twin_is_called(self):
        made = {(given["working-directory"], given["before"]) for given in calls().values()}
        for language in LANGUAGES:
            self.assertIn((f"examples/ci/{language}", "../prepare.sh"), made)
            for twin in TWINS:
                with self.subTest(language=language, twin=twin):
                    self.assertIn((f"examples/ci/{language}", f"../prepare.sh {twin}"), made)

    def test_each_call_is_of_its_language_s_kit_as_a_first_run_under_continue_on_error(self):
        for name, given in calls().items():
            with self.subTest(call=name):
                language = given["working-directory"].removeprefix("examples/ci/")
                self.assertEqual(given["uses"], f"kit-{language}.yml")
                self.assertNotIn("kit-ref", given)
                self.assertEqual(given["continue-on-error"], "true")
                self.assertEqual(given["everything"], "true")
                self.assertEqual(given["caller"], name)

    def test_expected_names_every_tier_each_call_runs_and_no_other(self):
        lines = expected()
        self.assertEqual(len(lines), len(set(lines)))
        wanted = {tuple(line.split()[:2]): " ".join(line.split()[2:]) for line in lines}
        made = calls()
        self.assertEqual({(name, tier) for name, given in made.items() for tier in given["tiers"].split()},
                         set(wanted))
        for name, given in made.items():
            twin = given["before"].removeprefix("../prepare.sh").strip()
            with self.subTest(call=name):
                for tier in given["tiers"].split():
                    broken = twin and TWINS[twin] == tier
                    language = given["working-directory"].removeprefix("examples/ci/")
                    step = STEPS_OF.get((language, twin), STEPS.get(twin, ""))
                    self.assertEqual(wanted[(name, tier)], f"failure {step}" if broken else "success")
                if twin:
                    self.assertIn(TWINS[twin], given["tiers"].split())

    def test_the_outcomes_job_needs_every_call(self):
        needs = re.search(r"^  outcomes:\n    needs: \[(.*)\]$", KIT.read_text(), re.M)
        self.assertIsNotNone(needs)
        self.assertEqual(needs.group(1).split(", "), ["landed", *calls()])

    def test_it_runs_where_a_script_the_kit_names_changes(self):
        """Every script the kit's workflows and the actions name, and each
        script those name or import in turn, is a path kit.yml runs on."""
        paths = re.findall(r"^      - (\S+)$", KIT.read_text().split("\njobs:")[0], re.M)
        scripts = ROOT / ".github/scripts"
        texts = [path.read_text() for path in [*(ROOT / ".github/workflows").glob("kit-*.yml"),
                                               *(ROOT / ".github/actions").glob("*/action.yml")]]
        named: set[str] = set()
        while texts:
            text = texts.pop()
            # What a pathspec leaves out of a comparison, as kit-ledger.sh's
            # does a module only the tests read, is no script that is run.
            text = re.sub(r'":\([a-z,]*\bexclude\b[^"]*"', "", text)
            found = set(re.findall(r"\b([\w-]+\.(?:sh|py))\b", text))
            found |= {f"{module}.py" for module in re.findall(r"^import (\w+)$", text, re.M)}
            for name in sorted(found - named):
                if (scripts / name).is_file() and not name.startswith("test_"):
                    named.add(name)
                    texts.append((scripts / name).read_text())
        self.assertIn("kit-run.sh", named)
        self.assertIn("vector_runner.py", named)
        for name in sorted(named):
            with self.subTest(script=name):
                self.assertTrue(any(matches(f".github/scripts/{name}", path) for path in paths))
        for path in ["examples/ci/ts/src/add.ts", ".github/actions/kit-run/action.yml",
                     ".github/workflows/kit-php.yml", ".github/workflows/kit.yml"]:
            self.assertTrue(any(matches(path, pattern) for pattern in paths), path)


class Projects(unittest.TestCase):
    def test_each_twin_directory_breaks_a_tier_kit_yml_calls_it_over(self):
        for language in LANGUAGES:
            for twin in (PROJECTS / "twins" / language).iterdir():
                with self.subTest(language=language, twin=twin.name):
                    self.assertIn(twin.name, TWINS)
            self.assertEqual({twin.name for twin in (PROJECTS / "twins" / language).iterdir()},
                             set(TWINS) - {"secret"})

    def test_each_project_holds_its_vectors_and_the_runner_kit_yml_starts(self):
        for name, given in calls().items():
            if "vectors" not in given["tiers"].split():
                continue
            with self.subTest(call=name):
                project = ROOT / given["working-directory"]
                self.assertTrue(list((project / given["vectors-directory"] / "add").rglob("*.json")))
                self.assertTrue(given["vectors-runner"])

    def test_the_typescript_project_is_on_the_packages_pnpm_and_tools(self):
        packages = json.loads((ROOT / "packages/ts/package.json").read_text())
        project = json.loads((PROJECTS / "ts/package.json").read_text())
        self.assertEqual(project["packageManager"], packages["packageManager"])
        for name, version in project["devDependencies"].items():
            with self.subTest(dependency=name):
                self.assertEqual(version, packages["devDependencies"][name])

    def test_the_php_project_is_on_the_extension_s_phpunit(self):
        tools = json.loads((ROOT / "bindings/php/tests/composer.json").read_text())
        project = json.loads((PROJECTS / "php/composer.json").read_text())
        shared = sorted(set(project["require-dev"]) & set(tools["require-dev"]))
        self.assertIn("phpunit/phpunit", shared)
        for name in shared:
            with self.subTest(dependency=name):
                self.assertEqual(project["require-dev"][name], tools["require-dev"][name])

    def test_the_rust_project_is_a_package_the_root_workspace_excludes(self):
        manifest = (ROOT / "Cargo.toml").read_text()
        self.assertIn('"examples/ci/rust"', re.search(r"^exclude = \[(.*)\]$", manifest, re.M).group(1))
        self.assertNotIn("[workspace]", (PROJECTS / "rust/Cargo.toml").read_text())


@unittest.skipIf(shutil.which("openssl") is None, "openssl makes the twin `secret`'s key")
class Prepare(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        shutil.copy(PROJECTS / "prepare.sh", self.root)
        shutil.copytree(PROJECTS / "twins", self.root / "twins")
        shutil.copytree(PROJECTS / "php", self.root / "php",
                        ignore=shutil.ignore_patterns("vendor", "build", ".git"))

    def prepare(self, *twin: str) -> subprocess.CompletedProcess:
        return subprocess.run(["bash", str(self.root / "prepare.sh"), *twin], cwd=self.root / "php",
                              capture_output=True, text=True, check=False, env={**os.environ, **ISOLATED})

    def history(self) -> str:
        return subprocess.run(["git", "log", "--format=%s", "--name-only"], cwd=self.root / "php",
                              capture_output=True, text=True, check=True, env={**os.environ, **ISOLATED}).stdout

    def test_the_project_as_it_is_is_a_repository_of_one_commit(self):
        self.assertEqual(self.prepare().returncode, 0)
        history = self.history()
        self.assertTrue(history.startswith("the fixture\n"))
        self.assertIn("src/Sum.php", history)

    def test_a_twin_is_laid_over_the_project(self):
        self.assertEqual(self.prepare("typo").returncode, 0)
        self.assertEqual((self.root / "php/src/Sum.php").read_text(),
                         (PROJECTS / "twins/php/typo/src/Sum.php").read_text())
        self.assertTrue(self.history().startswith("the fixture as its twin typo\n"))

    def test_the_twin_secret_holds_a_private_key_made_there(self):
        self.assertEqual(self.prepare("secret").returncode, 0)
        self.assertIn("PRIVATE KEY-----", (self.root / "php/deploy.pem").read_text())
        self.assertIn("deploy.pem", self.history())

    def test_a_twin_the_language_lacks_is_refused(self):
        run = self.prepare("nothing")
        self.assertEqual(run.returncode, 2)
        self.assertIn("php has no twin nothing", run.stderr)
        self.assertFalse((self.root / "php/.git").exists())


if __name__ == "__main__":
    unittest.main()
