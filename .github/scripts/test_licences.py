"""The two licences the project is under, and what carries them:
python3 -m unittest discover .github/scripts

The texts are held word for word, since one word more is another licence.
Every manifest names both, and none of them, no licence and no notice, names
ETHICS.md: that page is a request, and a licence that named it would be read
as setting a condition (ADR-0004). licences.py is run over archives made
here."""
import hashlib
import io
import json
import pathlib
import subprocess
import tarfile
import tempfile
import tomllib
import unittest
import zipfile

import licences
import third_party

ROOT = pathlib.Path(__file__).resolve().parents[2]
BOTH = "MIT OR Apache-2.0"
HOLDER = "Copyright (c) 2026 NightWorksIO"
# https://www.apache.org/licenses/LICENSE-2.0.txt, and MIT.txt of SPDX's
# license-list-data, the line of the holder as SPDX leaves it to be filled in.
APACHE = "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"
MIT = "b05785f9f18e6716bab63424b11454513b9943a222595b70411009202fc592b5"
# The manifests that name no licence: a workspace's root, which is no
# package, and what is published nowhere.
UNNAMED = {".github/workerd/package.json", "examples/ci/rust/Cargo.toml", "examples/ci/ts/package.json",
           "packages/python/pyproject.toml"}


def tracked(*patterns: str) -> list[str]:
    listed = subprocess.run(["git", "ls-files", "-z", "--", *patterns], cwd=ROOT, capture_output=True, check=True)
    return [path for path in listed.stdout.decode().split("\0") if path and not path.startswith("vectors/")]


