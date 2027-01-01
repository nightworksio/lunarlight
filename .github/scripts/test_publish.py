"""What a release publishes a package by: publishes.sh, mirror.sh and
attach.sh: python3 -m unittest discover .github/scripts

mirror.sh writes to a repository made here, and attach.sh asks a gh made here,
which keeps what it is handed."""
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPTS = ROOT / ".github/scripts"
RELEASE = (ROOT / ".github/workflows/release.yml").read_text()
# Each registry, the file its version is read from, that file as a test
# writes it, and the line of it that says the version.
WORKSPACE = '[workspace]\nversion = "9.9.9"\n[workspace.package]\nversion = "{}"\n[a]\nversion = "8.8.8"\n'
SAID = {"go": ("packages/go/version.go", 'const Version = "{}"\n', 0),
        "swift": ("packages/swift/Lunarlight/Version.swift", 'public let version = "{}"\n', 0),
        "maven": ("Cargo.toml", WORKSPACE, 3),
        "crates": ("Cargo.toml", WORKSPACE, 3),
        "npm": ("packages/ts/secret/package.json", '{{\n  "name": "a",\n  "version": "{}",\n  "b": {{ "version": "8.8.8" }}\n}}\n', 2),
        "packagist": ("bindings/php/Cargo.toml", WORKSPACE, 3),
        "pypi": ("bindings/python/pyproject.toml",
                 '[tool.a]\nversion = "9.9.9"\n[project]\nversion = "{}"\n[tool.b]\nversion = "8.8.8"\n', 3)}
# A gh whose release is the directory HELD: an upload copies a file there, and
# SPOILED is a byte an upload adds to it. Each file is attested where
# UNATTESTED is not set.
GH = """#!/usr/bin/env bash
set -euo pipefail
echo "$*" >> "$HELD.called"
if [[ "$1" == attestation ]]; then [[ -z "${UNATTESTED:-}" ]]; exit; fi
if [[ "$2" == download ]]; then cp "$HELD/$5" "$7/"; exit 0; fi
if [[ "$2" == upload ]]; then
  cp "$4" "$HELD/"
  printf '%s' "${SPOILED:-}" >> "$HELD/$(basename "$4")"
  exit 0
fi
{ for each in "$HELD"/*; do
  [[ -f "$each" ]] || continue
  printf '{"name": "%s", "digest": "sha256:%s"}\\n' "$(basename "$each")" "$(shasum -a 256 "$each" | cut -d ' ' -f 1)"
done; } | jq -s '{assets: .}'
"""


# Each secret a job of release.yml is given, by the step that uses it.
SECRETS = {
    ("crates-publish", "crates.py publish"): {"CARGO_REGISTRY_TOKEN"},
    ("npm-publish", "npm.py"): {"NPM_TOKEN"},
    ("packagist-publish", "mirror.sh"): {"PHP_LIBRARY_DEPLOY_KEY", "PHP_EXTENSION_DEPLOY_KEY"},
    ("packagist-publish", "pie.sh"): {"EXT_LUNARLIGHT_RELEASE_TOKEN"},
    ("go-publish", "mirror.sh"): {"GO_MODULE_DEPLOY_KEY"},
    ("swift-publish", "mirror.sh"): {"SWIFT_PACKAGE_DEPLOY_KEY"},
    ("maven-publish", "maven_central.py bundle"): {"MAVEN_SIGNING_KEY", "MAVEN_SIGNING_PASSPHRASE"},
    ("maven-publish", "maven_central.py upload"): {"MAVEN_CENTRAL_USERNAME", "MAVEN_CENTRAL_PASSWORD"},
}


