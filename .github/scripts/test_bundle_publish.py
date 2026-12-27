"""Whose tag bindings/wasm/bundle-publish.sh packs: python3 -m unittest
discover .github/scripts

A package's commit has no parent, so its signature is all that says who
built it. The script is run in a repository of its own, with a list of
signers and keys made for the test: a tag is packed where it and its
commit are signed by an SSH key the list names, and refused where either
is unsigned, signed by an SSH key the list does not name, or signed with
OpenPGP, which git would hold to a keyring and never to the list."""
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = "bindings/wasm/bundle-publish.sh"
NAME = "Tester"
ADDRESS = "tester@example.org"
CARRIED = ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md", "NOTICE-THIRD-PARTY.txt")


def needs(*commands: str):
    missing = [command for command in commands if shutil.which(command) is None]
    return unittest.skipIf(missing, f"needs {', '.join(missing)}")


@needs("git", "ssh-keygen", "node", "npm")
class Signed(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        top = pathlib.Path(self.temporary.name)
        self.root, self.keys = top / "repository", top / "keys"
        self.keys.mkdir(mode=0o700)
        (self.root / "bindings/wasm").mkdir(parents=True)
        (self.root / ".github").mkdir()
        shutil.copy(ROOT / SCRIPT, self.root / SCRIPT)
        # Nothing of the machine's own configuration or keyrings is read.
        self.env = {
            "PATH": os.environ["PATH"], "HOME": str(top), "GNUPGHOME": str(self.keys / "gnupg"),
            "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_AUTHOR_NAME": NAME, "GIT_AUTHOR_EMAIL": ADDRESS,
            "GIT_COMMITTER_NAME": NAME, "GIT_COMMITTER_EMAIL": ADDRESS,
        }
        self.git("init", "--quiet")
        self.listed = self.ssh_key("listed")
        (self.root / ".github/allowed_signers").write_text(
            f'{ADDRESS} namespaces="git" {self.listed.with_suffix(".pub").read_text()}')

    def run_in(self, *command: str, **options) -> subprocess.CompletedProcess:
        return subprocess.run(command, cwd=self.root, env=self.env, capture_output=True, text=True, **options)

    def git(self, *arguments: str) -> str:
        done = self.run_in("git", *arguments)
        self.assertEqual(done.returncode, 0, done.stderr)
        return done.stdout.strip()

    def ssh_key(self, name: str) -> pathlib.Path:
        key = self.keys / name
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", name, "-f", str(key)], check=True)
        return key

    def tagged(self, tag: str, commit_signed: tuple[str, ...], tag_signed: tuple[str, ...],
               carried: tuple[str, ...] = CARRIED) -> None:
        """The package web at 0.0.1 with the licences `carried`, alone on a
        commit with no parent, tagged `tag`, each signed as its options say."""
        package = self.root / "package"
        package.mkdir(exist_ok=True)
        manifest = json.dumps({"name": "@nightworksio/lunarlight-web", "version": "0.0.1"}) + "\n"
        (package / "package.json").write_text(manifest)
        files = ["package.json", *carried]
        for name in carried:
            (package / name).write_text(f"{name}\n")
        (package / "SHA256SUMS").write_text("".join(
            f"{hashlib.sha256((package / name).read_bytes()).hexdigest()}  {name}\n" for name in files))
        blobs = {name: self.git("hash-object", "-w", f"package/{name}") for name in ["SHA256SUMS", *files]}
        listing = "".join(f"100644 blob {blob}\t{name}\n" for name, blob in blobs.items())
        tree = self.run_in("git", "mktree", input=listing).stdout.strip()
        # commit-tree signs where it is told to, as bundle.sh tells it, and reads no commit.gpgsign.
        sign = ["-S"] if "commit.gpgsign=true" in commit_signed else []
        commit = self.git(*commit_signed, "commit-tree", *sign, tree, "-m", "build")
        self.git(*tag_signed, "tag", "-m", "web 0.0.1", tag, commit)

    def ssh(self, key: pathlib.Path) -> tuple[str, ...]:
        return ("-c", "gpg.format=ssh", "-c", f"user.signingkey={key}", "-c", "commit.gpgsign=true",
                "-c", "tag.gpgsign=true")

    def packed(self, tag: str) -> subprocess.CompletedProcess:
        return self.run_in(SCRIPT, "web", "pack", tag)

    def refused(self, tag: str, why: str) -> None:
        done = self.packed(tag)
        self.assertNotEqual(done.returncode, 0, done.stdout)
        self.assertIn(why, done.stderr)
        self.assertFalse(list(self.root.glob("target/**/*.tgz")))

    def test_a_tag_and_commit_signed_by_a_listed_key_are_packed(self):
        self.tagged("web-v0.0.1", self.ssh(self.listed), self.ssh(self.listed))
        done = self.packed("web-v0.0.1")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertTrue((self.root / done.stdout.strip()).is_file())

    def test_a_package_without_a_licence_or_the_notice_is_refused(self):
        for name in CARRIED:
            with self.subTest(name=name):
                others = tuple(other for other in CARRIED if other != name)
                self.tagged("web-v0.0.1", self.ssh(self.listed), self.ssh(self.listed), others)
                self.refused("web-v0.0.1", f"the package holds no {name}")
                self.git("tag", "-d", "web-v0.0.1")

    def test_an_unsigned_tag_is_refused(self):
        self.tagged("web-v0.0.1", self.ssh(self.listed), ("-c", "tag.gpgsign=false"))
        self.refused("web-v0.0.1", "web-v0.0.1 does not carry one signature, an SSH one")

    def test_an_unsigned_commit_is_refused(self):
        self.tagged("web-v0.0.1", ("-c", "commit.gpgsign=false"), self.ssh(self.listed))
        self.refused("web-v0.0.1", "commit")

    def test_a_key_the_list_does_not_name_is_refused(self):
        other = self.ssh(self.ssh_key("other"))
        self.tagged("web-v0.0.1", other, other)
        self.refused("web-v0.0.1", "is not signed by a key .github/allowed_signers names")

    def test_a_message_that_opens_a_second_signature_is_refused(self):
        self.tagged("web-v0.0.1", self.ssh(self.listed), self.ssh(self.listed))
        commit = self.git("rev-parse", "web-v0.0.1^{commit}")
        self.git(*self.ssh(self.listed), "tag", "-m", "-----BEGIN PGP SIGNATURE-----", "web-v0.0.2", commit)
        self.refused("web-v0.0.2", "does not carry one signature, an SSH one")

    @needs("gpg")
    def test_a_tag_signed_with_openpgp_is_refused_whatever_the_keyring_holds(self):
        home = pathlib.Path(self.env["GNUPGHOME"])
        home.mkdir(mode=0o700)
        made = self.run_in("gpg", "--batch", "--pinentry-mode", "loopback", "--passphrase", "",
                           "--quick-generate-key", f"{NAME} <{ADDRESS}>", "ed25519", "sign", "never")
        self.assertEqual(made.returncode, 0, made.stderr)
        openpgp = ("-c", "gpg.format=openpgp", "-c", f"user.signingkey={ADDRESS}", "-c", "commit.gpgsign=true",
                   "-c", "tag.gpgsign=true")
        self.tagged("web-v0.0.1", openpgp, openpgp)
        # The keyring holds the key, so git alone takes the signature for good.
        self.assertEqual(self.run_in("git", "verify-tag", "web-v0.0.1").returncode, 0)
        self.refused("web-v0.0.1", "web-v0.0.1 does not carry one signature, an SSH one")
        subprocess.run(["gpgconf", "--kill", "all"], env=self.env, capture_output=True, check=False)


if __name__ == "__main__":
    unittest.main()