def sha256(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def named(path: str):
    """What a manifest says its licence is, or nothing."""
    text = (ROOT / path).read_text()
    if path.endswith(".json"):
        return json.loads(text).get("license")
    read = tomllib.loads(text)
    if path.endswith("pyproject.toml"):
        return read.get("project", {}).get("license")
    workspace = read.get("workspace", {}).get("package", {}).get("license")
    said = read.get("package", {}).get("license", workspace)
    return BOTH if said == {"workspace": True} else said


class Texts(unittest.TestCase):
    def test_the_apache_license_is_its_text(self):
        self.assertEqual(sha256((ROOT / "LICENSE-APACHE").read_text()), APACHE)

    def test_the_mit_licence_is_its_text_with_the_holder(self):
        text = (ROOT / "LICENSE-MIT").read_text()
        self.assertEqual(text.count(HOLDER), 1)
        self.assertEqual(sha256(text.replace(HOLDER, "Copyright (c) <year> <copyright holders>")), MIT)

    def test_the_notice_holds_the_text_of_what_a_package_holds(self):
        notice = (ROOT / "NOTICE.md").read_text()
        for path in ("crates/lunarlight-unicode/data/LICENSE.txt", "crates/lunarlight-locale/data/LICENSE.txt",
                     "crates/lunarlight-messageformat/data/LICENSE-laravel.txt",
                     "packages/ts/yaml/LICENSE-saphyr-parser.txt"):
            with self.subTest(path=path):
                text = (ROOT / path).read_text().strip("\n")
                self.assertIn(f"```text\n{text}\n```\n", notice)

    def test_no_licence_and_no_notice_names_the_request(self):
        for path in tracked("*LICENSE*", "*NOTICE*"):
            with self.subTest(path=path):
                self.assertNotIn("ethics", (ROOT / path).read_text().lower())

    def test_the_request_says_that_it_is_one(self):
        page = (ROOT / "ETHICS.md").read_text()
        self.assertIn("**This page is a request, and no part of either licence.**", page)
        for word in ("must", "shall", "may not", "you agree", "required"):
            with self.subTest(word=word):
                self.assertNotIn(word, page.lower())


class Manifests(unittest.TestCase):
    def test_every_manifest_names_both(self):
        paths = tracked("*Cargo.toml", "*pyproject.toml", "*package.json", "*composer.json")
        paths = [path for path in paths if pathlib.PurePath(path).name in
                 ("Cargo.toml", "pyproject.toml", "package.json", "composer.json")]
        self.assertGreater(len(paths), 200)
        for path in paths:
            with self.subTest(path=path):
                expected = ["MIT", "Apache-2.0"] if path.endswith("composer.json") else BOTH
                self.assertEqual(named(path), None if path in UNNAMED else expected)

    def test_an_npm_package_that_lists_its_files_lists_the_licences(self):
        for path in tracked("packages/ts/*/package.json"):
            with self.subTest(path=path):
                files = json.loads((ROOT / path).read_text())["files"]
                self.assertEqual([name for name in licences.CARRIED if name not in files], [])

    def test_every_deny_toml_judges_our_crates_by_the_permissive_list(self):
        for path in tracked("deny.toml", "bindings/*deny.toml", "standalone/*deny.toml"):
            with self.subTest(path=path):
                allowed = tomllib.loads((ROOT / path).read_text())["licenses"]["allow"]
                self.assertLessEqual({"MIT", "Apache-2.0"}, set(allowed))
                self.assertEqual([name for name in allowed if name.startswith("LicenseRef-")], [])


class Archives(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = pathlib.Path(temporary.name)
        self.texts = {name: (ROOT / name).read_bytes() for name in licences.CARRIED}

    def tar(self, texts: dict[str, bytes]) -> pathlib.Path:
        archive = self.top / "a-0.1.0.tar.gz"
        with tarfile.open(archive, "w:gz") as opened:
            for name, text in texts.items():
                entry = tarfile.TarInfo(f"a-0.1.0/{name}")
                entry.size = len(text)
                opened.addfile(entry, io.BytesIO(text))
        return archive

    def wheel(self, texts: dict[str, bytes]) -> pathlib.Path:
        archive = self.top / "a-0.1.0-py3-none-any.whl"
        with zipfile.ZipFile(archive, "w") as opened:
            for name, text in texts.items():
                opened.writestr(f"a-0.1.0.dist-info/licenses/{name}", text)
        return archive

    def test_the_three_are_put_into_each_directory(self):
        directories = [self.top / "a", self.top / "b"]
        for directory in directories:
            directory.mkdir()
        self.assertEqual(licences.main(["put", *map(str, directories)]), 0)
        for directory in directories:
            self.assertEqual({path.name: path.read_bytes() for path in directory.iterdir()}, self.texts)

    def test_an_archive_that_holds_them_passes(self):
        for pack in (self.tar, self.wheel):
            with self.subTest(pack=pack.__name__):
                self.assertEqual(licences.main(["check", str(pack(self.texts))]), 0)

    def test_an_archive_that_lacks_one_or_holds_another_text_is_named(self):
        for pack in (self.tar, self.wheel):
            for name in licences.CARRIED:
                with self.subTest(pack=pack.__name__, name=name):
                    others = {other: text for other, text in self.texts.items() if other != name}
                    archive = pack(others)
                    self.assertEqual(licences.missing(archive), [name])
                    self.assertEqual(licences.main(["check", str(archive)]), 1)
                    self.assertEqual(licences.missing(pack({**others, name: b"another"})), [name])

    def test_an_archive_of_a_binary_holds_the_notices_of_its_crates_too(self):
        notices = f"The crates\n- a 1.0.0 \n\n{third_party.RULE}\nCopyright notices for The Rust Standard Library\n"
        whole = notices.encode()
        for pack in (self.tar, self.wheel):
            for start in licences.BINARY:
                with self.subTest(pack=pack.__name__, start=start):
                    held = {**self.texts, "library": start + b" and the rest"}
                    self.assertEqual(licences.missing(pack(held)), [third_party.NAME])
                    self.assertEqual(licences.missing(pack({**held, third_party.NAME: whole})), [])
            # Neither the library alone nor the crates alone are all of it.
            for part in (b"", whole.replace(b"- a", b"  a"), whole.replace(b"Rust", b"Other")):
                with self.subTest(pack=pack.__name__, part=part):
                    held = {**self.texts, "library": licences.BINARY[0], third_party.NAME: part}
                    self.assertEqual(licences.missing(pack(held)), [third_party.NAME])

    def test_a_class_is_no_binary_and_what_is_left_of_an_engine_beside_it_is(self):
        classes = {"A.class": licences.CLASS + b"\0\0\0\x37 and the rest"}
        for version, is_class in ((44, False), (45, True), (255, True), (2, False)):
            with self.subTest(version=version):
                self.assertEqual(licences.compiled(licences.CLASS + b"\0\0" + version.to_bytes(2)), not is_class)
        jar = self.top / "a-0.1.0.jar"
        for held, lacking in ((classes, []), ({**classes, "Module.meta": b"\0asm\x01"}, [third_party.NAME])):
            with zipfile.ZipFile(jar, "w") as opened:
                for name, text in {**self.texts, **held}.items():
                    opened.writestr(f"META-INF/{name}", text)
            self.assertEqual(licences.missing(jar), lacking)

    def test_a_call_that_names_nothing_is_refused(self):
        for arguments in ([], ["put"], ["check"], ["pack", "a"]):
            with self.subTest(arguments=arguments):
                self.assertEqual(licences.main(arguments), 2)


if __name__ == "__main__":
    unittest.main()
