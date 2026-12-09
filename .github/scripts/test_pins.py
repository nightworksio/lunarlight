"""pins.py's reading of the pins, and the pins that must agree with a file
outside the scripts: python3 -m unittest discover .github/scripts"""
import json
import pathlib
import subprocess
import tempfile
import unittest

import pins

MANIFEST = {"tools": {
    "cargo-audit": {"version": "0.22.2", "member": "cargo-audit",
                    "url": "https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv{version}/cargo-audit.tgz"},
    "wasm-bindgen": {"version": "0.2.130", "member": "wasm-bindgen",
                     "url": "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/{version}/wasm-bindgen.tar.gz"},
    "wasm-bindgen-test-runner": {
        "version": "0.2.130", "member": "wasm-bindgen-test-runner",
        "url": "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/{version}/wasm-bindgen.tar.gz"},
}}

ELSEWHERE = {"tools": {"helm": {"version": "4.3.1", "member": "linux-amd64/helm",
                                "url": "https://get.helm.sh/helm-v{version}-linux-amd64.tar.gz"}}}


WORKFLOW = """
    env:
      ACTIONLINT_VERSION: "1.7.12"
      ACTIONLINT_SHA256: "8aca"
    services:
      postgres:
        image: postgres:17-alpine@sha256:""" + "ab" * 32 + """
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - run: |
          url="https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz"
"""


class Tools(unittest.TestCase):
    def test_each_tool_is_read_with_its_repository_and_tag_shape(self):
        self.assertEqual(pins.tools(MANIFEST), [
            pins.Pin("cargo-audit", "0.22.2", "rustsec/rustsec", "cargo-audit/v{}"),
            pins.Pin("wasm-bindgen", "0.2.130", "wasm-bindgen/wasm-bindgen", "{}"),
        ])

    def test_a_tool_released_outside_github_is_refused(self):
        with self.assertRaises(ValueError):
            pins.tools(ELSEWHERE)

    def test_every_tool_the_manifest_pins_is_read_and_whole(self):
        manifest = json.loads((pins.ROOT / ".github/tools.json").read_text())
        self.assertEqual(sorted(pin.name for pin in pins.tools(manifest)), sorted(manifest["tools"]))
        for name, pin in manifest["tools"].items():
            with self.subTest(tool=name):
                self.assertLessEqual({"version", "url", "sha256", "member"}, set(pin))
                self.assertLessEqual(set(pin), {"version", "url", "sha256", "member", "whole", "why"})
                self.assertRegex(pin["sha256"], r"^[0-9a-f]{64}$")
                self.assertIn("{version}", pin["url"])

    def test_the_pnpm_pinned_is_the_one_the_packages_name(self):
        pinned = {pin.name: pin.version for pin in pins.tools(json.loads((pins.ROOT / ".github/tools.json").read_text()))}
        manifest = json.loads((pins.ROOT / "packages/ts/package.json").read_text())
        self.assertEqual(manifest["packageManager"], f"pnpm@{pinned['pnpm']}")

    def test_the_install_script_installs_what_the_manifest_pins(self):
        for name, pin in json.loads((pins.ROOT / ".github/tools.json").read_text())["tools"].items():
            run = subprocess.run(["bash", str(pins.ROOT / ".github/scripts/install-tool.sh"), "--version", name],
                                 capture_output=True, text=True, check=False)
            self.assertEqual(run.stdout, f"{pin['version']}\n", run.stderr)
        run = subprocess.run(["bash", str(pins.ROOT / ".github/scripts/install-tool.sh"), "--version", "nothing"],
                             capture_output=True, text=True, check=False)
        self.assertEqual((run.returncode, run.stderr), (2, "no pin for nothing\n"))


class Downloads(unittest.TestCase):
    def test_a_version_a_workflow_sets_is_read_with_its_repository_and_tag_shape(self):
        self.assertEqual(pins.downloads(WORKFLOW), [
            pins.Pin("actionlint", "1.7.12", "rhysd/actionlint", "v{}"),
        ])

    def test_a_version_no_url_names_is_refused(self):
        with self.assertRaises(ValueError):
            pins.downloads('      ZIZMOR_VERSION: "1.30.1"\n')

    def test_a_download_from_outside_github_is_refused(self):
        with self.assertRaises(ValueError):
            pins.downloads('  HELM_VERSION: "4.3.1"\n  url="https://get.helm.sh/helm-v${HELM_VERSION}.tar.gz"\n')

    def test_no_workflow_downloads_a_tool_install_tool_sh_does_not_pin(self):
        for path in sorted((pins.ROOT / ".github/workflows").glob("*.yml")):
            with self.subTest(workflow=path.name):
                self.assertEqual(pins.downloads(path.read_text()), [])


class Images(unittest.TestCase):
    def test_an_image_pinned_by_digest_is_read_and_an_action_s_commit_is_not(self):
        self.assertEqual(pins.images([WORKFLOW]), {("postgres:17-alpine", "sha256:" + "ab" * 32)})

    def test_the_gate_s_own_image_is_read(self):
        workflow = (pins.ROOT / ".github/workflows/ci.yml").read_text()
        self.assertEqual(sorted(image for image, _ in pins.images([workflow])),
                         ["amazon/dynamodb-local", "postgres:17-alpine"])


