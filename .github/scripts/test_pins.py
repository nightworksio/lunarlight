"""pins.py's reading of the pins, and the pins that must agree with a file
outside the scripts: python3 -m unittest discover .github/scripts"""
import datetime
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
import unittest.mock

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
        # A release two tools are installed from, as wasm-bindgen's is, is
        # read once, under the first of them.
        read = pins.tools(manifest)
        self.assertLessEqual({pin.name for pin in read}, set(manifest["tools"]))
        self.assertEqual({(pin.repository, pin.shape) for pin in read},
                         {pins.released(name, pin["url"], "{version}") for name, pin in manifest["tools"].items()})
        for name, pin in manifest["tools"].items():
            with self.subTest(tool=name):
                self.assertLessEqual({"version", "url", "sha256", "member"}, set(pin))
                self.assertLessEqual(set(pin), {"version", "url", "sha256", "member", "whole", "why", "platforms"})
                self.assertRegex(pin["sha256"], r"^[0-9a-f]{64}$")
                self.assertIn("{version}", pin["url"])

    def test_each_build_for_another_system_is_of_the_same_release_and_says_where_its_sum_was_read(self):
        """A pin's own asset is the build for Linux on x86_64, and each of
        its platforms another system's build of the same release, pinned by
        a SHA-256 of its own, read from the release's checksums or, where
        it lists none, GitHub's digest of the asset."""
        manifest = json.loads((pins.ROOT / ".github/tools.json").read_text())
        built = {}
        for name, pin in manifest["tools"].items():
            own = pins.released(name, pin["url"], "{version}")
            for platform, build in pin.get("platforms", {}).items():
                with self.subTest(tool=name, platform=platform):
                    built.setdefault(name, set()).add(platform)
                    self.assertIn(platform, {"linux-aarch64", "darwin-aarch64", "windows-x86_64"})
                    self.assertEqual(set(build), {"url", "sha256", "member", "from"})
                    self.assertRegex(build["sha256"], r"^[0-9a-f]{64}$")
                    self.assertNotEqual(build["sha256"], pin["sha256"])
                    self.assertEqual(pins.released(name, build["url"], "{version}")[0], own[0])
                    self.assertIn("{version}", build["url"])
                    self.assertRegex(build["from"], r"^(the release's \S+|GitHub's digest of the asset: the release "
                                                    r"lists no checksums)$")
        # Every tool lunarlight-check runs has a build for each system that
        # has one; cargo-mutants and cargo-fuzz release none for arm64. So
        # does the wasm-bindgen `just mutants` installs on a developer's
        # machine, and the wac that `just wit` composes the component with.
        # The notices of a wheel for Windows are written on Windows.
        both = {"linux-aarch64", "darwin-aarch64"}
        # The extension's archives for Linux are linked by cargo-zigbuild, on
        # a runner of each processor.
        self.assertEqual(built, {"cargo-about": both | {"windows-x86_64"}, "cargo-zigbuild": {"linux-aarch64"}} | {tool: both for tool in [
            "cargo-llvm-cov", "cargo-deny", "cargo-audit", "gitleaks", "actionlint", "zizmor", "typos",
            "wasm-bindgen", "wasm-bindgen-test-runner", "wac", "osv-scanner"]})

    def test_the_wasm_bindgen_pinned_is_the_library_s_in_cargo_lock(self):
        # The command writes glue for the library of one version and no
        # other, and its test runner is of the same release.
        manifest = json.loads((pins.ROOT / ".github/tools.json").read_text())["tools"]
        lock = (pins.ROOT / "Cargo.lock").read_text()
        locked = re.search(r'name = "wasm-bindgen"\nversion = "([^"]+)"', lock)
        self.assertIsNotNone(locked)
        for tool in ["wasm-bindgen", "wasm-bindgen-test-runner"]:
            with self.subTest(tool=tool):
                self.assertEqual(manifest[tool]["version"], locked.group(1))
                self.assertTrue(manifest[tool]["member"].endswith(f"/{tool}"))

    def test_the_pnpm_pinned_is_the_one_the_packages_name(self):
        pinned = {pin.name: pin.version for pin in pins.tools(json.loads((pins.ROOT / ".github/tools.json").read_text()))}
        manifest = json.loads((pins.ROOT / "packages/ts/package.json").read_text())
        self.assertEqual(manifest["packageManager"], f"pnpm@{pinned['pnpm']}")

    def test_the_maturin_the_wheels_are_built_with_is_the_one_pinned(self):
        pinned = {pin.name: pin.version for pin in pins.tools(json.loads((pins.ROOT / ".github/tools.json").read_text()))}
        requirements = (pins.ROOT / ".github/wheel-tools.txt").read_text()
        self.assertEqual(re.findall(r"^maturin==(\S+) ", requirements, re.M), [pinned["maturin"]])
        # Every requirement is held to the files it may install.
        for requirement in re.findall(r"^\w\S*==.*$", requirements, re.M):
            with self.subTest(requirement):
                self.assertTrue(requirement.endswith("\\"))

    def test_the_install_script_installs_what_the_manifest_pins(self):
        for name, pin in json.loads((pins.ROOT / ".github/tools.json").read_text())["tools"].items():
            run = subprocess.run(["bash", str(pins.ROOT / ".github/scripts/install-tool.sh"), "--version", name],
                                 capture_output=True, text=True, check=False)
            self.assertEqual(run.stdout, f"{pin['version']}\n", run.stderr)
        run = subprocess.run(["bash", str(pins.ROOT / ".github/scripts/install-tool.sh"), "--version", "nothing"],
                             capture_output=True, text=True, check=False)
        self.assertEqual((run.returncode, run.stderr), (2, "no pin for nothing\n"))

    def installing(self, tool: str, present: list[str]) -> subprocess.CompletedProcess:
        """install-tool.sh installing `tool` on Linux on x86_64, with jq,
        dirname and tr on the PATH and of the rest only `present`, each a
        stand-in that fails, so nothing is fetched."""
        with tempfile.TemporaryDirectory() as directory:
            bin_ = pathlib.Path(directory)
            for real in ("jq", "dirname", "tr"):
                (bin_ / real).symlink_to(shutil.which(real))
            (bin_ / "uname").write_text("#!/bin/sh\necho Linux x86_64\n")
            for name in ["uname", *present]:
                if name != "uname":
                    (bin_ / name).write_text("#!/bin/sh\nexit 99\n")
                (bin_ / name).chmod(0o755)
            return subprocess.run([shutil.which("bash"), str(pins.ROOT / ".github/scripts/install-tool.sh"), tool],
                                  capture_output=True, text=True, check=False,
                                  env={"PATH": directory, "HOME": directory, "RUNNER_TEMP": directory})

    def test_the_install_script_asks_for_what_checks_and_unpacks_the_download_before_it_fetches(self):
        zipped = [name for name, pin in json.loads((pins.ROOT / ".github/tools.json").read_text())["tools"].items()
                  if pin["url"].endswith(".zip") and not pin.get("whole")]
        self.assertTrue(zipped)
        run = self.installing(zipped[0], ["curl", "tar"])
        self.assertEqual((run.returncode, run.stderr),
                         (4, "install-tool: sha256sum is not on the PATH, and installing a tool needs it\n"))
        run = self.installing(zipped[0], ["curl", "tar", "sha256sum"])
        self.assertEqual((run.returncode, run.stderr),
                         (4, "install-tool: unzip is not on the PATH, and installing a tool needs it\n"))
        # One that is no zip asks for no unzip, and reaches the download.
        self.assertEqual(self.installing("typos", ["curl", "tar", "sha256sum"]).returncode, 99)

    def test_the_install_script_hands_tar_the_archive_and_not_its_name(self):
        """GNU's tar reads the `D:` a path begins with on Windows as the name
        of another machine."""
        tools = json.loads((pins.ROOT / ".github/tools.json").read_text())["tools"]
        kinds = {(pin["url"].rsplit(".", 1)[-1], bool(pin.get("whole"))): name for name, pin in tools.items()
                 if pin["url"].endswith((".gz", ".tgz", ".xz"))}
        self.assertIn(("xz", False), kinds)
        self.assertIn(True, {whole for _, whole in kinds})
        for name in kinds.values():
            with self.subTest(tool=name), tempfile.TemporaryDirectory() as directory:
                bin_ = pathlib.Path(directory)
                for real in ("jq", "dirname", "tr", "wc", "mkdir", "ln", "rm", "cat"):
                    (bin_ / real).symlink_to(shutil.which(real))
                for stand_in, does in {
                    "uname": "echo Linux x86_64",
                    "sha256sum": "exit 0",
                    "curl": 'while [ "$1" != -o ]; do shift; done; printf packed > "$2"',
                    "tar": 'printf "%s\\n" "$@" > "$HOME/asked"; cat > "$HOME/given"',
                }.items():
                    (bin_ / stand_in).write_text(f"#!/bin/sh\n{does}\n")
                    (bin_ / stand_in).chmod(0o755)
                run = subprocess.run([shutil.which("bash"), str(pins.ROOT / ".github/scripts/install-tool.sh"), name],
                                     stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False,
                                     env={"PATH": directory, "HOME": directory, "RUNNER_TEMP": directory})
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertEqual((bin_ / "given").read_text(), "packed")
                self.assertEqual((bin_ / "asked").read_text().split("\n")[1], "-")

    def test_the_install_script_says_which_tool_it_needs_is_not_on_the_path(self):
        """Not that the manifest pins no such tool, which is what jq's
        absence would otherwise read as."""
        with tempfile.TemporaryDirectory() as empty:
            run = subprocess.run([shutil.which("bash"), str(pins.ROOT / ".github/scripts/install-tool.sh"), "typos"],
                                 capture_output=True, text=True, check=False, env={"PATH": empty})
        self.assertEqual((run.returncode, run.stderr),
                         (4, "install-tool: jq is not on the PATH, and installing a tool needs it\n"))


