"""The extension's suite under the address sanitizer (bindings/php/sanitized.sh),
over a PHP, a cargo and a rustc that say how they were called: python3 -m
unittest discover .github/scripts"""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
PHP = ROOT / "bindings/php"
# A PHP that tells of the plants TOLD names, as the sanitizer does, and of any
# other what OTHER holds, where it holds something.
FAKE = """#!/usr/bin/env bash
log="$(sed -n 's/.*log_path=\\([^:]*\\).*/\\1/p' <<<"$ASAN_OPTIONS")"
case "$log" in
  */planted-*/told)
    of="${log%/told}"
    if [[ " $TOLD " == *" ${of##*planted-} "* ]]; then echo 'ERROR: heap-use-after-free' > "${log}.1"; exit 1; fi
    if [[ -n "${OTHER:-}" ]]; then echo "$OTHER" > "${log}.1"; fi
    echo 'Warning: PHP Startup: Invalid library'
    echo 'undefined symbol' >&2
    exit 7 ;;
esac
"""


class Sanitized(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        for name in (".github/scripts", "bindings/php/tests/planted", "bin", "php/bin"):
            (self.root / name).mkdir(parents=True)
        for name in ("sanitized.sh", "toolchain.sh", "tests/planted/after_free.rs", "tests/leaks.supp"):
            shutil.copy2(PHP / name, self.root / "bindings/php" / name)
        self.tool("bindings/php/tests/tools.sh", "")
        self.tool(".github/scripts/nightly.sh", "echo nightly-2026-01-01")
        # A library is larger than what a pipe holds.
        self.tool("bin/rustc", 'echo "rustc $*" >> "$TOP/called"; while [[ "$1" != -o ]]; do shift; done'
                               '; head -c 1000000 /dev/zero > "$2"')
        self.tool("bin/cargo", 'echo "cargo ${RUSTFLAGS} $*" >> "$TOP/called"; at=bindings/php/target/x86_64-unknown-linux-gnu/debug'
                               '; mkdir -p "$at"; touch "$at/liblunarlight.so"')
        self.tool("bin/clang", "echo /usr/bin/llvm-symbolizer")
        (self.root / "php/bin/php").write_text(FAKE)
        (self.root / "php/bin/php").chmod(0o755)
        # The suite, which a process of leaves a report where SUITE says so.
        self.tool("bindings/php/vectors.sh",
                  'echo "suite ${USE_ZEND_ALLOC} ${USE_TRACKED_ALLOC} ${LUNARLIGHT_PHP_EXTENSION} $(command -v php)" >> "$TOP/called"'
                  '; echo "$ASAN_OPTIONS" > "$TOP/options"; log="${ASAN_OPTIONS##*log_path=}"'
                  '; if [[ -n "${SUITE:-}" ]]; then echo "$SUITE" > "${log}.77"; fi; exit "${FAILS:-0}"')

    def tool(self, name: str, body: str) -> None:
        (self.root / name).write_text(f"#!/usr/bin/env bash\n{body}\n")
        (self.root / name).chmod(0o755)

    def ran(self, *arguments: str, **variables: str) -> subprocess.CompletedProcess:
        return subprocess.run(["bash", str(self.root / "bindings/php/sanitized.sh"), *arguments], capture_output=True,
                              text=True, check=False, env={
            **{name: value for name, value in os.environ.items() if name not in {"CARGO_TARGET_DIR", "CLANG"}},
            "PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}", "TOP": str(self.root),
            "TOLD": "rust php", **variables})

    def called(self) -> list[str]:
        file = self.root / "called"
        return file.read_text().splitlines() if file.exists() else []

    def test_the_suite_runs_with_what_was_built_and_php_s_memory_seen(self):
        ran = self.ran(str(self.root / "php"))
        self.assertEqual(ran.returncode, 0, ran.stderr)
        *planted, built, suite = self.called()
        self.assertEqual([re.search(r'of="(\w+)"', line).group(1) for line in planted], ["rust", "php"])
        for line in [*planted, built]:
            self.assertIn("+nightly-2026-01-01 ", line)
            self.assertIn("-Zsanitizer=address", line)
            self.assertIn("--target x86_64-unknown-linux-gnu", line)
        library = self.root / "bindings/php/target/x86_64-unknown-linux-gnu/debug/liblunarlight.so"
        self.assertEqual(suite, f"suite 0 1 {library} {self.root / 'php/bin/php'}")
        self.assertIn("detect_leaks=1:", (self.root / "options").read_text())

    def test_a_plant_the_sanitizer_does_not_tell_of_fails_before_the_suite(self):
        for told, missed in (("php", "rust"), ("rust", "php"), ("", "rust")):
            with self.subTest(told=told):
                ran = self.ran(str(self.root / "php"), TOLD=told)
                self.assertEqual(ran.returncode, 1)
                self.assertIn(f"told nothing of a read of {missed}'s memory", ran.stderr)
                self.assertFalse([line for line in self.called() if line.startswith("suite")])

    def test_a_plant_not_told_of_says_what_php_said_how_it_ended_and_what_was_written(self):
        ran = self.ran(str(self.root / "php"), TOLD="rust", OTHER="ERROR: AddressSanitizer: another")
        self.assertEqual(ran.returncode, 1)
        for said in ("PHP exited with 7", "Warning: PHP Startup: Invalid library", "undefined symbol", "planted.so",
                     "told.1 says:\nERROR: AddressSanitizer: another"):
            self.assertIn(said, ran.stderr)
        silent = self.ran(str(self.root / "php"), TOLD="rust").stderr
        self.assertIn("PHP exited with 7", silent)
        self.assertNotIn("says:", silent)

    def test_what_any_process_was_told_of_fails_a_suite_that_passed_and_is_said(self):
        ran = self.ran(str(self.root / "php"), SUITE="ERROR: LeakSanitizer")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("ERROR: LeakSanitizer", ran.stderr)
        self.assertEqual(self.ran(str(self.root / "php"), FAILS="2").returncode, 2)

    def test_anything_but_a_php_is_refused(self):
        for arguments in ((), ("nowhere",), ("--php", "8.4"), ("--php", "8.4", "both", str(self.root / "new"))):
            with self.subTest(arguments=arguments):
                self.assertEqual(self.ran(*arguments).returncode, 2)
        unpinned = self.ran("--php", "8.1", "nts", str(self.root / "new"))
        self.assertEqual(unpinned.returncode, 1)
        self.assertIn("no source of PHP 8.1 is pinned", unpinned.stderr)


class Said(unittest.TestCase):
    def test_each_plant_reads_what_it_let_go_of(self):
        text = (PHP / "tests/planted/after_free.rs").read_text()
        self.assertEqual(re.findall(r'(?m)^#\[cfg\(of = "(\w+)"\)\]$', text), ["rust", "php"])
        self.assertEqual(text.count(".read_volatile()"), 2)

    def test_a_leak_is_set_aside_by_a_whole_name(self):
        for line in (PHP / "tests/leaks.supp").read_text().splitlines():
            if line and not line.startswith("#"):
                self.assertRegex(line, r"^leak:[A-Za-z_]\w{5,}$")
                self.assertNotRegex(line, r"(?i)lunarlight|malloc|calloc|realloc|^leak:_?(zend_)?(mm|alloc)")

    def test_the_job_runs_every_php_with_and_without_threads(self):
        job = (ROOT / ".github/workflows/php.yml").read_text().split("\n  php-ext-sanitized:\n", 1)[1].split("\n  php-ext-features:", 1)[0]
        self.assertIn('        php: ["8.4", "8.5"]\n        threads: [nts, zts]\n', job)
        self.assertIn('      - run: bindings/php/sanitized.sh "$SANITIZED_PHP"\n', job)


if __name__ == "__main__":
    unittest.main()