class Newer(unittest.TestCase):
    PIN = pins.Pin("cargo-audit", "0.22.2", "rustsec/rustsec", "cargo-audit/v{}")

    def test_the_newest_tag_of_the_pin_s_shape_is_named(self):
        tags = ["rustsec/v0.31.0", "cargo-audit/v0.22.10", "cargo-audit/v0.22.9"]
        self.assertEqual(pins.newer(self.PIN, tags), "0.22.10")

    def test_nothing_is_named_where_the_pin_is_newest(self):
        self.assertIsNone(pins.newer(self.PIN, ["cargo-audit/v0.22.2", "cargo-audit/v0.9.0"]))
        self.assertIsNone(pins.newer(self.PIN, ["v1.0.0"]))

    def test_a_version_of_one_number_or_a_re_release_s_letter_is_read(self):
        pin = pins.Pin("wasm-opt", "134.a", "WebAssembly/binaryen", "version_{}")
        self.assertIsNone(pins.newer(pin, ["version_134.a", "version_134", "version_133"]))
        self.assertEqual(pins.newer(pin, ["version_134.a", "version_134.b"]), "134.b")
        self.assertEqual(pins.newer(pin, ["version_134.a", "version_135"]), "135")
        plain = pins.Pin("wasm-opt", "134", "WebAssembly/binaryen", "version_{}")
        self.assertEqual(pins.newer(plain, ["version_134", "version_134.a"]), "134.a")


class DataFiles(unittest.TestCase):
    def tree(self, files: dict[str, str]) -> pathlib.Path:
        root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name, text in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text)
        return root

    def test_a_file_is_read_with_the_source_its_first_line_names(self):
        root = self.tree({
            "crates/a/data/subtags.txt": "date 2026-11-30\nlanguage aa ab\n",
            "crates/a/data/likely.txt": "cldr 49\nlanguages-3 ff\n",
            "crates/b/data/locales.txt": "cldr;49.1\ncardinal;af\n",
            "crates/b/data/LICENSE.txt": "UNICODE LICENSE V3\n",
            "crates/b/data/regenerate.py": "#!/usr/bin/env python3\n",
        })
        self.assertEqual(pins.data(root), [
            pins.Data("crates/a/data/likely.txt", "cldr", "49"),
            pins.Data("crates/a/data/subtags.txt", "registry", "2026-11-30"),
            pins.Data("crates/b/data/locales.txt", "cldr", "49.1"),
        ])

    def test_a_file_whose_first_line_names_no_source_is_refused(self):
        for first in ["language aa ab", "date 2026-11", "cldr", "cldr 49 and more", ""]:
            with self.subTest(first):
                root = self.tree({"crates/a/data/subtags.txt": first + "\n"})
                with self.assertRaises(ValueError):
                    pins.data(root)

    def test_the_crates_own_data_files_are_read(self):
        found = pins.data(pins.ROOT)
        self.assertEqual([(item.path, item.source) for item in found], [
            ("crates/lunarlight-locale/data/aliases.txt", "cldr"),
            ("crates/lunarlight-locale/data/canonical.txt", "registry"),
            ("crates/lunarlight-locale/data/likely.txt", "cldr"),
            ("crates/lunarlight-locale/data/subtags.txt", "registry"),
            ("crates/lunarlight-messageformat/data/locales.txt", "cldr"),
        ])

    def test_the_registry_s_date_is_its_first_line(self):
        self.assertEqual(pins.file_date("File-Date: 2026-11-30\n%%\nType: language\n"), "2026-11-30")
        for text in ["%%\nFile-Date: 2026-11-30\n", "File-Date: soon\n", ""]:
            with self.subTest(text), self.assertRaises(ValueError):
                pins.file_date(text)


class Stale(unittest.TestCase):
    REGISTRY = pins.Data("subtags.txt", "registry", "2026-11-30")
    CLDR = pins.Data("likely.txt", "cldr", "49")

    def test_a_registry_changed_since_is_named(self):
        self.assertEqual(pins.stale([self.REGISTRY], "2026-12-01", []),
                         ["subtags.txt is of the registry of 2026-11-30, which has changed on 2026-12-01"])

    def test_a_registry_of_the_same_date_or_an_older_one_is_not(self):
        self.assertEqual(pins.stale([self.REGISTRY], "2026-11-30", []), [])
        self.assertEqual(pins.stale([self.REGISTRY], "2025-12-31", []), [])

    def test_a_newer_release_of_cldr_is_named_and_a_beta_is_not(self):
        releases = ["49.0.0", "50.0.0-BETA1", "50.0.0", "9.0.0"]
        self.assertEqual(pins.stale([self.CLDR], "", releases), ["likely.txt is of CLDR 49, which has 50.0.0"])
        self.assertEqual(pins.stale([self.CLDR], "", ["49.0.0", "50.0.0-BETA1", "48.2.3"]), [])
        self.assertEqual(pins.stale([self.CLDR], "", []), [])

    def test_a_release_is_newer_only_in_the_numbers_the_file_names(self):
        self.assertEqual(pins.stale([self.CLDR], "", ["49.1.0"]), [])
        exact = pins.Data("locales.txt", "cldr", "49.0")
        self.assertEqual(pins.stale([exact], "", ["49.1.0"]), ["locales.txt is of CLDR 49.0, which has 49.1.0"])

    def test_each_file_is_judged_by_its_own_source(self):
        self.assertEqual(len(pins.stale([self.REGISTRY, self.CLDR], "2026-12-01", ["50.0.0"])), 2)
        self.assertEqual(pins.stale([self.REGISTRY, self.CLDR], "2026-11-30", ["49.0.0"]), [])


if __name__ == "__main__":
    unittest.main()