class Nightly(unittest.TestCase):
    TODAY = datetime.date(2026, 12, 27)

    def aged(self, day: str, *with_miri: str) -> tuple[list[str], list[str]]:
        """What is said of a pin of `day`, and the days asked about, where
        the nightlies of `with_miri` have Miri."""
        asked = []

        def has_miri(asked_of: str) -> bool:
            asked.append(asked_of)
            return asked_of in with_miri
        return pins.aged({"toolchains": {"nightly": {"version": day}}}, self.TODAY, has_miri), asked

    def test_a_nightly_of_six_weeks_is_kept_and_an_older_one_is_behind(self):
        self.assertEqual(self.aged("nightly-2026-11-15"), ([], []))
        self.assertEqual(self.aged("nightly-2026-11-14", "2026-12-20", "2026-12-19"),
                         (["nightly-2026-11-14 is 43 days old, and nightly-2026-12-20 has Miri"], ["2026-12-20"]))

    def test_a_day_without_miri_is_passed_over_and_an_old_pin_is_behind_all_the_same(self):
        found, asked = self.aged("nightly-2026-10-01", "2026-12-18", "2026-12-26")
        self.assertEqual(found, ["nightly-2026-10-01 is 87 days old, and nightly-2026-12-18 has Miri"])
        self.assertEqual(asked, ["2026-12-20", "2026-12-19", "2026-12-18"])
        found, asked = self.aged("nightly-2026-10-01")
        self.assertEqual(found, ["nightly-2026-10-01 is 87 days old, and no nightly of the last weeks has Miri"])
        self.assertEqual((len(asked), asked[-1]), (21, "2026-11-30"))

    def test_a_toolchain_of_no_day_is_refused(self):
        for version in ("nightly", "1.99.1", "nightly-2026-12", "nightly-2026-12-26-x86_64-apple-darwin"):
            with self.subTest(version), self.assertRaises(ValueError):
                self.aged(version)

    def test_miri_is_asked_for_wherever_it_is_run(self):
        linux = '[pkg.miri-preview.target.x86_64-unknown-linux-gnu]\navailable = true\n'
        mac = '[pkg.miri-preview.target.aarch64-apple-darwin]\navailable = true\n'
        self.assertTrue(pins.with_miri(linux + mac))
        for channel in (linux, mac, linux + mac.replace("true", "false"), "[pkg.rustc]\n"):
            with self.subTest(channel):
                self.assertFalse(pins.with_miri(channel))

    def test_a_day_with_no_nightly_has_no_miri_and_an_answer_nobody_gave_is_no_answer(self):
        both = "".join(f"[pkg.miri-preview.target.{target}]\navailable = true\n" for target in pins.MIRI_ON)
        for answer, has in ((f"{both}\n200", True), ("[pkg.rustc]\n\n200", False), ("<html>\n</html>\n404", False)):
            with self.subTest(answer), unittest.mock.patch.object(pins, "run", return_value=answer):
                self.assertIs(pins.nightly_has_miri("2026-12-20"), has)
        with unittest.mock.patch.object(pins, "run", return_value=f"{both}\n503"):
            self.assertRaises(ValueError, pins.nightly_has_miri, "2026-12-20")

    def test_what_builds_on_a_nightly_builds_on_the_one_pinned(self):
        script = pins.ROOT / ".github/scripts/nightly.sh"
        pinned = json.loads((pins.ROOT / ".github/tools.json").read_text())["toolchains"]["nightly"]["version"]
        self.assertRegex(pinned, pins.NIGHTLY)
        run = subprocess.run(["bash", str(script)], capture_output=True, text=True, check=True)
        self.assertEqual(run.stdout, f"{pinned}\n")
        files = [*(pins.ROOT / ".github/workflows").glob("*.yml"), *(pins.ROOT / ".github/actions").glob("*/action.yml"),
                 *(pins.ROOT / ".github/scripts").glob("*.sh"), pins.ROOT / "justfile"]
        for path in files:
            with self.subTest(path.name):
                self.assertNotRegex(path.read_text(), r"(?m)^[^#\n]*(\+nightly|toolchain install nightly|default nightly)")
        self.assertIn('cargo "+${toolchain}" miri test ', (script.parent / "c.sh").read_text())
        # fuzz.sh is lunarlight-check's too, for a project that pins none, so each run of it here names its own.
        fuzz = (pins.ROOT / ".github/workflows/fuzz.yml").read_text()
        self.assertEqual(len(re.findall(r"(?m)^          \.github/scripts/fuzz\.sh \d+ ", fuzz)), 2)
        self.assertEqual(fuzz.count('        run: |\n          FUZZ_TOOLCHAIN="$(.github/scripts/nightly.sh)"\n'
                                    "          export FUZZ_TOOLCHAIN\n"), 2)

    def test_a_change_of_the_pin_fuzzes_every_target_before_it_lands(self):
        fuzz = (pins.ROOT / ".github/workflows/fuzz.yml").read_text()
        self.assertRegex(fuzz, r'paths: &paths \[.*"\.github/tools\.json"\]')
        self.assertIn('if [ "$(.github/scripts/nightly.sh)" != "$(.github/scripts/nightly.sh --at "$base")" ]; then\n'
                      "            since=()\n"
                      '            targets="$(.github/scripts/fuzz.sh --targets)"\n', fuzz)

    def test_the_script_reads_the_pin_of_a_commit_and_installs_with_each_component(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / ".github/scripts").mkdir(parents=True)
            script = root / ".github/scripts/nightly.sh"
            shutil.copy(pins.ROOT / ".github/scripts/nightly.sh", script)
            (root / "rustup").write_text('#!/bin/sh\necho "$@"\n')
            (root / "rustup").chmod(0o755)
            env = {**os.environ, "PATH": f"{root}:{os.environ['PATH']}", "GIT_CONFIG_GLOBAL": os.devnull,
                   "GIT_CONFIG_NOSYSTEM": "1"}

            def ran(*command: str) -> subprocess.CompletedProcess:
                return subprocess.run(command, cwd=root, env=env, capture_output=True, text=True, check=False)

            def pin(text: str) -> None:
                (root / ".github/tools.json").write_text(text)
                ran("git", "add", "-A")
                ran("git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "c")
            ran("git", "init", "-q")
            pin('{"tools": {}}')
            pin('{"toolchains": {"nightly": {"version": "nightly-2026-01-02"}}}')
            pin('{"toolchains": {"nightly": {"version": "nightly-2026-02-03"}}}')
            self.assertEqual(ran("bash", str(script)).stdout, "nightly-2026-02-03\n")
            self.assertEqual(ran("bash", str(script), "--at", "HEAD^").stdout, "nightly-2026-01-02\n")
            self.assertEqual(ran("bash", str(script), "--at", "HEAD^^").stdout, "")
            self.assertNotEqual(ran("bash", str(script), "--at", "0" * 40).returncode, 0)
            self.assertEqual(ran("bash", str(script), "--install").stdout,
                             "toolchain install nightly-2026-02-03 --profile minimal\n")
            self.assertEqual(ran("bash", str(script), "--install", "miri", "rust-src").stdout,
                             "toolchain install nightly-2026-02-03 --profile minimal --component miri "
                             "--component rust-src\n")
            self.assertEqual(ran("bash", str(script), "--instal").returncode, 2)
            pin('{"toolchains": {"nightly": {"version": "nightly"}}}')
            self.assertEqual((ran("bash", str(script), "--install").returncode, ran("bash", str(script)).stdout), (1, ""))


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
        workflow = (pins.ROOT / ".github/workflows/adapters.yml").read_text()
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

    def test_a_file_is_read_with_the_sources_its_first_lines_name(self):
        root = self.tree({
            "crates/a/data/subtags.txt": "language-subtag-registry 2026-11-30\nlanguage aa ab\n",
            "crates/a/data/likely.txt": "cldr 49\nlanguages-3 ff\n",
            "crates/b/data/locales.txt": "cldr;49.1\ncardinal;af\n",
            "crates/b/data/LICENSE.txt": "UNICODE LICENSE V3\n",
            "crates/b/data/LICENSE-other.txt": "The MIT License (MIT)\n",
            "crates/b/data/regenerate.py": "#!/usr/bin/env python3\n",
            "crates/c/data/special.txt": "iana-ipv4-special-registry 2026-12-08\n"
                                         "iana-ipv6-special-registry 2025-10-09\n0.0.0.0/8 tffft x\n",
            "crates/d/data/special-use.txt": "special-use-domain-names 2026-05-22\nregistry alt\n",
            "crates/d/data/only.txt": "special-use-domain-names 2026-05-22\n",
            "crates/e/data/idna.txt": "idna unicode 16.0.0\npvalid 2d\n",
            "crates/f/data/laravel.txt": "laravel-message-selector 2026-12-18\nen\tnplurals=1; plural=0;\n",
            # Made from nothing outside the repository, so pinned to nothing.
            "crates/g/data/address.txt": "address hand-written\none-way en\n",
        })
        self.assertEqual(pins.data(root), [
            pins.Data("crates/a/data/likely.txt", "cldr", "49"),
            pins.Data("crates/a/data/subtags.txt", "language-subtag-registry", "2026-11-30"),
            pins.Data("crates/b/data/locales.txt", "cldr", "49.1"),
            pins.Data("crates/c/data/special.txt", "iana-ipv4-special-registry", "2026-12-08"),
            pins.Data("crates/c/data/special.txt", "iana-ipv6-special-registry", "2025-10-09"),
            pins.Data("crates/d/data/only.txt", "special-use-domain-names", "2026-05-22"),
            pins.Data("crates/d/data/special-use.txt", "special-use-domain-names", "2026-05-22"),
            pins.Data("crates/e/data/idna.txt", "unicode", "16.0.0"),
            pins.Data("crates/f/data/laravel.txt", "laravel-message-selector", "2026-12-18"),
        ])

    def test_a_file_whose_first_lines_name_no_source_it_knows_is_refused(self):
        for head in ["language aa ab", "date 2026-11-30", "ipv4 2026-12-08",
                     "registry special-use-domain-names 2026-05-22", "language-subtag-registry 2026-11",
                     "language-subtag-registry", "iana-ipv4-special-registry 2026-12-08\nipv6 2025-10-09",
                     "cldr", "cldr 49 and more", "unicode 16.0.0", "idna unicode 16.0",
                     "idna unicode 16.0.0 and more", "laravel 2026-12-18",
                     "laravel-message-selector c5f312c7", "laravel-message-selector 13.2.0", "",
                     "hand-written", "address hand-written and more", "address written",
                     "address hand-written 2026-12-18", "an address hand-written"]:
            with self.subTest(head):
                root = self.tree({"crates/a/data/subtags.txt": head + "\n"})
                with self.assertRaises(ValueError):
                    pins.data(root)

    def test_the_crates_own_data_files_are_read(self):
        found = pins.data(pins.ROOT)
        self.assertEqual([(item.path, item.source) for item in found], [
            ("crates/lunarlight-http/data/public-suffix-list.txt", "public-suffix-list"),
            ("crates/lunarlight-http/data/special-use.txt", "special-use-domain-names"),
            ("crates/lunarlight-ip/data/special.txt", "iana-ipv4-special-registry"),
            ("crates/lunarlight-ip/data/special.txt", "iana-ipv6-special-registry"),
            ("crates/lunarlight-locale/data/aliases.txt", "cldr"),
            ("crates/lunarlight-locale/data/canonical.txt", "language-subtag-registry"),
            ("crates/lunarlight-locale/data/likely.txt", "cldr"),
            ("crates/lunarlight-locale/data/names.txt", "cldr"),
            ("crates/lunarlight-locale/data/subtags.txt", "language-subtag-registry"),
            ("crates/lunarlight-messageformat/data/laravel.txt", "laravel-message-selector"),
            ("crates/lunarlight-messageformat/data/locales.txt", "cldr"),
            ("crates/lunarlight-unicode/data/alphabetic.txt", "unicode"),
            ("crates/lunarlight-unicode/data/escaped.txt", "unicode"),
            ("crates/lunarlight-unicode/data/grapheme-break-test.txt", "unicode"),
            ("crates/lunarlight-unicode/data/graphemes.txt", "unicode"),
            ("crates/lunarlight-unicode/data/idna.txt", "unicode"),
            ("crates/lunarlight-unicode/data/lowercase.txt", "unicode"),
            ("crates/lunarlight-unicode/data/marks.txt", "unicode"),
            ("crates/lunarlight-unicode/data/numeric.txt", "unicode"),
            ("crates/lunarlight-unicode/data/small-letters.txt", "unicode"),
            ("crates/lunarlight-unicode/data/uts46.txt", "unicode"),
            ("crates/lunarlight-unicode/data/white-space.txt", "unicode"),
            ("crates/lunarlight-unicode/data/width.txt", "unicode"),
            ("crates/lunarlight-unicode/data/word.txt", "unicode"),
        ])

    def test_every_table_of_unicode_s_is_one_crate_s_at_one_version(self):
        """Two crates that each held a table of Unicode's came to be of two
        versions. Every file made from Unicode is the unicode crate's, and
        names the version its one script writes them all at."""
        found = [item for item in pins.data(pins.ROOT) if item.source == "unicode"]
        self.assertEqual({item.path.rsplit("/", 1)[0] for item in found}, {"crates/lunarlight-unicode/data"})
        script = (pins.ROOT / "crates/lunarlight-unicode/data/regenerate.py").read_text()
        versions = re.findall(r'(?m)^UNICODE = "([^"]+)"$', script)
        self.assertEqual(len(versions), 1)
        self.assertEqual({item.version for item in found}, set(versions))

    def test_the_script_beside_each_file_writes_the_registry_it_names(self):
        for item in pins.data(pins.ROOT):
            if item.source in pins.REGISTRIES:
                with self.subTest(item.path):
                    script = (pins.ROOT / item.path).with_name("regenerate.py").read_text()
                    self.assertIn(f'"{item.source}"', script)
                    self.assertIn(item.source, pins.REGISTRIES[item.source].url)

    def test_each_registry_is_read_at_iana(self):
        for name, registry in pins.REGISTRIES.items():
            with self.subTest(name):
                self.assertTrue(registry.url.startswith(f"https://www.iana.org/assignments/{name}/{name}"))

    def test_the_language_subtag_registry_s_date_is_its_first_line(self):
        name = "language-subtag-registry"
        self.assertEqual(pins.dated(name, "File-Date: 2026-11-30\n%%\nType: language\n"), "2026-11-30")
        for text in ["%%\nFile-Date: 2026-11-30\n", "File-Date: soon\n", ""]:
            with self.subTest(text), self.assertRaises(ValueError):
                pins.dated(name, text)

    def test_another_registry_s_date_is_the_first_updated_of_its_xml(self):
        xml = ("<registry><title>IANA IPv4 Special-Purpose Address Registry</title>"
               "<updated>2026-12-08</updated><record><updated>2020-01-01</updated></record></registry>")
        for name in ["iana-ipv4-special-registry", "iana-ipv6-special-registry", "special-use-domain-names"]:
            with self.subTest(name):
                self.assertEqual(pins.dated(name, xml), "2026-12-08")
                for text in ["<registry><title>x</title></registry>", "<updated>soon</updated>", ""]:
                    with self.subTest(text), self.assertRaises(ValueError):
                        pins.dated(name, text)


class Sources(unittest.TestCase):
    def test_a_file_is_asked_for_by_its_repository_and_its_path(self):
        source = pins.Source("laravel/framework", "src/Illuminate/Translation/Message Selector.php")
        self.assertEqual(pins.changed(source), [
            "gh", "api",
            "repos/laravel/framework/commits?path=src%2FIlluminate%2FTranslation%2FMessage+Selector.php&per_page=1",
            "--jq", ".[0].commit.committer.date[:10]"])

    def test_the_day_is_all_that_github_answers(self):
        name = "laravel-message-selector"
        self.assertEqual(pins.day(name, "2026-12-18\n"), "2026-12-18")
        self.assertEqual(pins.day(name, "2026-12-18"), "2026-12-18")
        for text in ["", "null\n", "2026-12-18T15:30:36Z\n", "on 2026-12-18\n", "2026-12\n"]:
            with self.subTest(text), self.assertRaises(ValueError):
                pins.day(name, text)

    def test_no_name_is_both_a_registry_and_a_file(self):
        self.assertEqual(set(pins.REGISTRIES) & set(pins.SOURCES), set())
        for name, source in pins.SOURCES.items():
            with self.subTest(name):
                self.assertTrue(pins.REGISTERED.fullmatch(f"{name} 2026-12-18"))
                self.assertRegex(source.repository, r"\A[\w.-]+/[\w.-]+\Z")
                self.assertFalse(source.path.startswith("/"))

    def test_a_file_changed_since_is_named_and_one_of_the_same_day_is_not(self):
        table = pins.Data("laravel.txt", "laravel-message-selector", "2026-12-18")
        self.assertEqual(pins.stale([table], {"laravel-message-selector": "2026-12-19"}, [], {}),
                         ["laravel.txt is of laravel-message-selector of 2026-12-18, which has changed on 2026-12-19"])
        self.assertEqual(pins.stale([table], {"laravel-message-selector": "2026-12-18"}, [], {}), [])


IDNA_FILE = "crates/e/data/idna.txt"
IDNA_SCRIPT = "crates/e/data/regenerate.py"
MARKS_SCRIPT = "crates/f/data/regenerate.py"


class ReadAt(unittest.TestCase):
    """The version of Unicode a file is held to is the one its script reads at."""
    IDNA = pins.Data(IDNA_FILE, "unicode", "17.0.0")
    SCRIPT = IDNA_SCRIPT

    def tree(self, files: dict[str, str]) -> pathlib.Path:
        root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name, text in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text)
        return root

    def test_a_script_is_named_beside_its_file(self):
        self.assertEqual(pins.generator(self.IDNA.path), self.SCRIPT)

    def test_each_script_of_a_unicode_file_is_read_once_and_no_other_is(self):
        root = self.tree({
            self.SCRIPT: 'import sys\n\nUNICODE = "17.0.0"\nLAST = 0x10FFFF\n',
            MARKS_SCRIPT: 'UNICODE = "16.0.0"\n',
            "crates/g/data/regenerate.py": 'UNICODE = "15.0.0"\n',
        })
        found = [self.IDNA, pins.Data("crates/e/data/uts46.txt", "unicode", "17.0.0"),
                 pins.Data("crates/f/data/marks.txt", "unicode", "17.0.0"),
                 pins.Data("crates/g/data/likely.txt", "cldr", "49")]
        self.assertEqual(pins.read_at(root, found),
                         {self.SCRIPT: "17.0.0", MARKS_SCRIPT: "16.0.0"})
        self.assertEqual(pins.read_at(root, found[3:]), {})

    def test_a_file_with_no_script_or_a_script_that_names_no_version_is_refused(self):
        for script in [None, "", 'UNICODE = "17.0"\n', '    UNICODE = "17.0.0"\n', 'UNICODE = "17.0.0" # now\n',
                       'OLD_UNICODE = "17.0.0"\n', "UNICODE = 17\n"]:
            with self.subTest(script):
                root = self.tree({} if script is None else {self.SCRIPT: script})
                with self.assertRaisesRegex(ValueError, IDNA_FILE + " is of Unicode, and no regenerate.py"):
                    pins.read_at(root, [self.IDNA])

    def test_a_directory_named_as_the_script_is_refused(self):
        root = self.tree({self.SCRIPT + "/kept": ""})
        with self.assertRaises(ValueError):
            pins.read_at(root, [self.IDNA])

    def test_the_crates_own_files_are_of_the_version_their_scripts_read_at(self):
        found = pins.data(pins.ROOT)
        unicode = pins.read_at(pins.ROOT, found)
        self.assertEqual(sorted(unicode), ["crates/lunarlight-unicode/data/regenerate.py"])
        read = [item for item in found if item.source == "unicode"]
        self.assertEqual(len(read), 13)
        self.assertEqual(pins.stale(read, {}, [], unicode), [])


