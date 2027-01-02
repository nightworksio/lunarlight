"""The steps go.sh, jvm.sh, swift.sh, c.sh, wit.sh, wasm.sh, moth-hosts.sh and
the vectors of the wasm module (bindings/wasm/vectors.sh) run one after
another, over tools that say how they were called and fail where a test plants
it: one that needs no other runs whatever another said, and one that needs
what failed is left out. python3 -m unittest discover .github/scripts"""
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPTS = ROOT / ".github/scripts"
# A tool that writes down how it was called, and fails where that holds one
# of the lines of FAILS.
TOOL = """#!/usr/bin/env bash
said="${0##*/} $*"
if [[ -n "${GOOS:-}" ]]; then said+=" on ${GOOS}"; fi
echo "$said" >> "$RAN"
while IFS= read -r planted; do
  if [[ -n "$planted" && "$said" == *"$planted"* ]]; then exit 3; fi
done <<<"$FAILS"
case "$said" in
  "uname "*) echo "$SYSTEM" ;;
  "go env GOVERSION") echo go1.2.3 ;;
  "go list ./...") echo lunarlight/secret ;;
  "go tool cover "*) echo "total: (statements) 100.0%" ;;
  "go tool dist list") printf '%s\\n' linux/amd64 plan9/386 windows/amd64 ;;
  "install-tool.sh --version "*) echo 1.2.3 ;;
  "staticcheck -version") echo "staticcheck 1.2.3" ;;
  "cbindgen --version") echo "cbindgen 1.2.3" ;;
  "cargo run "*" core") printf '%s\\n' one two ;;
  "cargo run "*" js") echo one ;;
  "cargo run "*" hosts") printf '%s\\n' "native host" "apart wasm32-wasip1" "worker wasm32-unknown-unknown" ;;
  "brew "*) echo /none ;;
  "build.sh "*) echo "$TOP/module" ;;
esac
"""
FILES = {"packages/go/go.mod": "toolchain go1.2.3\n", "packages/go/internal/native/lunarlight.wasm": "",
         "packages/swift/CLunarlight/lunarlight.h": "", "packages/swift/.build/codecov/one.json": "{}",
         "packages/jvm/engine-phone/lunarlight.wasm": "", "packages/jvm/engine-full/lunarlight.wasm": "",
         "packages/jvm/vectors/build/device/one.jar": "", "bindings/c/lunarlight.h": "",
         "target/release/liblunarlight_c.so": "", "target/wasm32-unknown-unknown/release/lunarlight_c.wasm": "",
         "standalone/apart/Cargo.toml": "", "crates/worker/tests/starter/field-notes/src/lib.rs": "",
         "crates/worker/Cargo.toml": 'name = "starter"\n', "module/engines_bg.wasm": "Alphabetic " + "a" * 40,
         "crates/lunarlight-unicode/data/alphabetic.txt": "Alphabetic " + "a" * 40 + "\n"}


