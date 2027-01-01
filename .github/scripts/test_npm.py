"""npm.py, which packs the TypeScript packages and publishes each version
once, over a pnpm and an npm made here: python3 -m unittest discover
.github/scripts"""
import base64
import hashlib
import io
import json
import os
import pathlib
import subprocess
import sys
import tarfile
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
# A pnpm that packs the package it runs in as npm would, its package.json and
# what of the licences lies beside it.
PNPM = """#!/usr/bin/env python3
import json, pathlib, sys, tarfile
out = pathlib.Path(sys.argv[sys.argv.index("--pack-destination") + 1])
said = json.loads(pathlib.Path("package.json").read_text())
name = said["name"].lstrip("@").replace("/", "-")
with tarfile.open(out / f"{name}-{said['version']}.tgz", "w:gz") as packed:
    for each in ("package.json", "LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md"):
        if pathlib.Path(each).exists():
            packed.add(each, arcname=f"package/{each}")
"""
# An npm of VERSION that holds the packages HELD says, by their name and
# version, as the answer it gives of each, says how it was
# called, answers `stage list` of redact with STAGED, refuses DENY, and refuses
# the first stage of REFUSE for its rate.
NPM = """#!/usr/bin/env python3
import json, os, pathlib, sys
arguments = sys.argv[1:]
if arguments == ["--version"]:
    print(os.environ.get("VERSION", "11.15.0"))
    sys.exit(0)
with open(os.environ["CALLS"], "a") as calls:
    config = pathlib.Path(os.environ.get("NPM_CONFIG_USERCONFIG", "/none"))
    said = config.read_text().strip() if config.exists() else ""
    calls.write(" ".join(arguments) + " | " + os.environ.get("NODE_AUTH_TOKEN", "") + " | " + said + "\\n")
if arguments[0] == "view":
    held = json.loads(os.environ.get("HELD", "{}"))
    if arguments[1] in held:
        print(json.dumps({"version": arguments[1].rsplit("@", 1)[1]} | held[arguments[1]]))
        sys.exit(0)
    print("npm error code E404", file=sys.stderr)
    sys.exit(1)
if arguments[:2] == ["stage", "list"]:
    print(os.environ.get("STAGED", "[]") if "redact" in arguments[2] else "[]")
    sys.exit(int(os.environ.get("UNLISTED", "0")))
if os.environ.get("DENY") and os.environ["DENY"] in arguments[2]:
    print("npm error code E403", file=sys.stderr)
    sys.exit(1)
refused = pathlib.Path(os.environ["CALLS"] + ".refused")
if os.environ.get("REFUSE") and os.environ["REFUSE"] in arguments[2] and not refused.exists():
    refused.write_text("")
    print("npm error code E429", file=sys.stderr)
    sys.exit(1)
"""


