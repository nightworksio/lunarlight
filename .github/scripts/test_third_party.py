"""The notices of the crates and of the library in a binary: python3 -m
unittest discover .github/scripts

third_party.py is run with a cargo-about and a rustc made here, which say
what they were called with and answer as the real ones do."""
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest
from unittest import mock

import licences
import third_party

ROOT = pathlib.Path(__file__).resolve().parents[2]
PINNED = json.loads((ROOT / ".github/tools.json").read_text())["tools"]["cargo-about"]["version"]
MUSL = "x86_64-unknown-linux-musl"
WASM = "wasm32-unknown-unknown"
WRITTEN = "Notices of the work of others in the binary beside this file\n\nMIT License (MIT)\n- a 1.0.0 \n\nThe text\nCopyright (c) \u201cJos\u00e9\u201d\n"
PAGE = """<!DOCTYPE html>
<html><head><title>Not a word of this</title></head><body>
<h1>Copyright notices for The Rust Standard Library</h1>
In no block of its own &#38; kept.
<p><b>License:</b>
   Apache-2.0 OR MIT</p>
<details><summary><code>LICENSE-A</code></summary><pre>
Copyright (c) A

  as it is laid out
</pre></details>
<details><summary><code>LICENSE-B</code></summary><pre>Copyright (c) B</pre></details>
<details><summary><code>LICENSE-A</code></summary><pre>
Copyright (c) A

  as it is laid out
</pre></details>
the end</body></html>
"""
SHOWN = """Copyright notices for The Rust Standard Library
In no block of its own & kept.
License: Apache-2.0 OR MIT
LICENSE-A

[text 1]
Copyright (c) A

  as it is laid out

LICENSE-B

[text 2]
Copyright (c) B

LICENSE-A
[the text 1 above]
the end
"""
WHOLE = f"{WRITTEN}\n{third_party.RULE}\n{SHOWN}".encode()


class Page(unittest.TestCase):
    def test_a_page_is_told_as_text_and_a_licence_is_written_once(self):
        self.assertEqual(third_party.plain(PAGE), SHOWN)


