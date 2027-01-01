"""What Maven Central is handed, and how: python3 -m unittest discover .github/scripts

The packages are made here, as Gradle writes them, and signed with a key made
here. The Portal is a function that answers as its documentation says."""
import contextlib
import hashlib
import io
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest
import urllib.error
import zipfile
from unittest import mock

import licences
import maven_central as maven

ROOT = pathlib.Path(__file__).resolve().parents[2]
AT = "0.1.0"
NAMES = ["lunarlight-engine", "lunarlight-secret", "lunarlight-platform"]
PHRASE = "a phrase of its own"
WHOLE = """<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <groupId>io.nightworks.lunarlight</groupId><artifactId>{artifact}</artifactId><version>{at}</version>
  <name>{artifact}</name><description>What it is</description><url>https://example.com</url>
  <licenses><license><name>MIT</name><url>https://example.com/mit</url></license></licenses>
  <developers><developer><name>A</name><url>https://example.com/a</url></developer></developers>
  <scm><connection>scm:git:a</connection><developerConnection>scm:git:b</developerConnection><url>c</url></scm>
  <dependencies>{needs}</dependencies>
</project>
"""


def need(group: str, artifact: str, at: str) -> str:
    return f"<dependency><groupId>{group}</groupId><artifactId>{artifact}</artifactId><version>{at}</version></dependency>"


