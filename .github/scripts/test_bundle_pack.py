"""How @nightworksio/lunarlight-auth and -web reach a release:
python3 -m unittest discover .github/scripts

bindings/wasm/bundle-pack.sh packs a package made here, and refuses one that
is not whole. bundle.sh is asked for what it builds, never let to build: it
takes a bundle and a version, and nothing that tags. release.sh runs over
scripts made here that write down what they are asked, so the version it
builds a bundle at, and whether it attaches it, are read without a build.
release.yml is read for the job that builds the bundles from the tag and
attests what it built."""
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
PACK = "bindings/wasm/bundle-pack.sh"
BUNDLE = "bindings/wasm/bundle.sh"
RELEASE = (ROOT / ".github/workflows/release.yml").read_text()
CARRIED = ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md", "NOTICE-THIRD-PARTY.txt")


def needs(*commands: str):
    missing = [command for command in commands if shutil.which(command) is None]
    return unittest.skipIf(missing, f"needs {', '.join(missing)}")


class Scratch(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = pathlib.Path(temporary.name).resolve()

    def copied(self, *paths: str) -> None:
        for path in paths:
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / path, self.root / path)

    def ran(self, *command: str, **variables: str) -> subprocess.CompletedProcess:
        kept = {name: value for name, value in os.environ.items()
                if name not in ("TAG", "DRY_RUN", "GITHUB_OUTPUT", "GH_TOKEN")}
        return subprocess.run(command, cwd=self.root, env={**kept, **variables}, capture_output=True,
                              text=True, check=False)


@needs("node", "npm")
class Pack(Scratch):
    def setUp(self):
        super().setUp()
        self.copied(PACK)

    def package(self, name: str = "@nightworksio/lunarlight-web", version: str = "0.2.0",
                carried: tuple[str, ...] = CARRIED, **manifest) -> pathlib.Path:
        """A whole package in built/, its SHA256SUMS naming each file."""
        package = self.root / "built"
        shutil.rmtree(package, ignore_errors=True)
        (package / "dist").mkdir(parents=True)
        (package / "package.json").write_text(json.dumps({"name": name, "version": version, **manifest}) + "\n")
        (package / "dist/index.js").write_text("export {};\n")
        for each in carried:
            (package / each).write_text(f"{each}\n")
        self.summed(package)
        return package

    def summed(self, package: pathlib.Path) -> None:
        files = sorted(str(path.relative_to(package)) for path in package.rglob("*")
                       if path.is_file() and path.name != "SHA256SUMS")
        (package / "SHA256SUMS").write_text("".join(
            f"{hashlib.sha256((package / file).read_bytes()).hexdigest()}  {file}\n" for file in files))

    def packed(self, *arguments: str) -> subprocess.CompletedProcess:
        return self.ran(PACK, *arguments)

    def refused(self, why: str, *arguments: str) -> None:
        done = self.packed(*arguments)
        self.assertNotEqual(done.returncode, 0, done.stdout)
        self.assertIn(why, done.stderr)
        self.assertFalse(list(self.root.glob("target/**/*.tgz")))

    def test_a_whole_package_is_packed_with_its_sum_and_integrity(self):
        self.package()
        done = self.packed("web", "built", "0.2.0")
        self.assertEqual(done.returncode, 0, done.stderr)
        tarball = self.root / done.stdout.strip()
        self.assertEqual(tarball.name, "nightworksio-lunarlight-web-0.2.0.tgz")
        self.assertEqual(tarball.with_name(tarball.name + ".sha256").read_text(),
                         f"{hashlib.sha256(tarball.read_bytes()).hexdigest()}  {tarball.name}\n")
        self.assertTrue(tarball.with_name(tarball.name + ".integrity").read_text().startswith("sha512-"))

    def test_without_a_version_the_package_is_packed_as_it_says(self):
        self.package(version="0.0.0")
        done = self.packed("web", "built")
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_a_package_of_another_version_or_bundle_is_refused(self):
        self.package()
        self.refused("not 0.3.0", "web", "built", "0.3.0")
        self.refused("not @nightworksio/lunarlight-auth", "auth", "built", "0.2.0")
        self.refused("is no version", "web", "built", "v0.2.0")

    def test_a_package_that_needs_another_or_runs_a_script_is_refused(self):
        self.package(dependencies={"left-pad": "1.0.0"})
        self.refused("the package has dependencies", "web", "built")
        self.package(scripts={"postinstall": "true"})
        self.refused("the package has scripts", "web", "built")

    def test_a_package_without_a_licence_or_the_notice_is_refused(self):
        for name in CARRIED:
            with self.subTest(name=name):
                self.package(carried=tuple(other for other in CARRIED if other != name))
                self.refused(f"the package holds no {name}", "web", "built")

    def test_a_file_sha256sums_does_not_hold_to_is_refused(self):
        package = self.package()
        (package / "dist/index.js").write_text("export const spoiled = 1;\n")
        self.refused("the sum of dist/index.js is not the one SHA256SUMS names", "web", "built")
        package = self.package()
        (package / "dist/extra.js").write_text("export {};\n")
        self.refused("SHA256SUMS does not name dist/extra.js", "web", "built")
        package = self.package()
        (package / "dist/index.js").unlink()
        self.refused("SHA256SUMS names dist/index.js", "web", "built")
        package = self.package()
        (package / "SHA256SUMS").unlink()
        self.refused("the package holds no SHA256SUMS", "web", "built")

    def test_what_is_no_bundle_or_no_directory_is_refused(self):
        self.package()
        self.refused("usage", "lunarlight", "built")
        self.refused("usage", "web")
        self.refused("usage", "web", "built", "0.2.0", "more")
        self.refused("there is no directory", "web", "elsewhere")