class Steps(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        for name, text in FILES.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text)
        for name in (".github/scripts", "bin", "bindings/wasm", "packages/jvm/gradle/wrapper", "packages/ts"):
            (self.root / name).mkdir(parents=True, exist_ok=True)
        jar = "packages/jvm/gradle/wrapper/gradle-wrapper.jar"
        shutil.copy2(ROOT / jar, self.root / jar)
        for name in (".github/scripts/steps.sh", "bindings/wasm/vectors.sh"):
            shutil.copy2(ROOT / name, self.root / name)
        for name in ("bin/go", "bin/gofmt", "bin/staticcheck", "bin/cargo", "bin/cbindgen", "bin/swift", "bin/docker",
                     "bin/xcodebuild", "bin/uname", "bin/rustup", "bin/brew", "bin/pnpm", "bin/node", "packages/jvm/gradlew",
                     ".github/scripts/install-tool.sh", ".github/scripts/c.sh", ".github/scripts/third_party.py",
                     "bindings/wasm/build.sh"):
            self.tool(name)

    def tool(self, name: str) -> None:
        (self.root / name).write_text(TOOL)
        (self.root / name).chmod(0o755)

    def ran(self, script: str, *arguments: str, fails: str = "", system: str = "Linux"
            ) -> tuple[int, list[str], list[str]]:
        """How the script ended, what it called and what it says failed."""
        at = self.root / (script if "/" in script else f".github/scripts/{script}")
        if "/" not in script:
            shutil.copy2(SCRIPTS / script, at)
        (self.root / "ran").write_text("")
        run = subprocess.run([str(at), *arguments], capture_output=True, text=True, check=False,
                             env={**os.environ, "RAN": str(self.root / "ran"), "TOP": str(self.root), "FAILS": fails,
                                  "SYSTEM": system, "SWIFT_IMAGE": "swift:1", "GITHUB_STEP_SUMMARY": "/dev/null",
                                  "PATH": f"{self.root}/bin:{os.environ['PATH']}"})
        self.said = run.stdout + run.stderr
        listed = self.said.split(": these failed:\n", 1)[1] if ": these failed:\n" in self.said else ""
        return (run.returncode, (self.root / "ran").read_text().splitlines(),
                [line.strip() for line in listed.splitlines() if line.startswith("  ")])

    def holds(self, called: list[str], wanted: list[str], absent: list[str]) -> None:
        for each in wanted:
            self.assertEqual(sum(each in line for line in called), 1, (each, called, self.said))
        for each in absent:
            self.assertFalse(any(each in line for line in called), (each, called))

    def test_the_go_module(self):
        steps = ["wasm", "fmt", "vet", "staticcheck", "coverage", "cross"]
        needing = ["go vet", "staticcheck ./...", "-coverpkg=", "TestALongText", "on linux", "on plan9", "on windows"]
        for fails, names, absent in [("", [], []), ("go vet\n-coverpkg=", ["vet", "coverage"], []),
                                     ("on linux\nTestALong", ["coverage, the time a long text takes", "cross"], []),
                                     ("c.sh wasm", ["wasm"], needing)]:
            with self.subTest(fails=fails):
                ended, called, listed = self.ran("go.sh", *steps, fails=fails)
                self.assertEqual((ended, listed), (1 if names else 0, names), self.said)
                self.holds(called, ["c.sh wasm", "gofmt -l", *(each for each in needing if each not in absent)], absent)
        # A module is written of nothing that failed, and with no step named there is none.
        ended, called, listed = self.ran("go.sh", "vectors", "module", str(self.root / "into"), fails="go test -race")
        self.assertEqual((ended, listed, (self.root / "into").exists()), (1, ["vectors"], False))
        self.assertEqual(self.ran("go.sh", "nothing")[0], 2)

    def test_the_jvm_packages(self):
        for fails, names, absent in [("", [], []), ("check coverage", ["check"], []),
                                     ("c.sh wasm", ["wasm, the phone engine", "wasm, the full engine"], ["gradlew"])]:
            with self.subTest(fails=fails):
                ended, called, listed = self.ran("jvm.sh", fails=fails)
                self.assertEqual((ended, listed), (1 if names else 0, names), self.said)
                self.assertEqual(sum(line == "c.sh wasm" for line in called), 2)
                self.holds(called, [] if absent else ["--continue check coverage", "publishAllPublications"], absent)
        ended, called, listed = self.ran("jvm.sh", "notices", fails="third_party.py")
        self.assertEqual((ended, listed), (1, ["notices, the phone engine's", "notices, the full engine's"]))
        self.assertEqual(self.ran("jvm.sh", "nothing")[0], 2)

    def test_the_swift_package_on_linux(self):
        steps = ["engine", "fmt", "pointers", "vectors", "uncovered", "threads"]
        (self.root / ".github/scripts/swift_engine.py").write_text(
            "import os, sys\nopen(os.environ['RAN'], 'a').write('engine.py ' + sys.argv[1] + '\\n')\n"
            "sys.exit(sys.argv[1] in os.environ['FAILS'])\n")
        tests = ["--enable-code-coverage", "engine.py uncovered", "--sanitize thread"]
        for fails, names, absent in [("", [], []), ("engine.py pointers", ["pointers"], []),
                                     ("--enable-code-coverage", ["vectors"], ["engine.py uncovered"]),
                                     ("c.sh native", ["engine"], tests)]:
            with self.subTest(fails=fails):
                ended, called, listed = self.ran("swift.sh", *steps, fails=fails)
                self.assertEqual((ended, listed), (1 if names else 0, names), self.said)
                self.holds(called, ["c.sh native", "engine.py pointers",
                                    *(each for each in tests if each not in absent)], absent)
        # As the c job asks it: what fails outside the image hides nothing in it.
        for fails, names in [("engine.py pointers", ["pointers"]), ("docker run", ["container"])]:
            ended, called, listed = self.ran("swift.sh", "pointers", "container", "fmt", "vectors", fails=fails)
            self.assertEqual((ended, listed), (1, names))
            self.holds(called, ["swift:1 .github/scripts/swift.sh fmt vectors"], [])
        self.assertEqual(self.ran("swift.sh", "nothing")[0], 2)

    def test_the_swift_package_on_a_mac(self):
        ended, called, listed = self.ran("swift.sh", "ios", fails="platform=iOS -derived", system="Darwin")
        self.assertEqual((ended, listed), (1, ["ios, on a device"]))
        self.holds(called, ["platform=iOS -derived", "platform=iOS Simulator"], [])
        # A package is written of nothing that failed.
        ended, called, listed = self.ran("swift.sh", "ios", "package", str(self.root / "into"), fails="iOS Simulator",
                                         system="Darwin")
        self.assertEqual((ended, listed, (self.root / "into").exists()), (1, ["ios, in the simulator"], False))

    def test_the_c_abi_and_the_wit_component(self):
        ended, called, listed = self.ran("c.sh", "header", "native", "wasm", fails="cbindgen --quiet\n--target wasm32")
        self.assertEqual((ended, listed), (1, ["header", "wasm"]))
        self.holds(called, ["cbindgen --quiet", "--crate-type staticlib", "--target wasm32"], [])
        self.assertEqual(self.ran("c.sh", "native")[0], 0)
        self.assertEqual(self.ran("c.sh", "nothing")[0], 2)
        ended, called, listed = self.ran("wit.sh", fails="cargo nextest\ncargo build")
        self.assertEqual((ended, listed), (1, ["vectors", "example"]))
        self.assertEqual(self.ran("wit.sh", "vectors")[0], 0)

    def test_every_build_for_wasm32(self):
        for name in ("clang", "llvm-ar"):
            self.tool(f"bin/{name}")
        ended, called, listed = self.ran("wasm.sh")
        self.assertEqual((ended, listed), (0, []), self.said)
        built = [line for line in called if line.startswith(("cargo build", "cargo clippy"))]
        self.assertEqual(len(built), 13)
        self.assertEqual([line for line in built if "--keep-going" not in line], [])
        ended, called, listed = self.ran("wasm.sh", fails="wasm32-unknown-unknown -p one\n--all-features\none/js")
        self.assertEqual((ended, len(listed)), (1, 5), self.said)
        self.assertEqual([line for line in called if line.startswith(("cargo build", "cargo clippy"))], built)
        # Without a clang for it, ring alone is not built.
        ended, called, listed = self.ran("wasm.sh", fails="clang --target")
        self.assertEqual((ended, len(listed)), (1, 4), self.said)
        self.assertEqual(sum(line.startswith(("cargo build", "cargo clippy")) for line in called), 9)

    def test_each_of_moth_s_hosts(self):
        builds = ["-p native", "-p apart --target", "-p worker --target", "--example starter"]
        for fails, names in [("", []), ("-p native\n-p worker --target", ["native on the host",
                                                                         "worker for wasm32-unknown-unknown"])]:
            with self.subTest(fails=fails):
                ended, called, listed = self.ran("moth-hosts.sh", fails=fails)
                self.assertEqual((ended, listed), (1 if names else 0, names), self.said)
                self.holds(called, builds, [])

    def test_an_engine_that_does_not_build_hides_no_other(self):
        for fails, ends in [("", 0), ("build.sh openid", 1)]:
            with self.subTest(fails=fails):
                # Every module here carries the letters, which three may not.
                ended, called, _ = self.ran("bindings/wasm/vectors.sh", fails=fails)
                self.assertEqual(ended, 1)
                self.assertEqual(sum(line.startswith("build.sh ") for line in called), 12)
                self.assertEqual(sum("tools/wasm.ts openid" in line for line in called), 1 - ends)
                self.assertEqual("wasm openid: it does not build" in self.said, bool(ends))
                self.holds(called, ["tools/wasm.ts redact"], [])


if __name__ == "__main__":
    unittest.main()