class Repository(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = pathlib.Path(temporary.name).resolve()
        self.texts = {name: (ROOT / name).read_bytes() for name in licences.CARRIED}
        needs = {NAMES[1]: need(maven.GROUP, NAMES[0], AT) + need("org.jspecify", "jspecify", "1.0.1")}
        for artifact in NAMES:
            for path in maven.files(artifact, AT):
                (self.top / path).parent.mkdir(parents=True, exist_ok=True)
                if path.endswith(".jar"):
                    self.jar(path, self.texts)
                else:
                    self.put(path, WHOLE.format(artifact=artifact, at=AT, needs=needs.get(artifact, "")).encode())
            self.put(f"{maven.place(artifact, AT).parent}/maven-metadata.xml", b"<metadata/>")

    def put(self, path: str, text: bytes):
        """A file, with the sums Gradle writes beside it."""
        (self.top / path).write_bytes(text)
        for kind in maven.SUMS:
            (self.top / f"{path}.{kind}").write_bytes(b"of Gradle's")

    def jar(self, path: str, texts: dict[str, bytes]):
        written = io.BytesIO()
        with zipfile.ZipFile(written, "w") as opened:
            for name, text in texts.items():
                opened.writestr(f"META-INF/{name}", text)
        self.put(path, written.getvalue())


class Asked(Repository):
    def faults(self) -> list[str]:
        return maven.faults(self.top, AT, NAMES)

    def test_a_whole_repository_has_no_fault(self):
        self.assertEqual(self.faults(), [])

    def test_each_file_is_there_and_no_other(self):
        for path in maven.files(NAMES[1], AT):
            with self.subTest(path=path):
                text = (self.top / path).read_bytes()
                (self.top / path).unlink()
                self.assertIn(f"{path} is missing", self.faults())
                (self.top / path).write_bytes(text)
        for path in (f"{maven.place(NAMES[0], '0.0.9')}/{NAMES[0]}-0.0.9.pom", "io/nightworks/other/notes.txt"):
            with self.subTest(path=path):
                (self.top / path).parent.mkdir(parents=True, exist_ok=True)
                self.put(path, b"another")
                self.assertEqual(self.faults(), [f"{path} is no part of a package"])
                for each in ("", *(f".{kind}" for kind in maven.SUMS)):
                    (self.top / f"{path}{each}").unlink()

    def test_the_platform_is_a_pom_and_a_module_and_no_jar(self):
        self.assertEqual([pathlib.PurePosixPath(path).suffix for path in maven.files(NAMES[2], AT)],
                         [".pom", ".module"])
        jar = f"{maven.place(NAMES[2], AT)}/{NAMES[2]}-{AT}.jar"
        self.jar(jar, self.texts)
        self.assertEqual(self.faults(), [f"{jar} is no part of a package"])

    def test_a_jar_without_a_licence_is_a_fault(self):
        for path in maven.files(NAMES[0], AT):
            if path.endswith(".jar"):
                with self.subTest(path=path):
                    self.jar(path, {name: text for name, text in self.texts.items() if name != "LICENSE-MIT"})
                    self.assertEqual(self.faults(), [f"{NAMES[0]}: {pathlib.Path(path).name} is without LICENSE-MIT"])
                    self.jar(path, self.texts)

    def test_a_pom_says_each_thing_central_asks(self):
        pom = WHOLE.format(artifact=NAMES[0], at=AT, needs="")
        self.assertEqual(maven.described(pom.encode(), NAMES[0], AT, NAMES), [])
        for path in maven.ASKED:
            read = maven.ElementTree.fromstring(pom)
            read.find("/".join(f"m:{part}" for part in path.split("/")), maven.POM).text = " "
            with self.subTest(path=path):
                self.assertEqual(maven.described(maven.ElementTree.tostring(read), NAMES[0], AT, NAMES),
                                 [f"its POM says no {path}"])

    def test_a_pom_is_of_its_own_package_and_needs_what_is_published(self):
        for artifact, at in ((NAMES[1], AT), (NAMES[0], "0.2.0")):
            pom = WHOLE.format(artifact=artifact, at=at, needs="").encode()
            self.assertIn("its POM is of", maven.described(pom, NAMES[0], AT, NAMES)[0])
        for needs, said in ((need(maven.GROUP, NAMES[1], "0.0.9"), "not published with it"),
                            (need(maven.GROUP, "lunarlight-vectors", AT), "not published with it"),
                            (need("a", "b", "1-SNAPSHOT"), "at no release"), (need("a", "b", ""), "at no release")):
            with self.subTest(needs=needs):
                pom = WHOLE.format(artifact=NAMES[0], at=AT, needs=needs).encode()
                wrong = maven.described(pom, NAMES[0], AT, NAMES)
                self.assertEqual(len(wrong), 1)
                self.assertIn(said, wrong[0])

    def test_a_snapshot_is_no_release(self):
        self.assertIn("0.1.0-SNAPSHOT is no release", maven.faults(self.top, "0.1.0-SNAPSHOT", NAMES))

    def test_what_is_published_is_what_the_build_has_and_reads_its_version(self):
        projects = {path.parent.name for path in maven.PACKAGES.glob("*/build.gradle")}
        self.assertEqual(maven.artifacts(), sorted(f"lunarlight-{name}" for name in projects - maven.OWN))
        build = (maven.PACKAGES / "build.gradle").read_text()
        self.assertIn(f"group = '{maven.GROUP}'", build)
        self.assertIn("if (!(name in ['generator', 'vectors'])) {", build)

    def test_a_dry_run_says_what_would_be_published_and_reads_no_secret(self):
        said = io.StringIO()
        with (mock.patch.object(maven, "REPOSITORY", self.top), mock.patch.object(maven, "version", return_value=AT),
              mock.patch.object(maven, "artifacts", return_value=NAMES), mock.patch.object(maven, "secret", None),
              contextlib.redirect_stdout(said), contextlib.redirect_stderr(said)):
            self.assertEqual(maven.main(["check"]), 0)
            for artifact in NAMES:
                self.assertIn(f"\nio.nightworks.lunarlight:{artifact}:0.1.0\n", said.getvalue())
                for path in maven.files(artifact, AT):
                    self.assertIn(f"  {path}\n", said.getvalue())
            (self.top / maven.files(NAMES[0], AT)[0]).unlink()
            self.assertEqual(maven.main(["check"]), 1)
        for arguments in ([], ["publish"], ["check", "elsewhere"]):
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(maven.main(arguments), 2)

    def test_the_step_signs_every_file_of_what_it_checked(self):
        secrets = {"MAVEN_SIGNING_KEY": "a key", "MAVEN_SIGNING_PASSPHRASE": PHRASE}
        given = []

        def signed(repository, paths, key, phrase):
            given.append((repository, key, phrase))
            return dict.fromkeys(paths, b"signed")

        bundle = self.top / "out/bundle.zip"
        with (mock.patch.object(maven, "REPOSITORY", self.top), mock.patch.object(maven, "BUNDLE", bundle),
              mock.patch.object(maven, "version", return_value=AT), mock.patch.object(maven, "artifacts", return_value=NAMES),
              mock.patch.object(maven, "signed", signed), mock.patch.dict(os.environ, secrets),
              contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO())):
            self.assertEqual(maven.main(["bundle"]), 0)
            with zipfile.ZipFile(bundle) as opened:
                self.assertEqual({name.removesuffix(".asc") for name in opened.namelist() if name.endswith(".asc")},
                                 {path for artifact in NAMES for path in maven.files(artifact, AT)})
            bundle.unlink()
            (self.top / maven.files(NAMES[0], AT)[0]).unlink()
            self.assertEqual(maven.main(["bundle"]), 1)
        self.assertFalse(bundle.exists())
        self.assertEqual(given, [(self.top, "a key", PHRASE)])

    def test_the_bundle_holds_each_file_its_signature_and_its_sums(self):
        entries = maven.packed(self.top, dict.fromkeys(maven.files(NAMES[0], AT), b"signed"))
        maven.write(entries, self.top / "out/bundle.zip")
        with zipfile.ZipFile(self.top / "out/bundle.zip") as bundle:
            self.assertEqual(sorted(bundle.namelist()), sorted(
                f"{path}{end}" for path in maven.files(NAMES[0], AT)
                for end in ("", ".asc", ".md5", ".sha1", ".sha256", ".sha512")))
            for path in maven.files(NAMES[0], AT):
                text = (self.top / path).read_bytes()
                self.assertEqual((bundle.read(path), bundle.read(f"{path}.asc")), (text, b"signed"))
                self.assertEqual(bundle.read(f"{path}.sha1").decode(), hashlib.sha1(text).hexdigest())
                self.assertEqual(bundle.read(f"{path}.md5").decode(), hashlib.md5(text).hexdigest())