class Bundle(Scratch):
    """bundle.sh refuses what it does not take before it builds anything:
    the scratch tree holds no build.sh, so a call that got past the
    arguments would fail otherwise."""

    def setUp(self):
        super().setUp()
        self.copied(BUNDLE)

    def refused(self, why: str, *arguments: str) -> None:
        done = self.ran(BUNDLE, *arguments)
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn(why, done.stderr)

    def test_it_takes_a_bundle_and_a_version_and_nothing_that_tags(self):
        self.refused("usage: bundle.sh <auth|web> [<version>]", "auth", "--commit", "auth-v0.1.0")
        self.refused('"--commit" is no version', "auth", "--commit")
        self.refused('"v0.1.0" is no version', "web", "v0.1.0")
        self.refused("usage", "lunarlight")

    def test_it_makes_no_commit_and_no_tag(self):
        script = (ROOT / BUNDLE).read_text()
        code = "\n".join(line for line in script.splitlines() if not line.lstrip().startswith("#"))
        for git in ("git ", "commit-tree", "write-tree", "GIT_INDEX_FILE"):
            self.assertNotIn(git, code)

    def test_no_workflow_or_script_publishes_a_bundle_from_a_tag_of_its_own(self):
        self.assertFalse((ROOT / ".github/allowed_signers").exists())
        for path in [*(ROOT / ".github/workflows").glob("*.yml"), *(ROOT / "bindings/wasm").glob("*.sh")]:
            with self.subTest(path=path.name):
                text = path.read_text()
                self.assertNotRegex(text, r"(auth|web)-v<version>|--commit")
                self.assertNotRegex(path.name, r"^(auth|web|bundle)-publish\.")