class Published(unittest.TestCase):
    UNICODE = {"b/data/regenerate.py": "17.0.0", "a/data/regenerate.py": "16.0.0"}

    def test_a_later_unicode_is_a_notice_of_each_script_in_order(self):
        self.assertEqual(pins.published(self.UNICODE, "18.0.0"), [
            "a/data/regenerate.py reads Unicode 16.0.0, and 18.0.0 is published",
            "b/data/regenerate.py reads Unicode 17.0.0, and 18.0.0 is published",
        ])

    def test_the_same_unicode_or_an_older_one_is_none(self):
        self.assertEqual(pins.published(self.UNICODE, "17.0.0"),
                         ["a/data/regenerate.py reads Unicode 16.0.0, and 17.0.0 is published"])
        self.assertEqual(pins.published(self.UNICODE, "16.0.0"), [])
        self.assertEqual(pins.published(self.UNICODE, "9.0.0"), [])
        self.assertEqual(pins.published({}, "18.0.0"), [])


class Report(unittest.TestCase):
    NOTICE = "a/data/regenerate.py reads Unicode 17.0.0, and 18.0.0 is published"

    def test_a_notice_fails_nothing(self):
        self.assertEqual(pins.report([], [self.NOTICE], False),
                         ("notice: " + self.NOTICE + "\nEvery hand pin is current.", 0))
        self.assertEqual(pins.report([], [], False), ("Every hand pin is current.", 0))

    def test_a_pin_behind_fails_and_is_printed_after_the_notices(self):
        self.assertEqual(pins.report(["x 1 has 2", "y 1 has 3"], [self.NOTICE], False),
                         ("notice: " + self.NOTICE + "\nx 1 has 2\ny 1 has 3", 1))
        self.assertEqual(pins.report(["x 1 has 2"], [], True), ("x 1 has 2", 1))

    def test_a_notice_is_an_annotation_of_a_run_in_actions(self):
        self.assertEqual(pins.report([], [self.NOTICE], True),
                         ("::notice::" + self.NOTICE + "\nEvery hand pin is current.", 0))