@unittest.skipUnless(shutil.which("gpg"), "gpg is not on the PATH")
class Signed(Repository):
    @classmethod
    def setUpClass(cls):
        temporary = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temporary.cleanup)
        cls.environment = {"PATH": os.environ["PATH"], "GNUPGHOME": temporary.name}
        cls.keys = [cls.made(f"{name} <{name}@example.com>") for name in ("one", "two")]
        cls.addClassCleanup(subprocess.run, ["gpgconf", "--kill", "gpg-agent"], env=cls.environment, check=False)

    @classmethod
    def gpg(cls, *arguments: str, given: str = "") -> str:
        return subprocess.run(["gpg", "--batch", "--quiet", "--pinentry-mode", "loopback", "--passphrase", PHRASE,
                               *arguments], input=given, env=cls.environment, capture_output=True, text=True,
                              check=True).stdout

    @classmethod
    def made(cls, name: str) -> str:
        cls.gpg("--quick-generate-key", name, "ed25519", "sign", "never")
        return cls.gpg("--armor", "--export-secret-keys", name)

    def signed(self, key: str, phrase: str = PHRASE) -> dict[str, bytes]:
        return maven.signed(self.top, maven.files(NAMES[0], AT), key, phrase)

    def test_each_file_is_signed_by_the_key(self):
        signatures = self.signed(self.keys[0])
        self.assertEqual(list(signatures), maven.files(NAMES[0], AT))
        for path, signature in signatures.items():
            self.assertTrue(signature.startswith(b"-----BEGIN PGP SIGNATURE-----"))
            self.gpg("--verify", "-", str(self.top / path), given=signature.decode())

    def test_a_key_that_is_none_two_keys_and_another_phrase_are_refused_and_not_said(self):
        for key, phrase in (("no key", PHRASE), ("".join(self.keys), PHRASE), (self.keys[0], "another phrase")):
            with self.assertRaises(ValueError) as refused:
                self.signed(key, phrase)
            self.assertNotIn(phrase, str(refused.exception))
            self.assertNotIn("PRIVATE KEY", str(refused.exception))