class Workflow(unittest.TestCase):
    def test_a_secret_reaches_the_step_that_uses_it_alone(self):
        found = {}
        for name, body in re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", RELEASE.split("\njobs:\n", 1)[1]):
            for part in re.split(r"(?m)^      - ", body):
                if given := set(re.findall(r"secrets\.(\w+)", part)):
                    step = re.search(r"run: \.github/scripts/(\S+(?: [a-z]+$)?)", part, re.M).group(1)
                    # Each step is given one secret, or the two that go together.
                    self.assertLessEqual(len(given), 2, f"{name}: {step}")
                    found.setdefault((name, step), set()).update(given)
                    self.assertIn("if: steps.gate.outputs.publish == 'yes'\n", part)
                    self.assertIn(f"    environment: {name.removesuffix('-publish')}\n", body)
        self.assertEqual(found, SECRETS)
        self.assertNotIn("secrets[", RELEASE)
        self.assertNotIn("toJSON(secrets", RELEASE)

    def test_no_run_of_a_pull_request_is_given_one(self):
        self.assertNotRegex(RELEASE, r"(?m)^  (pull_request|pull_request_target|workflow_call|push):")
        names = {name for given in SECRETS.values() for name in given}
        for path in (ROOT / ".github").rglob("*.yml"):
            if path.name != "release.yml":
                with self.subTest(path=path.name):
                    self.assertEqual({name for name in names if name in path.read_text()}, set())

    # Each text that says how the JVM packages are had.
    JVM = (".docs/guides/publishing.md", ".docs/start/other-languages.md", "packages/jvm/README.md",
           ".github/site/vocabulary.json")

    def test_the_train_names_every_registry_there_is_a_job_for_but_one_that_is_held_and_said_to_be(self):
        named = re.search(r"(?m)^      registries: (.+)$", (ROOT / ".github/workflows/train.yml").read_text()).group(1)
        jobs = set(re.findall(r"inputs\.registries\), ' (\w+) '\)", RELEASE))
        self.assertEqual(jobs, {"crates", "npm", "packagist", "pypi", "go", "swift", "maven"})
        # The owner's answers: a release publishes to every one (2026-12-31),
        # and Maven Central is held until Sonatype has answered (2027-01-01).
        held = jobs - set(named.split())
        self.assertLessEqual(set(named.split()), jobs)
        self.assertLessEqual(held, {"maven"})
        for path in self.JVM:
            with self.subTest(path=path):
                said = "not on Maven Central" in " ".join((ROOT / path).read_text().split())
                self.assertEqual(said, "maven" in held, "says otherwise than train.yml's registries")

    def test_what_maven_central_would_take_is_built_every_night_all_the_same(self):
        package = self.jobs()["maven-package"]
        self.assertIn("    if: ${{ !startsWith(inputs.tag, 'check-v') }}\n", package)
        self.assertRegex(RELEASE, r"(?m)^  schedule:$")

    def test_each_registry_s_job_publishes_only_past_its_gate_and_in_its_environment(self):
        jobs = dict(re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", RELEASE.split("\njobs:\n", 1)[1]))
        for registry in ("crates", "npm", "packagist", "go", "swift", "maven"):
            with self.subTest(registry=registry):
                body = jobs[f"{registry}-publish"]
                self.assertIn(f"' {registry} '", body)
                self.assertIn(f"    environment: {registry}\n", body)
                self.assertIn(f"run: .github/scripts/publishes.sh {registry}\n", body)
                steps = re.split(r"(?m)^      - ", body)[1:]
                gate = next(index for index, step in enumerate(steps) if "id: gate" in step)
                for step in steps[gate + 1:]:
                    self.assertIn("if: steps.gate.outputs.publish == 'yes'\n", step)
        pypi = jobs["pypi"]
        self.assertIn("environment: pypi-${{ matrix.package }}", pypi)
        self.assertIn("run: .github/scripts/publishes.sh pypi\n", pypi)
        self.assertNotIn("Do Not Upload", RELEASE)

    def test_the_crates_are_built_where_no_secret_is_and_uploaded_where_nothing_is_built(self):
        jobs = dict(re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", RELEASE.split("\njobs:\n", 1)[1]))
        verify, publish = jobs["crates-verify"], jobs["crates-publish"]
        self.assertIn("run: .github/scripts/crates.py verify\n", verify)
        for held in ("secrets.", "environment:", "id-token", "write"):
            self.assertNotIn(held, verify)
        self.assertIn("needs: [ref, built, ", publish)
        runs = re.findall(r"(?m)^      (?:- |  )run: (.+)$", publish)
        self.assertEqual(runs, [".github/scripts/approved.py crates crates-publish",
                                ".github/scripts/publishes.sh crates", ".github/scripts/crates.py publish"])
        self.assertNotIn("uses: ./", publish)

    def jobs(self) -> dict[str, str]:
        return dict(re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", RELEASE.split("\njobs:\n", 1)[1]))

    def needs(self, name: str) -> set[str]:
        return set(re.search(r"(?m)^    needs: (.+)$", self.jobs()[name]).group(1).strip("[]").split(", "))

    LEGS = ("crates-publish", "crates-second", "crates-third", "crates-fourth", "crates-fifth", "crates-sixth")

    def test_nothing_is_published_before_everything_is_built(self):
        publishing = {"npm-publish", "packagist-publish", "swift-publish", "pypi", "go-publish", "maven-publish",
                      *self.LEGS}
        builds = set(self.jobs()) - publishing - {"ref", "built", "lasting", "site", "sbom", "swift-linux"}
        self.assertEqual(self.needs("built"), {"ref", *builds})
        # swift-linux by the package made of it.
        self.assertIn("swift-linux", self.needs("swift-package"))
        for name in ("npm-publish", "packagist-publish", "swift-publish", "pypi", "crates-publish"):
            self.assertIn("built", self.needs(name))

    def test_what_a_registry_keeps_for_good_is_published_last(self):
        self.assertLessEqual({"npm-publish", "packagist-publish", "swift-publish"}, self.needs("crates-publish"))
        self.assertEqual(self.needs("lasting"),
                         {"ref", "built", "npm-publish", "packagist-publish", "swift-publish", "pypi", *self.LEGS})
        for name in ("go-publish", "maven-publish"):
            self.assertIn("lasting", self.needs(name))
            self.assertIn("needs.lasting.result == 'success'", self.jobs()[name])
        # One passed over, as its registry was not asked, stops none after
        # it; one that failed does.
        for name in ("lasting", "go-publish", "maven-publish", *self.LEGS):
            self.assertIn("    if: ${{ !cancelled() && !failure() && ", self.jobs()[name])

    def test_crates_io_is_gone_on_with_by_itself_while_a_job_left_some(self):
        jobs = self.jobs()
        for before, name in zip(self.LEGS, self.LEGS[1:], strict=False):
            with self.subTest(job=name):
                self.assertIn(f"needs.{before}.outputs.left == 'yes'", jobs[name])
                for line in (f"needs: [ref, {before}]", "environment: crates-more", "steps: *crates-steps",
                             "outputs: *crates-outputs"):
                    self.assertIn(f"    {line}\n", jobs[name])
                self.assertRegex(jobs[name], r"(?m)^    permissions: (\*crates-more-permissions$|"
                                             r"&crates-more-permissions\n      contents: read\n      actions: read$)")
        # Five crates at once and one each ten minutes, in the time the jobs
        # have, with a job's worth to spare for a runner that is waited for.
        minutes = int(re.search(r'DEADLINE: "(\d+)"', jobs[self.LEGS[0]]).group(1))
        limit = int(re.search(r"timeout-minutes: (\d+)", jobs[self.LEGS[0]]).group(1))
        self.assertLess(minutes, limit)
        members = len(list((ROOT / "crates").glob("*/Cargo.toml")))
        self.assertLess((members - 5) * 10, len(self.LEGS) * minutes)
        self.assertIn("LEFT: ${{ needs.crates-sixth.outputs.left }}", jobs["lasting"])

    def test_the_environment_that_asks_nobody_is_held_to_the_first_job_s_approval(self):
        jobs = self.jobs()
        self.assertEqual({name for name, body in jobs.items() if "environment: crates-more\n" in body},
                         set(self.LEGS[1:]))
        first = jobs[self.LEGS[0]]
        self.assertIn("    environment: crates\n", first)
        steps = first[first.index("    steps: &crates-steps\n"):]
        self.assertLess(steps.index("run: .github/scripts/approved.py crates crates-publish\n"),
                        steps.index("secrets."))
        # It is a step that always runs, and its failure ends the job.
        step = re.search(r"(?ms)^      - run: \.github/scripts/approved\.py.*?(?=^      - )", steps).group(0)
        self.assertNotIn("if:", step)
        self.assertNotIn("continue-on-error", first)

    def test_a_release_goes_on_for_maven_alone(self):
        # Asked for alone, every other registry is passed over, which stops
        # neither the job before it nor it.
        jobs = self.jobs()
        for name in ("npm-publish", "packagist-publish", "swift-publish", "pypi", "crates-publish", "go-publish"):
            self.assertIn("contains(format(' {0} ', inputs.registries), ' ", jobs[name])
        for name, body in jobs.items():
            if name != "maven-publish":
                self.assertNotIn("maven-publish", re.search(r"(?m)^    needs: .+$|\Z", body).group(0))

    def test_nothing_a_release_holds_is_ever_replaced(self):
        for path in [ROOT / ".github/workflows/release.yml", *SCRIPTS.glob("*.sh")]:
            with self.subTest(path=path.name):
                text = re.sub(r"(?m)^ *#.*$", "", path.read_text())
                self.assertNotIn("--clobber", text)

    def test_a_version_pypi_holds_is_held_to_its_hash_by_uv(self):
        # uv publish compares a file the index lists with its own by hash,
        # and fails where they differ, only where it is told where to look.
        self.assertIn("run: uv publish --trusted-publishing always --check-url https://pypi.org/simple/ ", RELEASE)

    def test_each_file_attached_once_is_attested_by_the_job_that_attaches_it(self):
        found = set()
        for name, body in self.jobs().items():
            if "attach.sh --once" in body or "release.sh" in body:
                found.add(name)
                self.assertIn("uses: actions/attest-build-provenance@", body, name)
        self.assertEqual(found, {"ext", "wasm", "bundle", "sbom", "site"})

    def test_each_python_distribution_is_uploaded_by_a_job_and_none_says_it_may_not_be(self):
        listed = re.search(r"(?m)^        package: \[(.+)\]$", RELEASE).group(1).split(", ")
        packages = sorted(path.parent.name for path in (ROOT / "packages/python").glob("*/pyproject.toml"))
        self.assertEqual(sorted(listed), sorted(["native", *packages]))
        for path in [ROOT / "bindings/python/pyproject.toml",
                     *[(ROOT / "packages/python" / name / "pyproject.toml") for name in packages]]:
            with self.subTest(path=str(path.relative_to(ROOT))):
                self.assertNotIn("Private ::", path.read_text())


class Scratch(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = pathlib.Path(temporary.name).resolve()

    def ran(self, script, *arguments, **variables) -> subprocess.CompletedProcess:
        kept = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        kept |= {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull, **variables}
        return subprocess.run([str(script), *map(str, arguments)], env=kept, capture_output=True, text=True,
                              check=False)


class Publishes(Scratch):
    def asked(self, registry: str, version: str, tag: str, module: str = "example.com/a"):
        (self.top / ".github/scripts").mkdir(parents=True, exist_ok=True)
        script = shutil.copy(SCRIPTS / "publishes.sh", self.top / ".github/scripts")
        for path, text, _ in SAID.values():
            (self.top / path).parent.mkdir(parents=True, exist_ok=True)
            (self.top / path).write_text(text.format(version))
        (self.top / "packages/go/go.mod").write_text(f"module {module}\n\ngo 1.26\n")
        output = self.top / "output"
        output.write_text("")
        return self.ran(script, registry, TAG=tag, GITHUB_OUTPUT=str(output)), output.read_text()

    def test_a_release_publishes_the_version_its_packages_say(self):
        for registry in SAID:
            with self.subTest(registry=registry):
                ran, output = self.asked(registry, "0.1.0", "v0.1.0")
                self.assertEqual((ran.returncode, output), (0, "publish=yes\nversion=0.1.0\n"), ran.stderr)

    def test_a_release_candidate_is_published_as_a_release_is(self):
        for registry in SAID:
            with self.subTest(registry=registry):
                ran, output = self.asked(registry, "0.1.0-rc.1", "v0.1.0-rc.1")
                self.assertEqual((ran.returncode, output), (0, "publish=yes\nversion=0.1.0-rc.1\n"), ran.stderr)
                for version in ("0.1.0-rc.0", "0.1.0-rc1", "0.1.0-beta.1"):
                    self.assertEqual(self.asked(registry, version, f"v{version}")[0].returncode, 1)
                self.assertEqual(self.asked(registry, "0.1.0", "v0.1.0-rc.1")[0].returncode, 1)

    def test_nothing_is_published_before_0_1_0(self):
        for registry in SAID:
            with self.subTest(registry=registry):
                ran, output = self.asked(registry, "0.0.0", "v0.0.7")
                self.assertEqual((ran.returncode, output), (0, "publish=\n"), ran.stderr)

    def test_a_tag_of_another_version_and_a_version_that_is_none_are_refused(self):
        for registry, (path, _, _) in SAID.items():
            for version, tag in (("0.1.0", "v0.1.1"), ("0.1.0", "0.1.0"), ("0.1", "v0.1"), ("", "v")):
                with self.subTest(registry=registry, version=version, tag=tag):
                    ran, output = self.asked(registry, version, tag)
                    self.assertEqual((ran.returncode, output), (1, ""))
                    self.assertIn(path, ran.stderr)
        self.assertEqual(self.asked("pie", "0.1.0", "v0.1.0")[0].returncode, 2)

    def test_a_go_module_of_a_second_major_version_says_so_in_its_path(self):
        self.assertEqual(self.asked("go", "2.0.0", "v2.0.0")[0].returncode, 1)
        self.assertEqual(self.asked("go", "2.0.0", "v2.0.0", "example.com/a/v2")[0].returncode, 0)
        self.assertEqual(self.asked("swift", "2.0.0", "v2.0.0")[0].returncode, 0)

    def test_the_files_the_versions_are_read_from_say_one(self):
        for registry, (path, text, said) in SAID.items():
            with self.subTest(registry=registry):
                line = re.escape(text.splitlines()[said]).replace(r"\{\}", r"\d+\.\d+\.\d+(-rc\.\d+)?")
                self.assertRegex((ROOT / path).read_text(), f"(?m)^{line}$")


class Mirror(Scratch):
    def setUp(self):
        super().setUp()
        self.remote = self.top / "lunarlight-swift.git"
        self.git("init", "--quiet", "--bare", "--initial-branch=main", self.remote)
        self.package = self.top / "package"
        self.package.mkdir()
        self.write({"Package.swift": "one", ".gitignore": "ignored\n", "ignored": "kept"})

    def git(self, *arguments) -> str:
        return subprocess.run(["git", *map(str, arguments)], check=True, capture_output=True, text=True).stdout

    def write(self, files: dict[str, str]):
        for name, text in files.items():
            (self.package / name).write_text(text)

    def mirrored(self, tag: str, repository: str = "lunarlight-swift", **variables):
        return self.ran(SCRIPTS / "mirror.sh", self.package, repository, tag,
                        **{"KEY": "a key", "MIRRORS": str(self.top), **variables})

    def held(self, at: str) -> list[str]:
        return self.git("-C", self.remote, "ls-tree", "-r", "--name-only", at).split()

    def test_the_repository_holds_the_package_and_nothing_of_the_one_before(self):
        self.write({"Old.swift": "old"})
        self.assertEqual(self.mirrored("0.1.0").returncode, 0)
        (self.package / "Old.swift").unlink()
        self.write({"Package.swift": "two"})
        ran = self.mirrored("0.2.0")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(self.held("0.1.0"), [".gitignore", "Old.swift", "Package.swift", "ignored"])
        self.assertEqual(self.held("0.2.0"), [".gitignore", "Package.swift", "ignored"])
        self.assertEqual(self.git("-C", self.remote, "log", "--format=%s", "main").splitlines(),
                         ["lunarlight-swift 0.2.0", "lunarlight-swift 0.1.0"])

    def test_a_tag_is_written_once(self):
        self.assertEqual(self.mirrored("0.1.0").returncode, 0)
        again = self.mirrored("0.1.0")
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertIn("already", again.stdout)
        before = self.git("-C", self.remote, "rev-parse", "main", "0.1.0")
        self.write({"Package.swift": "another"})
        refused = self.mirrored("0.1.0")
        self.assertEqual(refused.returncode, 1)
        self.assertIn("written once", refused.stderr)
        self.assertEqual(self.git("-C", self.remote, "rev-parse", "main", "0.1.0"), before)

    def test_main_and_the_tag_are_pushed_together_or_not_at_all(self):
        self.assertEqual(self.mirrored("0.1.0").returncode, 0)
        before = self.git("-C", self.remote, "rev-parse", "main")
        hook = self.remote / "hooks/update"
        hook.parent.mkdir(exist_ok=True)
        hook.write_text('#!/bin/sh\ncase "$1" in refs/tags/*) exit 1 ;; esac\n')
        hook.chmod(0o755)
        self.write({"Package.swift": "two"})
        self.assertNotEqual(self.mirrored("0.2.0").returncode, 0)
        self.assertEqual(self.git("-C", self.remote, "rev-parse", "main"), before)

    def test_a_dry_run_says_each_file_and_needs_no_key(self):
        ran = self.mirrored("0.1.0", DRY_RUN="1", KEY="", MIRRORS="/nowhere")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("nightworksio/lunarlight-swift at 0.1.0", ran.stdout)
        self.assertEqual([line.split()[1] for line in ran.stdout.splitlines()[1:]],
                         [".gitignore", "Package.swift", "ignored"])
        self.assertEqual(self.git("-C", self.remote, "for-each-ref"), "")

    def test_a_key_is_needed_and_never_printed_or_kept(self):
        self.assertNotEqual(self.mirrored("0.1.0", KEY="").returncode, 0)
        scratch = self.top / "scratch"
        scratch.mkdir()
        for tag, spoiled in (("0.1.0", False), ("0.2.0", True)):
            if spoiled:
                shutil.rmtree(self.remote)
            ran = self.mirrored(tag, KEY="a-key-of-its-own", TMPDIR=str(scratch))
            self.assertEqual(ran.returncode != 0, spoiled)
            self.assertNotIn("a-key-of-its-own", ran.stdout + ran.stderr)
            self.assertEqual(list(scratch.iterdir()), [])

    def test_only_a_repository_of_a_package_is_written(self):
        self.assertEqual(self.mirrored("0.1.0", "lunarlight").returncode, 2)
        for repository in ("lunarlight-go", "lunarlight-php", "ext-lunarlight"):
            with self.subTest(repository=repository):
                self.git("init", "--quiet", "--bare", "--initial-branch=main", self.top / f"{repository}.git")
                ran = self.mirrored("v0.1.0", repository)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertIn(f"{repository} is written at v0.1.0", ran.stdout)


class Attach(Scratch):
    def setUp(self):
        super().setUp()
        (self.top / "bin").mkdir()
        (self.top / "bin/gh").write_text(GH)
        (self.top / "bin/gh").chmod(0o755)
        self.held = self.top / "held"
        self.held.mkdir()
        self.file = self.top / "a.zip"
        self.file.write_bytes(b"one")

    def attached(self, *files, **variables):
        return self.ran(SCRIPTS / "attach.sh", *files, TAG="v0.1.0", HELD=str(self.held),
                        PATH=f"{self.top / 'bin'}{os.pathsep}{os.environ['PATH']}", **variables)

    def test_a_file_is_attached_once_and_held_to_what_is_served(self):
        for _ in range(2):
            ran = self.attached(self.file)
            self.assertEqual(ran.returncode, 0, ran.stderr)
            self.assertIn(hashlib.sha256(b"one").hexdigest(), ran.stdout)
        called = (self.top / "held.called").read_text()
        self.assertEqual(called.count("release upload v0.1.0"), 1)
        self.assertNotIn("--clobber", called)

    def test_another_file_of_the_name_is_never_replaced(self):
        (self.held / "a.zip").write_bytes(b"another")
        ran = self.attached(self.file)
        self.assertEqual(ran.returncode, 1)
        self.assertIn("serves a.zip as sha256:", ran.stderr)
        self.assertEqual((self.held / "a.zip").read_bytes(), b"another")

    def test_a_file_attached_once_is_left_as_it_was_first_released(self):
        self.assertEqual(self.attached("--once", self.file).returncode, 0)
        self.file.write_bytes(b"built again")
        ran = self.attached("--once", self.file)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("so it is left", ran.stdout)
        self.assertIn(" --signer-workflow nightworksio/lunarlight/.github/workflows/release.yml --source-ref "
                      "refs/tags/v0.1.0", (self.top / "held.called").read_text())
        self.assertEqual((self.held / "a.zip").read_bytes(), b"one")
        self.assertEqual(self.attached("--once").returncode, 2)
        ran = self.attached("--once", self.file, UNATTESTED="1")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("release.yml did not attest", ran.stderr)

    def test_a_file_that_is_served_otherwise_than_it_was_sent_is_refused(self):
        self.assertEqual(self.attached(self.file, SPOILED="x").returncode, 1)
        self.assertEqual(self.attached().returncode, 2)


# A gh whose release is HELD where HELD/released is there, as made by
# `release create`; it says how it was called, and for which repository. An
# attestation is verified but for the archive UNATTESTED names.
RELEASED = GH.replace('echo "$*" >> "$HELD.called"\n', """echo "${GH_REPO:-} $*" >> "$HELD.called"
if [[ "$1" == attestation ]]; then [[ "$3" != *"${UNATTESTED:-none}" ]]; exit; fi
if [[ "$2" == view && "$#" -eq 3 && ! -e "$HELD/released" ]]; then exit 1; fi
if [[ "$2" == create ]]; then touch "$HELD/released"; exit 0; fi
""")
# What the ext job's matrix builds, as PIE names each archive by its
# machine, its C library and whether its PHP is built with threads.
PLATFORMS = {"ubuntu-latest": "x86_64-linux-glibc", "ubuntu-24.04-arm": "arm64-linux-glibc",
             "macos-latest": "arm64-darwin-bsdlibc"}


def built(tag: str) -> list[str]:
    ext = dict(re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", RELEASE.split("\njobs:\n", 1)[1]))["ext"]
    php = json.loads(re.search(r"(?m)^        php: (.+)$", ext).group(1))
    systems = re.search(r"(?m)^        os: \[(.+)\]$", ext).group(1).split(", ")
    modes = re.search(r"(?m)^        ts: \[(.+)\]$", ext).group(1).split(", ")
    left = set(re.findall(r"(?m)^          - os: (\S+)\n            ts: (\S+)$", ext))
    return sorted(f"php_lunarlight-{tag}_php{version}-{PLATFORMS[system]}{'-zts' if mode == 'zts' else ''}.zip"
                  for version in php for system in systems for mode in modes if (system, mode) not in left)


class Pie(Scratch):
    def setUp(self):
        super().setUp()
        (self.top / "bin").mkdir()
        (self.top / "bin/gh").write_text(RELEASED)
        (self.top / "bin/gh").chmod(0o755)
        self.held = self.top / "held"
        self.held.mkdir()
        self.zips = self.top / "zips"
        self.zips.mkdir()
        self.zipped("v0.1.0")

    def zipped(self, tag: str):
        for name in built(tag):
            (self.zips / name).write_bytes(name.encode())

    def pie(self, what, directory, **variables):
        return self.ran(SCRIPTS / "pie.sh", what, directory,
                        **{"TAG": "v0.1.0", "HELD": str(self.held),
                           "PATH": f"{self.top / 'bin'}{os.pathsep}{os.environ['PATH']}", **variables})

    def called(self) -> list[str]:
        return (self.top / "held.called").read_text().splitlines()

    def test_every_archive_the_ext_job_builds_is_verified_as_release_yml_s_at_the_tag(self):
        self.assertEqual(len(built("v0.1.0")), 10)
        ran = self.pie("verify", self.zips, GITHUB_REPOSITORY="nightworksio/lunarlight")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        verified = [line for line in self.called() if " attestation verify " in line]
        self.assertEqual(len(verified), 10)
        for line in verified:
            self.assertIn(" --repo nightworksio/lunarlight --signer-workflow "
                          "nightworksio/lunarlight/.github/workflows/release.yml --source-ref refs/tags/v0.1.0", line)

    def test_an_archive_without_its_attestation_or_a_set_of_other_files_is_refused(self):
        unattested = built("v0.1.0")[3]
        self.assertEqual(self.pie("verify", self.zips, UNATTESTED=unattested).returncode, 1)
        (self.zips / "php_lunarlight-v0.1.0_php8.6-x86_64-linux-glibc.zip").write_text("another")
        extra = self.pie("verify", self.zips)
        self.assertEqual(extra.returncode, 1)
        self.assertIn("holds other files than the archives a release builds", extra.stderr)
        for path in self.zips.iterdir():
            path.unlink()
        (self.zips / built("v0.1.0")[0]).write_text("one")
        self.assertEqual(self.pie("verify", self.zips).returncode, 1)

    def test_the_extension_s_repository_has_a_release_with_every_archive_once(self):
        for _ in range(2):
            ran = self.pie("release", self.zips)
            self.assertEqual(ran.returncode, 0, ran.stderr)
        called = self.called()
        self.assertTrue(all(line.startswith("nightworksio/ext-lunarlight release ") for line in called))
        self.assertEqual(sum(" release create v0.1.0 --verify-tag " in line for line in called), 1)
        self.assertEqual(sum(" release upload v0.1.0 " in line for line in called), 10)
        self.assertEqual(sorted(path.name for path in self.held.iterdir() if path.suffix == ".zip"), built("v0.1.0"))

    def test_a_candidate_s_release_is_a_pre_release_there_and_no_other_is(self):
        self.assertEqual(self.pie("release", self.zips).returncode, 0)
        self.assertFalse(any("--prerelease" in line for line in self.called()))
        (self.held / "released").unlink()
        for path in self.zips.iterdir():
            path.unlink()
        self.zipped("v0.1.0-rc.1")
        ran = self.pie("release", self.zips, TAG="v0.1.0-rc.1")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(any(" release create v0.1.0-rc.1 --verify-tag --prerelease " in line for line in self.called()))

    def test_a_release_lacking_an_archive_is_not_made(self):
        (self.zips / built("v0.1.0")[0]).unlink()
        self.assertNotEqual(self.pie("release", self.zips).returncode, 0)
        self.assertEqual(self.pie("publish", self.zips).returncode, 2)

    def test_the_archives_come_from_this_run_never_from_a_release(self):
        jobs = dict(re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", RELEASE.split("\njobs:\n", 1)[1]))
        # The site's job reads back what the release holds, to list it; none
        # that publishes takes an archive from a release.
        for name, job in jobs.items():
            if name != "site":
                self.assertNotIn("release download", job, name)
        self.assertIn("release download", jobs["site"])
        self.assertIn("name: ext-${{ matrix.php }}-${{ matrix.os }}-${{ matrix.ts }}", jobs["ext"])
        self.assertIn("pattern: ext-*", jobs["packagist-publish"])
        steps = jobs["packagist-publish"]
        self.assertLess(steps.index("pie.sh verify"), steps.index("pie.sh release"))


class Packagist(Scratch):
    def test_each_package_is_its_tracked_files_with_its_manifest_at_the_root_and_its_licences(self):
        ran = self.ran(SCRIPTS / "packagist.sh", self.top)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        tracked = subprocess.run(["git", "-C", str(ROOT / "packages/php/lunarlight"), "ls-files"], check=True,
                                 capture_output=True, text=True).stdout.split()
        carried = ["LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md"]
        library = sorted(str(path.relative_to(self.top / "lunarlight-php"))
                         for path in (self.top / "lunarlight-php").rglob("*") if path.is_file())
        self.assertEqual(library, sorted(tracked + carried))
        self.assertEqual(sorted(path.name for path in (self.top / "ext-lunarlight").iterdir()),
                         sorted(["README.md", "composer.json", *carried]))
        for package, name in (("lunarlight-php", "nightworksio/lunarlight"), ("ext-lunarlight", "nightworksio/ext-lunarlight")):
            with self.subTest(package=package):
                manifest = json.loads((self.top / package / "composer.json").read_text())
                self.assertEqual(manifest["name"], name)
                self.assertNotIn("version", manifest, "Packagist takes a version from the tag alone")
        extension = json.loads((ROOT / "bindings/php/composer.json").read_text())
        self.assertEqual(extension["php-ext"]["download-url-method"], ["pre-packaged-binary"])


if __name__ == "__main__":
    unittest.main()