class LatestUnicode(unittest.TestCase):
    def test_the_version_is_read_from_the_readme_s_sentence(self):
        text = "# Unicode\n\nThis directory contains final data files and charts for version 18.0.0 of the\nUnicode"
        self.assertEqual(pins.latest_unicode(text), "18.0.0")
        for text in ["version 18 of the", "Unicode 18.0.0", ""]:
            with self.subTest(text), self.assertRaises(ValueError):
                pins.latest_unicode(text)


class Stale(unittest.TestCase):
    REGISTRY = pins.Data("subtags.txt", "language-subtag-registry", "2026-11-30")
    IPV4 = pins.Data("special.txt", "iana-ipv4-special-registry", "2026-12-08")
    CLDR = pins.Data("likely.txt", "cldr", "49")
    CURRENT = {"language-subtag-registry": "2026-11-30", "iana-ipv4-special-registry": "2026-12-08"}

    def test_a_registry_changed_since_is_named(self):
        self.assertEqual(pins.stale([self.REGISTRY], {"language-subtag-registry": "2026-12-01"}, [], {}),
                         ["subtags.txt is of language-subtag-registry of 2026-11-30, which has changed on 2026-12-01"])

    def test_a_registry_of_the_same_date_or_an_older_one_is_not(self):
        self.assertEqual(pins.stale([self.REGISTRY], self.CURRENT, [], {}), [])
        self.assertEqual(pins.stale([self.REGISTRY], {"language-subtag-registry": "2025-12-31"}, [], {}), [])

    def test_each_registry_is_judged_by_its_own_date(self):
        dates = {"language-subtag-registry": "2026-12-09", "iana-ipv4-special-registry": "2026-12-08"}
        self.assertEqual(pins.stale([self.REGISTRY, self.IPV4], dates, [], {}),
                         ["subtags.txt is of language-subtag-registry of 2026-11-30, which has changed on 2026-12-09"])
        dates = {"language-subtag-registry": "2026-11-30", "iana-ipv4-special-registry": "2026-12-09"}
        self.assertEqual(pins.stale([self.REGISTRY, self.IPV4], dates, [], {}),
                         ["special.txt is of iana-ipv4-special-registry of 2026-12-08, which has changed on 2026-12-09"])

    def test_a_newer_release_of_cldr_is_named_and_a_beta_is_not(self):
        releases = ["49.0.0", "50.0.0-BETA1", "50.0.0", "9.0.0"]
        self.assertEqual(pins.stale([self.CLDR], {}, releases, {}), ["likely.txt is of CLDR 49, which has 50.0.0"])
        self.assertEqual(pins.stale([self.CLDR], {}, ["49.0.0", "50.0.0-BETA1", "48.2.3"], {}), [])
        self.assertEqual(pins.stale([self.CLDR], {}, [], {}), [])

    def test_a_release_is_newer_only_in_the_numbers_the_file_names(self):
        self.assertEqual(pins.stale([self.CLDR], {}, ["49.1.0"], {}), [])
        exact = pins.Data("locales.txt", "cldr", "49.0")
        self.assertEqual(pins.stale([exact], {}, ["49.1.0"], {}), ["locales.txt is of CLDR 49.0, which has 49.1.0"])

    def test_a_file_of_another_unicode_than_its_script_reads_at_is_named(self):
        idna = pins.Data(IDNA_FILE, "unicode", "16.0.0")
        for held_to in ["17.0.0", "15.1.0"]:
            self.assertEqual(pins.stale([idna], {}, [], {IDNA_SCRIPT: held_to}), [
                f"{IDNA_FILE} is of Unicode 16.0.0, which {IDNA_SCRIPT} reads at {held_to}"])

    def test_a_file_of_the_unicode_its_script_reads_at_is_not_whatever_is_published(self):
        idna = pins.Data(IDNA_FILE, "unicode", "16.0.0")
        marks = pins.Data("crates/f/data/marks.txt", "unicode", "17.0.0")
        unicode = {IDNA_SCRIPT: "16.0.0", MARKS_SCRIPT: "17.0.0"}
        self.assertEqual(pins.stale([idna, marks], {}, ["50.0.0"], unicode), [])
        self.assertEqual(pins.published(unicode, "18.0.0"), [
            f"{IDNA_SCRIPT} reads Unicode 16.0.0, and 18.0.0 is published",
            f"{MARKS_SCRIPT} reads Unicode 17.0.0, and 18.0.0 is published"])

    def test_each_file_is_judged_by_its_own_source(self):
        dates = {"language-subtag-registry": "2026-12-01"}
        self.assertEqual(len(pins.stale([self.REGISTRY, self.CLDR], dates, ["50.0.0"], {})), 2)
        self.assertEqual(pins.stale([self.REGISTRY, self.CLDR], self.CURRENT, ["49.0.0"], {}), [])


if __name__ == "__main__":
    unittest.main()