class Portal:
    """The Portal, which gives these states one after another: a string, or
    an error it raises, or a status it answers with."""

    def __init__(self, *states, accepts: int = 201):
        self.states, self.accepts, self.calls, self.now = list(states), accepts, [], 0.0

    def __call__(self, method, address, headers, body=None):
        self.calls.append((method, address, headers, body))
        if "/upload?" in address:
            return self.accepts, b"an-id\n" if self.accepts == 201 else b"no namespace"
        state = self.states.pop(0) if len(self.states) > 1 else self.states[0]
        if isinstance(state, Exception):
            raise state
        if isinstance(state, int):
            return state, b""
        return 200, json.dumps({"deploymentState": state, "errors": {"a": ["no signature"]}}).encode()

    def sleep(self, seconds):
        self.now += seconds

    def uploaded(self) -> str:
        with contextlib.redirect_stdout(io.StringIO()) as said:
            ended = maven.upload(b"the zip", AT, "dG9rZW4=", self, lambda: self.now, self.sleep)
        self.said = said.getvalue()
        return ended


class Uploaded(unittest.TestCase):
    def test_the_bundle_is_one_part_of_a_form_and_is_published_by_itself(self):
        portal = Portal("PUBLISHED")
        self.assertEqual(portal.uploaded(), "0.1.0 is published")
        method, address, headers, body = portal.calls[0]
        self.assertEqual((method, address), (
            "POST", "https://central.sonatype.com/api/v1/publisher/upload?name=lunarlight-0.1.0&publishingType=AUTOMATIC"))
        mark = headers["Content-Type"].removeprefix("multipart/form-data; boundary=")
        self.assertEqual(body.decode(), (
            f'--{mark}\r\nContent-Disposition: form-data; name="bundle"; filename="central-bundle.zip"\r\n'
            f"Content-Type: application/octet-stream\r\n\r\nthe zip\r\n--{mark}--\r\n"))
        self.assertEqual(portal.calls[1][:2],
                         ("POST", "https://central.sonatype.com/api/v1/publisher/status?id=an-id"))
        self.assertEqual({call[2]["Authorization"] for call in portal.calls}, {"Bearer dG9rZW4="})
        self.assertNotIn("dG9rZW4=", portal.said)

    def test_it_waits_through_each_state_and_a_portal_that_does_not_answer(self):
        portal = Portal("PENDING", "VALIDATING", urllib.error.URLError("reset"), 503, 429, "PUBLISHING", "PUBLISHED")
        self.assertEqual(portal.uploaded(), "0.1.0 is published")
        self.assertEqual(portal.now, 7 * maven.PAUSE)

    def test_a_bundle_that_is_refused_fails_with_what_the_portal_says(self):
        for portal, said in ((Portal("VALIDATING", "FAILED"), "no signature"), (Portal(401), "answered 401"),
                             (Portal("PENDING", accepts=403), "no namespace")):
            with self.subTest(said=said), self.assertRaisesRegex(ValueError, said):
                portal.uploaded()

    def test_a_month_s_limit_is_said_plainly_with_how_to_go_on_for_maven_alone(self):
        limit = Portal("PENDING", accepts=429)
        with self.assertRaises(ValueError) as refused:
            limit.uploaded()
        said = str(refused.exception)
        self.assertTrue(said.startswith("Maven Central's monthly publishing limit is met"), said)
        self.assertIn(f"Nothing of {AT} is on Maven Central, and every other registry keeps what it took", said)
        self.assertIn(f"start release.yml at v{AT} with `tag` v{AT} and `registries` maven", said)
        for why in ("Release count exceeds the monthly limit", "over quota", "the grace period has expired"):
            self.assertIn("monthly publishing limit is met", str(maven.refused(AT, why)))
        other = str(maven.refused(AT, "no signature"))
        self.assertTrue(other.startswith("Maven Central did not take the packages"), other)
        self.assertIn("for Maven alone", other)

    def test_a_deployment_is_waited_for_so_long_and_no_longer(self):
        portal = Portal("VALIDATING")
        with self.assertRaisesRegex(ValueError, "was VALIDATING after 45 minutes"):
            portal.uploaded()
        self.assertIn("on its way", Portal("PUBLISHING").uploaded())

    def test_a_version_that_is_there_is_not_handed_over_again(self):
        asked = []

        def central(status):
            return lambda *arguments: asked.append(arguments) or (status, b"")

        self.assertTrue(maven.there(AT, NAMES, central(200)))
        self.assertFalse(maven.there(AT, NAMES, central(404)))
        broken = central(500)
        with self.assertRaisesRegex(ValueError, "answered 500"):
            maven.there(AT, NAMES, broken)
        self.assertEqual(asked[0], ("HEAD", "https://repo1.maven.org/maven2/io/nightworks/lunarlight/"
                                    "lunarlight-engine/0.1.0/lunarlight-engine-0.1.0.pom", {}))

    def test_a_version_that_is_there_is_held_to_the_sum_of_each_file(self):
        with tempfile.TemporaryDirectory() as scratch, \
                mock.patch.object(maven, "REPOSITORY", pathlib.Path(scratch)):
            paths = [path for name in NAMES for path in maven.files(name, AT)]
            sums = {}
            for path in paths:
                file = pathlib.Path(scratch) / path
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text(path)
                sums[f"{maven.CENTRAL}/{path}.sha1"] = (200, hashlib.sha1(path.encode()).hexdigest().encode())
            self.assertEqual(maven.others(AT, NAMES, lambda _, address, __: sums[address]), [])
            for answer in ((200, b"0" * 40), (404, b""), (200, b"")):
                with self.subTest(answer=answer):
                    said = sums | {f"{maven.CENTRAL}/{paths[1]}.sha1": answer}
                    self.assertEqual(maven.others(AT, NAMES, lambda _, address, __, said=said: said[address]), [paths[1]])

    def test_a_version_of_another_build_fails_the_step(self):
        secrets = {"MAVEN_CENTRAL_USERNAME": "a name", "MAVEN_CENTRAL_PASSWORD": "a word"}
        with (mock.patch.dict(os.environ, secrets), mock.patch.object(maven, "version", return_value=AT),
              mock.patch.object(maven, "there", return_value=True),
              mock.patch.object(maven, "others", return_value=["a.pom"]),
              contextlib.redirect_stderr(io.StringIO()) as said):
            self.assertEqual(maven.main(["upload"]), 1)
        self.assertIn(f"Maven Central holds another {AT}", said.getvalue())

    def test_a_step_without_its_secret_fails_and_names_it(self):
        with mock.patch.dict(os.environ, clear=True), contextlib.redirect_stderr(io.StringIO()) as said:
            self.assertEqual(maven.main(["upload"]), 1)
        self.assertIn("MAVEN_CENTRAL_USERNAME is not set", said.getvalue())

    def test_the_step_hands_the_bundle_over_only_where_the_version_is_not_there(self):
        secrets = {"MAVEN_CENTRAL_USERNAME": "a name", "MAVEN_CENTRAL_PASSWORD": "a word"}
        for held, handed in ((True, []), (False, [(b"the zip", AT, "YSBuYW1lOmEgd29yZA==")])):
            uploads = []
            with (tempfile.TemporaryDirectory() as scratch, mock.patch.dict(os.environ, secrets),
                  mock.patch.object(maven, "BUNDLE", pathlib.Path(scratch) / "a.zip"),
                  mock.patch.object(maven, "version", return_value=AT),
                  mock.patch.object(maven, "there", return_value=held),
                  mock.patch.object(maven, "others", return_value=[]),
                  mock.patch.object(maven, "upload", lambda *given, to=uploads: to.append(given)),
                  contextlib.redirect_stdout(io.StringIO()) as said):
                maven.BUNDLE.write_bytes(b"the zip")
                self.assertEqual(maven.main(["upload"]), 0)
            self.assertEqual(uploads, handed)
            self.assertNotIn("a word", said.getvalue())

    def test_no_redirect_is_followed(self):
        self.assertIsNone(maven.Stays().redirect_request(None, None, 302, "", {}, "https://example.com"))


if __name__ == "__main__":
    unittest.main()
