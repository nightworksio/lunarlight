"""The oldest glibc ext-lunarlight's archives for Linux load on: glibc.sh over
an objdump made here, oldest.sh over a curl and a docker that say how they
were called, and the jobs of release.yml that build and load them: python3 -m
unittest discover .github/scripts"""
import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
PHP = ROOT / "bindings/php"
RELEASE = (ROOT / ".github/workflows/release.yml").read_text()
OLDEST = re.search(r"(?m)^OLDEST_GLIBC=(\S+)$", (PHP / "toolchain.sh").read_text()).group(1)
SYMBOL = "0000000000000000      DF *UND*  0000000000000000 ({}) {}"


class Scratch(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        (self.root / "bin").mkdir()

    def tool(self, name: str, body: str) -> None:
        (self.root / "bin" / name).write_text(f"#!/usr/bin/env bash\n{body}\n")
        (self.root / "bin" / name).chmod(0o755)

    def ran(self, *command: object, **variables: str) -> subprocess.CompletedProcess:
        return subprocess.run([str(each) for each in command], capture_output=True, text=True, check=False, env={
            **os.environ, "PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}", "TOP": str(self.root),
            **variables})


class Glibc(Scratch):
    def held(self, *symbols: tuple[str, str]) -> subprocess.CompletedProcess:
        (self.root / "symbols").write_text("\n".join(SYMBOL.format(*each) for each in symbols) + "\n")
        self.tool("objdump", 'cat "$TOP/symbols"')
        return self.ran(PHP / "glibc.sh", "lunarlight.so")

    def test_a_library_of_no_newer_symbol_than_the_oldest_glibc_s_is_taken(self):
        for version in ("GLIBC_2.2.5", "GLIBC_2.9", f"GLIBC_{OLDEST}"):
            with self.subTest(version=version):
                self.assertEqual(self.held(("GLIBC_2.2.5", "memcpy"), (version, "a")).returncode, 0)

    def test_one_that_takes_a_newer_symbol_is_refused_and_the_symbol_named(self):
        for version in ("GLIBC_2.18", "GLIBC_2.34", "GLIBC_3.0"):
            with self.subTest(version=version):
                ran = self.held(("GLIBC_2.2.5", "memcpy"), (version, "pthread_create"))
                self.assertEqual(ran.returncode, 1)
                self.assertIn("pthread_create", ran.stderr)

    def test_one_of_glibc_s_own_symbols_or_of_none_is_refused(self):
        self.assertEqual(self.held(("GLIBC_2.2.5", "a"), ("GLIBC_PRIVATE", "b")).returncode, 1)
        self.assertIn("names no version of glibc", self.held(("OTHER_1", "a")).stderr)


class Loads(Scratch):
    def setUp(self):
        super().setUp()
        self.copy = self.root / "repository"
        (self.copy / "bindings/php/tests").mkdir(parents=True)
        text = (PHP / "oldest.sh").read_text()
        # The sources here are the test's own.
        source = hashlib.sha256(b"php\n").hexdigest()
        (self.copy / "bindings/php/oldest.sh").write_text(re.sub(r"sha256=[0-9a-f]{64}", f"sha256={source}", text))
        (self.copy / "bindings/php/oldest.sh").chmod(0o755)
        for name in ("toolchain.sh", "tests/loads.php"):
            shutil.copy(PHP / name, self.copy / "bindings/php" / name)
        self.tool("curl", 'while [[ "$1" != -o ]]; do shift; done; echo "${SERVED:-php}" > "$2"; echo "$3" >> "$TOP/asked"')
        self.tool("docker", 'echo "$*" | head -n 1 >> "$TOP/called"; for each in "$@"; do case "$each" in '
                            '*:/given:ro) ls "${each%:/given:ro}" >> "$TOP/given" ;; esac; done; exit "${FAILS:-0}"')

    def archive(self, platform: str) -> pathlib.Path:
        path = self.root / f"php_lunarlight-v0.1.0_php{platform}.zip"
        with zipfile.ZipFile(path, "w") as packed:
            packed.writestr("lunarlight.so", "library")
        return path

    def loaded(self, *archives: pathlib.Path, **variables: str) -> subprocess.CompletedProcess:
        return self.ran(self.copy / "bindings/php/oldest.sh", *archives, **variables)

    def test_each_archive_is_loaded_in_a_php_of_its_own_on_the_image_of_its_processor(self):
        ran = self.loaded(self.archive("8.4-x86_64-linux-glibc"), self.archive("8.4-x86_64-linux-glibc-zts"),
                          self.archive("8.5-arm64-linux-glibc"))
        self.assertEqual(ran.returncode, 0, ran.stderr)
        called = (self.root / "called").read_text().splitlines()
        self.assertEqual([(re.search(r"ZTS=(\d)", line).group(1), re.search(r"manylinux2014_(\w+):", line).group(1))
                          for line in called], [("0", "x86_64"), ("1", "x86_64"), ("0", "aarch64")])
        for line in called:
            self.assertIn(f"--env OLDEST_GLIBC={OLDEST} ", line)
            self.assertIn("--network none ", line)
            self.assertRegex(line, r"quay\.io/pypa/manylinux2014_\w+:[\d.-]+@sha256:[0-9a-f]{64} ")
        self.assertEqual((self.root / "given").read_text().split()[:3], ["loads.php", "lunarlight.so", "php.tar.xz"])
        # A source two archives need is fetched once.
        self.assertEqual([line.rsplit("/", 1)[1][:7] for line in (self.root / "asked").read_text().splitlines()],
                         ["php-8.4", "php-8.5"])

    def test_one_that_does_not_load_a_source_of_other_bytes_and_another_file_fail(self):
        archive = self.archive("8.4-x86_64-linux-glibc")
        self.assertNotEqual(self.loaded(archive, FAILS="1").returncode, 0)
        (self.root / "called").unlink()
        other = self.loaded(archive, SERVED="another")
        self.assertEqual(other.returncode, 1)
        self.assertIn("is not the one pinned", other.stderr)
        self.assertFalse((self.root / "called").exists())
        self.assertEqual(self.loaded(self.archive("8.4-arm64-darwin-bsdlibc")).returncode, 2)
        self.assertEqual(self.loaded(self.archive("8.6-x86_64-linux-glibc")).returncode, 1)
        self.assertEqual(self.loaded().returncode, 2)


class Release(unittest.TestCase):
    def job(self, name: str) -> str:
        return re.search(rf"(?m)^  {name}:\n((?:    .*\n|\n)*)", RELEASE).group(1)

    def test_every_archive_for_linux_is_loaded_before_anything_is_published(self):
        ext, oldest = self.job("ext"), self.job("ext-oldest")
        php = r"(?m)^        php: (.+)$"
        self.assertEqual(re.search(php, ext).group(1), re.search(php, oldest).group(1))
        systems = [re.search(r"(?m)^        os: \[(.+)\]$", body).group(1).split(", ") for body in (ext, oldest)]
        self.assertEqual([system for system in systems[0] if system.startswith("ubuntu")], systems[1])
        self.assertIn("          name: ext-${{ matrix.php }}-${{ matrix.os }}-${{ matrix.ts }}\n", ext)
        self.assertIn("          pattern: ext-${{ matrix.php }}-${{ matrix.os }}-*\n", oldest)
        self.assertIn(" ext-oldest,", re.search(r"(?m)^    needs: .+$", self.job("built")).group(0))

    def test_the_archives_for_linux_are_linked_for_the_oldest_glibc_alone(self):
        script = (ROOT / ".github/scripts/release.sh").read_text()
        self.assertIn('if [[ "$(uname -s)" == Linux ]]; then\n      export LUNARLIGHT_OLDEST_GLIBC=1\n', script)
        build = (PHP / "build.sh").read_text()
        self.assertIn('build=(zigbuild --target "${host}.${OLDEST_GLIBC}")', build)
        self.assertIn('"${here}/glibc.sh" "$library"', build)

    def test_it_is_the_wheels_and_what_the_docs_say(self):
        self.assertIn(f"glibc {OLDEST} for manylinux2014", (ROOT / ".github/scripts/python-wheel.sh").read_text())
        for path in ("bindings/php/README.md", ".docs/start/php.md"):
            self.assertIn(f"glibc {OLDEST} or later", " ".join((ROOT / path).read_text().split()), path)


if __name__ == "__main__":
    unittest.main()