class Npm(unittest.TestCase):
    def setUp(self):
        self.top = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.root = self.top / "repository"
        (self.root / ".github/scripts").mkdir(parents=True)
        for script in ("npm.py", "licences.py", "third_party.py"):
            (self.root / ".github/scripts" / script).write_text((HERE / script).read_text())
        for name in ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md"):
            (self.root / name).write_text(f"{name}\n")
        for name, private in (("redact", False), ("secret", False), ("tools", True)):
            package = self.root / "packages/ts" / name
            package.mkdir(parents=True)
            said = {"name": f"@nightworksio/lunarlight-{name}", "version": "0.1.0"} | ({"private": True} if private else {})
            (package / "package.json").write_text(json.dumps(said))
        (self.top / "bin").mkdir()
        for tool, text in (("pnpm", PNPM), ("npm", NPM)):
            (self.top / "bin" / tool).write_text(text)
            (self.top / "bin" / tool).chmod(0o755)
        self.out = self.top / "out"
        self.calls = self.top / "calls"

    def npm(self, *arguments: str, **variables: str) -> subprocess.CompletedProcess:
        environment = {**os.environ, "PATH": f"{self.top / 'bin'}{os.pathsep}{os.environ['PATH']}",
                       "CALLS": str(self.calls), "NPM_WAIT": "0", **variables}
        return subprocess.run([sys.executable, str(self.root / ".github/scripts/npm.py"), *arguments],
                              env=environment, capture_output=True, text=True, check=False)

    def called(self) -> list[str]:
        return self.calls.read_text().splitlines()

    def test_each_package_that_is_not_private_is_packed_with_its_licences(self):
        ran = self.npm("pack", str(self.out))
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertEqual(sorted(path.name for path in self.out.iterdir()),
                         ["nightworksio-lunarlight-redact-0.1.0.tgz", "nightworksio-lunarlight-secret-0.1.0.tgz"])
        self.assertFalse((self.root / "packages/ts/tools/LICENSE-MIT").exists())

    def test_a_package_packed_without_its_licences_stops_the_run(self):
        script = self.root / ".github/scripts/licences.py"
        script.write_text(script.read_text().replace("    for name in CARRIED:\n        shutil.copyfile",
                                                     "    for name in CARRIED[:1]:\n        shutil.copyfile"))
        ran = self.npm("pack", str(self.out))
        self.assertEqual(ran.returncode, 1)
        self.assertIn("is packed without LICENSE-MIT, NOTICE.md", ran.stderr)

    def packed(self):
        self.assertEqual(self.npm("pack", str(self.out)).returncode, 0)

    def test_each_version_npm_lacks_is_staged_with_provenance_and_the_rest_left(self):
        self.packed()
        ran = self.npm("publish", str(self.out), HELD=self.holding(self.digests()), NPM_TOKEN="a-token")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertIn("npm holds @nightworksio/lunarlight-redact 0.1.0 already", ran.stdout)
        self.assertEqual(self.stagings(), [
            f"stage publish {self.out}/nightworksio-lunarlight-secret-0.1.0.tgz --provenance --access public "
            "--tag latest | a-token | //registry.npmjs.org/:_authToken=${NODE_AUTH_TOKEN}",
        ])
        self.assertIn("1 of 2 packages are staged; the owner approves them", ran.stdout)
        # Nothing of it can put a version on npm with no approval.
        self.assertFalse(any(line.startswith("publish") for line in self.called()))
        self.assertNotIn("a-token", ran.stdout + ran.stderr)

    def test_without_a_token_npm_is_left_to_prove_the_run_itself(self):
        self.packed()
        ran = self.npm("publish", str(self.out))
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertEqual(len(self.stagings()), 2)
        self.assertTrue(all(" |  | " in line for line in self.stagings()))
        self.assertFalse(any(line.startswith("stage list") for line in self.called()))

    def test_a_pre_release_is_staged_as_next_and_never_as_the_latest(self):
        for path in (self.root / "packages/ts").glob("*/package.json"):
            path.write_text(path.read_text().replace("0.1.0", "0.1.0-rc.1"))
        self.packed()
        self.assertEqual(self.npm("publish", str(self.out)).returncode, 0)
        self.assertEqual([" --tag next |" in line for line in self.stagings()], [True, True])

    def test_a_version_staged_already_is_left_and_another_version_staged_is_not_it(self):
        self.packed()
        own = self.digests()
        for version, unlisted, times in (("0.1.0", "0", 1), ("0.0.9", "0", 2), ("0.1.0", "1", 2)):
            with self.subTest(version=version, unlisted=unlisted):
                self.calls.unlink(missing_ok=True)
                ran = self.npm("publish", str(self.out), NPM_TOKEN="a-token", UNLISTED=unlisted,
                               STAGED=json.dumps([{"id": "1", "version": version, "shasum": own["dist.shasum"]}]))
                self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
                self.assertEqual(len(self.stagings()), times)

    def digests(self) -> dict[str, str]:
        """What npm says of redact's tarball as it is packed here."""
        text = (self.out / "nightworksio-lunarlight-redact-0.1.0.tgz").read_bytes()
        return {"dist.integrity": "sha512-" + base64.b64encode(hashlib.sha512(text).digest()).decode(),
                "dist.shasum": hashlib.sha1(text, usedforsecurity=False).hexdigest()}

    def holding(self, said: dict[str, str]) -> str:
        return json.dumps({"@nightworksio/lunarlight-redact@0.1.0": said})

    def others(self):
        """What npm may say of a version that is not this release's tarball."""
        own = self.digests()
        yield "other bytes", own | {"dist.integrity": "sha512-another", "dist.shasum": "0" * 40}
        yield "one digest of two", own | {"dist.shasum": "0" * 40}
        yield "no digest", {}

    def test_a_version_staged_of_other_bytes_or_of_none_told_is_not_to_be_approved(self):
        self.packed()
        for why, said in self.others():
            with self.subTest(why):
                self.calls.unlink(missing_ok=True)
                item = {"id": "1", "version": "0.1.0"} | {key.removeprefix("dist."): value for key, value in said.items()}
                ran = self.npm("publish", str(self.out), NPM_TOKEN="a-token", STAGED=json.dumps([item]))
                self.assertEqual(ran.returncode, 1)
                self.assertIn("do not approve @nightworksio/lunarlight-redact 0.1.0", ran.stdout)
                self.assertEqual(self.stagings(), [])

    def test_a_version_npm_holds_of_other_bytes_is_not_taken_for_this_release_s(self):
        self.packed()
        for why, said in self.others():
            with self.subTest(why):
                self.calls.unlink(missing_ok=True)
                ran = self.npm("publish", str(self.out), HELD=self.holding(said))
                self.assertEqual(ran.returncode, 1)
                self.assertIn("npm holds another @nightworksio/lunarlight-redact 0.1.0", ran.stdout)
                self.assertEqual(self.stagings(), [])

    def test_the_integrity_the_owner_approves_by_is_printed(self):
        self.packed()
        self.assertIn(f"lunarlight-redact 0.1.0 is {self.digests()['dist.integrity']}\n",
                      self.npm("publish", str(self.out)).stdout)

    def test_a_package_npm_refuses_is_named_once_every_other_is_staged(self):
        self.packed()
        ran = self.npm("publish", str(self.out), DENY="redact")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("npm did not stage @nightworksio/lunarlight-redact 0.1.0;", ran.stdout)
        self.assertTrue(any("secret" in line for line in self.stagings()))

    def stagings(self) -> list[str]:
        return [line for line in self.called() if line.startswith("stage publish")]

    def test_a_publish_refused_for_the_rate_is_tried_again(self):
        self.packed()
        ran = self.npm("publish", str(self.out), REFUSE="secret")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertEqual(sum("secret" in line for line in self.stagings()), 2)

    def test_a_refusal_an_npm_too_old_or_no_package_stops_the_run(self):
        self.packed()
        npm = self.top / "bin/npm"
        npm.write_text(NPM.replace('refused = pathlib', 'sys.exit(1)\nrefused = pathlib'))
        self.assertEqual(self.npm("publish", str(self.out)).returncode, 1)
        too_old = self.npm("publish", str(self.out), VERSION="11.14.9")
        self.assertEqual(too_old.returncode, 1)
        self.assertIn("npm 11.14.9 cannot stage a version", too_old.stdout)
        self.assertEqual(self.npm("publish", str(self.top)).returncode, 1)
        self.assertEqual(self.npm("yank", str(self.out)).returncode, 2)

    def test_a_tarball_says_its_name_and_version(self):
        sys.path.insert(0, str(HERE))
        import npm
        self.assertEqual(npm.described(self.tarball({"name": "a", "version": "1.2.3"})), ("a", "1.2.3"))
        scoped = {"name": "@nightworksio/lunarlight-redact", "version": "0.1.0-rc.1+b2"}
        self.assertEqual(npm.described(self.tarball(scoped)), (scoped["name"], scoped["version"]))

    def test_a_tarball_that_says_no_name_or_version_npm_takes_stops_the_run(self):
        sys.path.insert(0, str(HERE))
        import npm
        for said in ({"name": "--registry=x", "version": "1.2.3"}, {"name": "A", "version": "1.2.3"},
                     {"version": "1.2.3"}, {"name": "a", "version": "--tag=x"}, {"name": "a", "version": 1},
                     {"name": "a", "version": "1.2"}):
            with self.subTest(said=said):
                tarball = self.tarball(said)
                with self.assertRaises(npm.Stop):
                    npm.described(tarball)

    def tarball(self, said: dict) -> pathlib.Path:
        tarball = self.top / "a.tgz"
        with tarfile.open(tarball, "w:gz") as packed:
            text = json.dumps(said).encode()
            entry = tarfile.TarInfo("package/package.json")
            entry.size = len(text)
            packed.addfile(entry, io.BytesIO(text))
        return tarball


class Packages(unittest.TestCase):
    def test_every_typescript_package_ships_and_says_where_it_is_built(self):
        for manifest in sorted((ROOT / "packages/ts").glob("*/package.json")):
            said = json.loads(manifest.read_text())
            with self.subTest(package=manifest.parent.name):
                self.assertNotIn("private", said)
                self.assertTrue(said["name"].startswith("@nightworksio/lunarlight-"))
                # npm holds provenance to the repository the package says.
                self.assertEqual(said["repository"]["url"], "git+https://github.com/nightworksio/lunarlight.git")
                self.assertEqual(said["repository"]["directory"], f"packages/ts/{manifest.parent.name}")
                for name in ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md"):
                    self.assertIn(name, said["files"])


if __name__ == "__main__":
    unittest.main()
