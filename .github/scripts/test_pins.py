"""pins.py's reading of the pins, and the pins that must agree with a file
outside the scripts: python3 -m unittest discover .github/scripts"""
import json
import unittest

import pins

SCRIPT = """case "$tool" in
  cargo-audit)
    version="0.22.2"
    url="https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv${version}/cargo-audit.tgz"
    member="cargo-audit"
    ;;
  wasm-bindgen | wasm-bindgen-test-runner)
    version="0.2.130"
    url="https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${version}/wasm-bindgen.tar.gz"
    member="wasm-bindgen"
    ;;
  *)
    exit 2
    ;;
esac
"""

ELSEWHERE = """case "$tool" in
  helm)
    version="4.3.1"
    url="https://get.helm.sh/helm-v${version}-linux-amd64.tar.gz"
    member="linux-amd64/helm"
    ;;
esac
"""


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
        self.assertEqual(pins.tools(SCRIPT), [
            pins.Pin("cargo-audit", "0.22.2", "rustsec/rustsec", "cargo-audit/v{}"),
            pins.Pin("wasm-bindgen", "0.2.130", "wasm-bindgen/wasm-bindgen", "{}"),
        ])

    def test_a_tool_released_outside_github_is_refused(self):
        with self.assertRaises(ValueError):
            pins.tools(ELSEWHERE)

    def test_every_tool_the_install_script_pins_is_read(self):
        script = (pins.ROOT / ".github/scripts/install-tool.sh").read_text()
        usage = script.split("usage: install-tool.sh <")[1].split(">")[0].split("|")
        self.assertEqual(sorted(pin.name for pin in pins.tools(script)), sorted(usage))

    def test_the_pnpm_pinned_is_the_one_the_packages_name(self):
        script = (pins.ROOT / ".github/scripts/install-tool.sh").read_text()
        manifest = json.loads((pins.ROOT / "packages/ts/package.json").read_text())
        pinned = {pin.name: pin.version for pin in pins.tools(script)}
        self.assertEqual(f"pnpm@{pinned['pnpm']}", manifest["packageManager"])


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

    def test_the_gate_s_own_downloads_are_read(self):
        workflow = (pins.ROOT / ".github/workflows/ci.yml").read_text()
        self.assertEqual([pin.name for pin in pins.downloads(workflow)], ["actionlint", "zizmor"])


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


if __name__ == "__main__":
    unittest.main()