class Written(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = pathlib.Path(temporary.name)
        (self.top / "bin").mkdir()
        (self.top / third_party.LIBRARY).parent.mkdir(parents=True)
        self.command("rustc", f'if [ "$2" = target-list ]; then echo {MUSL}; echo {WASM}; else echo "{self.top}"; fi')

    def command(self, name: str, does: str) -> None:
        path = self.top / "bin" / name
        path.write_text(f"#!/bin/sh\n{does}\n")
        path.chmod(0o755)

    def about(self, version: str = PINNED, status: int = 0, ends: str = "\n") -> None:
        (self.top / third_party.LIBRARY).write_text(PAGE, encoding="utf-8", newline=ends)
        (self.top / "written").write_text(WRITTEN, encoding="utf-8", newline=ends)
        self.command("cargo-about", f'if [ "$1" = --version ]; then echo "cargo-about {version}"; exit; fi\n'
                                    f'printf "%s\\n" "$@" > "{self.top}/called"\ncat "{self.top}/written"\nexit {status}')

    def path(self) -> str:
        return f"{self.top / 'bin'}:{os.environ['PATH']}"

    def run_with(self, *arguments: str) -> subprocess.CompletedProcess:
        # Under a system whose own text is not UTF-8, as on Windows.
        plain = {"LC_ALL": "C", "PYTHONUTF8": "0", "PYTHONCOERCECLOCALE": "0"}
        return subprocess.run([sys.executable, ROOT / ".github/scripts/third_party.py", *arguments],
                              env={**os.environ, **plain, "PATH": self.path()}, capture_output=True)

    def test_the_crates_of_the_build_come_first_and_the_library_after_them(self):
        # A line of either may end as Windows ends one, or as an old Mac did.
        for ends in ("\n", "\r\n", "\r"):
            with self.subTest(ends=ends):
                self.about(ends=ends)
                ran = self.run_with("bindings/c/Cargo.toml", WASM)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertEqual(ran.stdout, WHOLE)
        self.assertTrue(licences.noticed(WHOLE))
        self.assertEqual((self.top / "called").read_text().split(), [
            "generate", "--fail", "--locked", "--config", ".github/about.toml", "--manifest-path",
            "bindings/c/Cargo.toml", "--target", WASM, "--no-default-features",
            "--features", "default", ".github/third-party.hbs"])

    def test_the_encoding_and_the_line_ends_of_the_system_change_no_byte(self):
        self.about()
        written = io.BytesIO()
        # What a standard output is on Windows.
        shown = io.TextIOWrapper(written, encoding="cp1252", newline="\r\n")
        with mock.patch.dict(os.environ, {"PATH": self.path()}), mock.patch.object(sys, "stdout", shown):
            self.assertEqual(third_party.main(["bindings/c/Cargo.toml", WASM]), 0)
            shown.flush()
        self.assertEqual(written.getvalue(), WHOLE)

    def test_the_features_of_a_build_are_named_one_by_one(self):
        self.about()
        self.assertEqual(self.run_with("bindings/wasm/Cargo.toml", MUSL, "auth,webhook-sign").returncode, 0)
        called = (self.top / "called").read_text().split()
        self.assertEqual(called[-5:], ["--features", "auth", "--features", "webhook-sign", ".github/third-party.hbs"])

    def test_the_targets_of_a_binary_for_several_are_named_one_by_one(self):
        self.about()
        self.assertEqual(self.run_with("bindings/c/Cargo.toml", f"{MUSL},{WASM}").returncode, 0)
        self.assertIn(f"--target {MUSL} --target {WASM} --no-default-features",
                      " ".join((self.top / "called").read_text().split()))

    def test_nothing_is_written_by_another_version_or_where_a_licence_cannot_be_told(self):
        for settings, said in (({"version": "0.0.1"}, f"cargo-about {PINNED}"), ({"status": 1}, "")):
            with self.subTest(settings=settings):
                self.about(**settings)
                ran = self.run_with("crates/lunarlight-check/Cargo.toml", MUSL)
                self.assertEqual((ran.returncode, ran.stdout), (1, b""))
                self.assertIn(said, ran.stderr.decode())

    def test_a_manifest_a_target_or_a_feature_that_is_none_is_refused_before_cargo_about_is_asked(self):
        self.about()
        wasm = "bindings/wasm/Cargo.toml"
        for arguments, said in (
            (["fuzz/Cargo.toml", WASM], "'fuzz/Cargo.toml' is no manifest of a crate or a binding"),
            ([f"crates/../{wasm}", WASM], "is no manifest"),
            ([wasm, "--config"], "'--config' is no target rustc knows"),
            ([wasm, f"{WASM},--config"], "'--config' is no target rustc knows"),
            ([wasm, WASM, "auth,--all-features"], f"'--all-features' is no feature of {wasm}"),
            ([wasm, WASM, ""], "'' is no feature"),
        ):
            with self.subTest(arguments=arguments):
                ran = self.run_with(*arguments)
                self.assertEqual((ran.returncode, ran.stdout), (1, b""))
                self.assertIn(said, ran.stderr.decode())
                self.assertFalse((self.top / "called").exists())

    def test_a_call_that_names_too_little_or_too_much_is_refused(self):
        for arguments in ([], ["a"], ["a", "b", "c", "d"]):
            with self.subTest(arguments=arguments):
                self.assertEqual(self.run_with(*arguments).returncode, 2)


class Callers(unittest.TestCase):
    def test_each_script_writes_the_notices_to_the_file_they_are_looked_for_in(self):
        calls = [call for top in (".github/scripts", "bindings/wasm") for path in sorted((ROOT / top).glob("*.sh"))
                 for call in re.findall(r"(?m)^ *(?:python )?\.github/scripts/third_party\.py (?:.*\\\n)*.*$", path.read_text())]
        self.assertEqual(len(calls), 6)
        for call in calls:
            with self.subTest(call=call):
                self.assertRegex(call, rf'> "?[^ >]+/{re.escape(third_party.NAME)}"?$')


class Settings(unittest.TestCase):
    def test_a_licence_is_taken_where_cargo_deny_allows_it(self):
        accepted = tomllib.loads((ROOT / ".github/about.toml").read_text())["accepted"]
        for path in ("deny.toml", "bindings/php/deny.toml"):
            with self.subTest(path=path):
                self.assertEqual(accepted, tomllib.loads((ROOT / path).read_text())["licenses"]["allow"])

    def test_the_template_writes_a_text_as_it_is(self):
        # Two braces would write a quote of a licence as an HTML entity.
        template = (ROOT / ".github/third-party.hbs").read_text()
        for name in ("name", "id", "text", "crate.name", "crate.version", "crate.repository"):
            with self.subTest(name=name):
                self.assertIn(f"{{{{{{{name}}}}}}}", template)
        self.assertIn("\n- {{{crate.name}}}", template)


if __name__ == "__main__":
    unittest.main()