class Release(Scratch):
    """release.sh over a bundle.sh, bundle-pack.sh, licences.py and attach.sh
    that each write down what they were asked in `called`."""

    def setUp(self):
        super().setUp()
        self.copied(".github/scripts/release.sh")
        self.called = self.root / "called"
        stubs = {
            BUNDLE: 'echo "bundle.sh $*" >> called; echo target/lunarlight-$1',
            PACK: 'echo "bundle-pack.sh $*" >> called; echo target/lunarlight-$1-pack/$1.tgz',
            ".github/scripts/licences.py": 'echo "licences.py $*" >> called',
            ".github/scripts/attach.sh": 'echo "attach.sh $*" >> called',
        }
        for path, body in stubs.items():
            stub = self.root / path
            stub.parent.mkdir(parents=True, exist_ok=True)
            stub.write_text(f"#!/usr/bin/env bash\nset -euo pipefail\n{body}\n")
            stub.chmod(0o755)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        (self.bin / "gh").write_text('#!/usr/bin/env bash\necho "gh $*" >> called\n')
        (self.bin / "gh").chmod(0o755)

    def released(self, what: str, **variables: str) -> tuple[subprocess.CompletedProcess, list[str]]:
        output = self.root / "output"
        output.write_text("")
        done = self.ran(".github/scripts/release.sh", what, GITHUB_OUTPUT=str(output),
                        RUNNER_TEMP=str(self.root / "temp"),
                        PATH=f"{self.bin}{os.pathsep}{os.environ['PATH']}", **variables)
        called = self.called.read_text().splitlines() if self.called.exists() else []
        self.called.unlink(missing_ok=True)
        return done, called

    def test_a_release_builds_each_bundle_at_its_version_and_attaches_it_once(self):
        for bundle in ("auth", "web"):
            with self.subTest(bundle=bundle):
                done, called = self.released(bundle, TAG="v0.2.0")
                self.assertEqual(done.returncode, 0, done.stderr)
                archive = f"target/lunarlight-{bundle}-pack/{bundle}.tgz"
                self.assertEqual(called, [
                    f"bundle.sh {bundle} 0.2.0",
                    f"bundle-pack.sh {bundle} target/lunarlight-{bundle} 0.2.0",
                    f"licences.py check {archive}",
                    f"attach.sh {archive}",
                ])
                self.assertEqual((self.root / "output").read_text(), f"archive={archive}\n")

    def test_a_pre_release_is_built_at_its_own_version(self):
        done, called = self.released("auth", TAG="v0.2.0-pre.1")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(called[0], "bundle.sh auth 0.2.0-pre.1")

    def test_a_run_that_is_no_release_builds_as_the_package_says_and_attaches_nothing(self):
        done, called = self.released("web", TAG="nightly-abc", DRY_RUN="1")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(called, ["bundle.sh web", "bundle-pack.sh web target/lunarlight-web",
                                  "licences.py check target/lunarlight-web-pack/web.tgz"])
        self.assertIn("would attach", done.stdout)

    def test_a_release_of_a_tag_that_names_no_version_builds_nothing(self):
        for tag in ("nightly-abc", "auth-v0.1.0", "0.2.0"):
            with self.subTest(tag=tag):
                done, called = self.released("auth", TAG=tag)
                self.assertEqual(done.returncode, 1)
                self.assertIn("is no v<version> tag", done.stderr)
                self.assertEqual(called, [])


class Workflow(unittest.TestCase):
    def job(self, name: str) -> str:
        found = re.search(rf"(?m)^  {name}:\n((?:    .*\n|\n)*)", RELEASE)
        self.assertIsNotNone(found, f"release.yml has no job {name}")
        return found.group(1)

    def test_each_bundle_is_built_from_the_tag_and_its_build_attested(self):
        body = self.job("bundle")
        self.assertIn("        bundle: [auth, web]\n", body)
        self.assertIn("    needs: ref\n", body)
        self.assertIn("          ref: ${{ inputs.tag || github.event.release.tag_name || github.sha }}\n", body)
        built = body.index("run: .github/scripts/release.sh \"$BUNDLE\"")
        attested = body.index("uses: actions/attest-build-provenance@")
        self.assertLess(built, attested)
        self.assertIn("subject-path: ${{ steps.built.outputs.archive }}", body[attested:])
        for permission in ("id-token: write", "attestations: write", "contents: write"):
            self.assertIn(f"      {permission}\n", body)

    def test_nothing_a_bundle_is_built_from_is_restored_from_a_cache(self):
        body = self.job("bundle")
        self.assertNotIn("rust-cache", body)
        self.assertNotIn("actions/cache", body)
        self.assertIn("          package-manager-cache: false\n", body)
        self.assertIn("run: pnpm --dir packages/ts install --frozen-lockfile", body)


if __name__ == "__main__":
    unittest.main()
