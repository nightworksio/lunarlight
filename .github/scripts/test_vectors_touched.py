"""The waivers vectors-touched.sh reads from commit messages, the sources
it holds to a vector, and what vectors-waived.sh makes of a waiver:
python3 -m unittest discover .github/scripts

A waiver names the components it covers, and covers no other; a line of
another form waives nothing, and is reported rather than passed over. A
TypeScript package's src/ is held as its crate's is. A crate passed by its
waiver alone has its mutants tested against its vectors, and each that
survives is named."""
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "vectors-touched.sh"
WAIVED = SCRIPT.parent / "vectors-waived.sh"
ISOLATED = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


def waivers(messages: str) -> tuple[list[str], str]:
    """The components `messages` waive, and what the script reports of them."""
    run = subprocess.run(
        ["bash", str(SCRIPT), "--waivers"],
        input=messages,
        capture_output=True,
        text=True,
        check=True,
    )
    return run.stdout.split(), run.stderr


class Waivers(unittest.TestCase):
    def test_a_waiver_covers_the_components_it_names(self):
        named, reported = waivers(
            "refactor(oci): a rename\n\n"
            "Vectors: unchanged (oci, mail), the names inside the crates\n"
            "Vectors: unchanged (crypto-rustcrypto), a comment\n"
        )
        self.assertEqual(named, ["oci", "mail", "crypto-rustcrypto"])
        self.assertEqual(reported, "")

    def test_a_line_that_names_nothing_waives_nothing_and_is_reported(self):
        for line in [
            "Vectors: unchanged, a comment",
            "Vectors: unchanged (), a comment",
            "Vectors: unchanged (oci)",
            "Vectors: unchanged (Oci), a comment",
            "Vectors: unchanged (oci,mail), a comment",
        ]:
            with self.subTest(line=line):
                named, reported = waivers(f"fix(oci): x\n\n{line}\n")
                self.assertEqual(named, [])
                self.assertIn("waives nothing", reported)

    def test_a_line_that_is_not_a_waiver_is_passed_over(self):
        named, reported = waivers("fix(oci): x\n\nThe vectors: unchanged (oci), no\n")
        self.assertEqual((named, reported), ([], ""))


def answering(paths: list[str]) -> list[str]:
    """The paths among `paths` that vectors-touched.sh holds to a vector."""
    run = subprocess.run(
        ["bash", str(SCRIPT), "--answering"],
        input="".join(f"{path}\n" for path in paths),
        capture_output=True,
        text=True,
        check=True,
    )
    return run.stdout.split()


class Answering(unittest.TestCase):
    def test_a_crate_source_is_held_and_its_test_modules_are_not(self):
        sources = [
            "crates/lunarlight-gateway/src/discord.rs",
            "crates/lunarlight-gateway/src/discord/session.rs",
            "crates/lunarlight-oci/src/tests_of_names.rs",
            "packages/ts/gateway/src/discord.ts",
            "packages/ts/config/src/read/table.ts",
        ]
        tests = [
            "crates/lunarlight-gateway/src/discord/tests.rs",
            "crates/lunarlight-redact/src/tests.rs",
            "crates/lunarlight-redact/src/fields/tests/fields.rs",
            "crates/lunarlight-gateway/tests/vectors.rs",
            "vectors/gateway/discord/a.json",
            "packages/ts/gateway/test/discord.test.ts",
            "packages/ts/config/src/read.test.ts",
            "packages/ts/config/src/tests/table.ts",
            "packages/ts/package.json",
            "packages/go/src/a.go",
        ]
        self.assertEqual(answering(sources + tests), sources)

    def test_nothing_changed_holds_nothing(self):
        self.assertEqual(answering([]), [])


def cases(paths: list[str]) -> list[str]:
    """The components whose cases `paths` change, as the script reads them."""
    run = subprocess.run(["bash", str(SCRIPT), "--cases"], input="".join(f"{path}\n" for path in paths),
                         capture_output=True, text=True, check=True)
    return run.stdout.split()


class Cases(unittest.TestCase):
    def test_a_json_case_touches_its_component_s_vectors(self):
        self.assertEqual(cases(["vectors/aws/sign/get.json", "vectors/oauth/vendors/github/token.json"]),
                         ["aws", "oauth"])

    def test_a_readme_or_a_note_beside_the_cases_touches_nothing(self):
        self.assertEqual(cases(["vectors/aws/README.md", "vectors/oauth/vendors/README.md",
                                "vectors/mail/conversation/CRATE-ONLY.md", "vectors/README.md",
                                "crates/lunarlight-aws/src/lib.rs"]), [])


class Repository(unittest.TestCase):
    """A repository of one engine, config, with its crate, its TypeScript
    package and a vector, and the scripts copied into it."""

    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.root / ".github/scripts").mkdir(parents=True)
        for script in [SCRIPT, WAIVED]:
            shutil.copy(script, self.root / ".github/scripts" / script.name)
        for path, text in [("vectors/ENGINES", "lunarlight-config\n"), ("vectors/config/a.json", "{}\n"),
                           ("crates/lunarlight-config/src/lib.rs", "a\n"),
                           ("crates/lunarlight-config/tests/vectors.rs", "a\n"),
                           ("packages/ts/config/src/index.ts", "a\n")]:
            self.write(path, text)
        self.git("init", "-q", "-b", "main")
        self.base = self.commit("base")

    def write(self, path: str, text: str) -> None:
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text)

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True, check=True,
                              env={**os.environ, **ISOLATED}).stdout.strip()

    def commit(self, message: str) -> str:
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", message)
        return self.git("rev-parse", "HEAD")

    def touched(self) -> tuple[subprocess.CompletedProcess, str]:
        waived = self.root / "waived"
        run = subprocess.run(["bash", str(self.root / ".github/scripts/vectors-touched.sh"), self.base],
                             capture_output=True, text=True, check=False,
                             env={**os.environ, **ISOLATED, "WAIVED": str(waived)})
        return run, waived.read_text()


WAIVER = "fix(config): x\n\nVectors: unchanged (config), a name inside"


class Touched(Repository):
    def test_a_typescript_engine_s_change_asks_for_its_vectors(self):
        self.write("packages/ts/config/src/index.ts", "b\n")
        self.commit("fix(ts-config): x")
        run, waived = self.touched()
        self.assertEqual(run.returncode, 1)
        self.assertIn("vectors-touched: packages/ts/config/src changed since", run.stderr)
        self.assertEqual(waived, "")

    def test_a_change_that_brings_its_vectors_passes_and_names_nothing_waived(self):
        self.write("packages/ts/config/src/index.ts", "b\n")
        self.write("crates/lunarlight-config/src/lib.rs", "b\n")
        self.write("vectors/config/b.json", "{}\n")
        self.commit("fix(config): x")
        run, waived = self.touched()
        self.assertEqual((run.returncode, run.stderr, waived), (0, "", ""))

    def test_a_crate_passed_by_its_waiver_alone_is_written_for_its_mutants(self):
        self.write("crates/lunarlight-config/src/lib.rs", "b\n")
        self.write("packages/ts/config/src/index.ts", "b\n")
        self.commit(WAIVER)
        run, waived = self.touched()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("crates/lunarlight-config/src packages/ts/config/src changed without vectors/config/", run.stdout)
        self.assertEqual(waived, "lunarlight-config\n")
        # Run by hand, with no file to write to, it says the same and passes.
        alone = subprocess.run(["bash", str(self.root / ".github/scripts/vectors-touched.sh"), self.base],
                               capture_output=True, text=True, check=False, env={**os.environ, **ISOLATED})
        self.assertEqual((alone.returncode, alone.stdout), (0, run.stdout))

    def test_a_waived_typescript_change_alone_has_no_crate_to_mutate(self):
        self.write("packages/ts/config/src/index.ts", "b\n")
        self.commit(WAIVER)
        run, waived = self.touched()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(waived, "")


# A cargo that writes down how it was called, writes the missed mutants and
# the timeouts the test put beside it where cargo-mutants writes them, and
# exits as the test said. Asked to list, it gives the names the test put
# beside it for the package, and writes nothing down.
CARGO = """#!/bin/sh
here="$(dirname "$0")"
if [ "$2" = --list ]; then
  cat "$here/list-$4" 2>/dev/null
  exit "$(cat "$here/refused" 2>/dev/null || echo 0)"
fi
echo "$*" >> "$here/ran"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --output) out="$2"; shift ;;
    --in-diff) cp "$2" "$here/diff" ;;
  esac
  shift
done
mkdir -p "$out/mutants.out"
for kind in missed timeout; do
  if [ -f "$here/$kind" ]; then cp "$here/$kind" "$out/mutants.out/$kind.txt"; fi
done
exit "$(cat "$here/exit" 2>/dev/null || echo 0)"
"""


class Waived(Repository):
    def setUp(self):
        super().setUp()
        self.bin = self.root / "bin"
        self.bin.mkdir()
        (self.bin / "cargo").write_text(CARGO)
        (self.bin / "cargo").chmod(0o755)
        self.write(".github/scripts/bounded.sh", '#!/bin/sh\nexec "$@"\n')
        (self.root / ".github/scripts/bounded.sh").chmod(0o755)
        self.summary = self.root / "summary.md"
        self.write("crates/lunarlight-config/src/lib.rs", "b\n")
        self.commit(WAIVER)

    def waived(self, *crates: str) -> subprocess.CompletedProcess:
        self.write("listed", "".join(f"{crate}\n" for crate in crates))
        return subprocess.run(["bash", str(self.root / ".github/scripts/vectors-waived.sh"), str(self.root / "listed"),
                               self.base], capture_output=True, text=True, check=False,
                              env={**os.environ, **ISOLATED, "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
                                   "GITHUB_STEP_SUMMARY": str(self.summary), "RUNNER_TEMP": str(self.root)})

    def test_no_crate_waived_runs_nothing(self):
        run = self.waived()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("no crate passed the vectors rule by a waiver alone", run.stdout)
        self.assertFalse((self.bin / "ran").exists())

    def test_a_waived_crate_s_change_is_mutated_against_its_vectors_alone(self):
        run = self.waived("lunarlight-config")
        self.assertEqual(run.returncode, 0, run.stderr)
        ran = (self.bin / "ran").read_text().split()
        self.assertEqual(ran[:3], ["mutants", "--package", "lunarlight-config"])
        self.assertEqual(ran[-3:], ["--in-place", "--no-shuffle", "--cargo-test-arg=--test=vectors"])
        self.assertIn("+b", (self.bin / "diff").read_text())
        self.assertIn("crates/lunarlight-config/src/lib.rs", (self.bin / "diff").read_text())
        self.assertIn("every mutant of lunarlight-config's change is caught by its vectors", run.stdout)
        self.assertFalse(self.summary.exists())

    def test_each_survivor_is_named_and_fails_nothing(self):
        for code in ["2", "3"]:
            with self.subTest(code=code):
                self.summary.unlink(missing_ok=True)
                (self.bin / "exit").write_text(code)
                (self.bin / "missed").write_text("src/lib.rs:1:1: replace a with b\n")
                (self.bin / "timeout").write_text("src/lib.rs:2:1: replace c with d\n")
                run = self.waived("lunarlight-config")
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertIn("::warning::vectors-waived: 2 mutants of lunarlight-config's waived change survive "
                              "its vectors", run.stdout)
                self.assertIn("vectors-waived: survives: src/lib.rs:2:1: replace c with d", run.stdout)
                text = self.summary.read_text()
                self.assertIn("### Waived and unread by a vector: lunarlight-config", text)
                self.assertIn("- `src/lib.rs:1:1: replace a with b`\n- `src/lib.rs:2:1: replace c with d`\n", text)

    def test_a_run_that_proves_nothing_fails(self):
        (self.bin / "exit").write_text("4")
        run = self.waived("lunarlight-config")
        self.assertEqual(run.returncode, 1)
        self.assertIn("::error::vectors-waived: cargo-mutants ended with 4 over lunarlight-config's vectors", run.stdout)

    def test_a_crate_that_is_not_there_or_no_crate_s_name_fails_and_runs_nothing(self):
        for crate in ["lunarlight-clock", "../lunarlight-config", "lunarlight-config/../x"]:
            with self.subTest(crate=crate):
                run = self.waived(crate)
                self.assertEqual(run.returncode, 1)
                self.assertIn(f"::error::vectors-waived: there is no crate {crate},", run.stdout)
                self.assertFalse((self.bin / "ran").exists())

    def test_a_crate_with_vectors_and_no_runner_of_them_fails_and_runs_nothing(self):
        (self.root / "crates/lunarlight-config/tests/vectors.rs").unlink()
        run = self.waived("lunarlight-config")
        self.assertEqual(run.returncode, 1)
        self.assertIn("::error::vectors-waived: lunarlight-config has vectors, vectors/config/, and no runner", run.stdout)
        self.assertFalse((self.bin / "ran").exists())

    def test_a_crate_with_no_vectors_is_passed_over_with_a_notice_and_the_next_is_asked(self):
        self.write("crates/lunarlight-leptos/src/lib.rs", "a\n")
        self.write("vectors/dom/README.md", "why it has none\n")
        self.write("crates/lunarlight-dom/src/lib.rs", "a\n")
        run = self.waived("lunarlight-leptos", "lunarlight-dom", "lunarlight-config")
        self.assertEqual(run.returncode, 0, run.stdout)
        for crate in ("lunarlight-leptos", "lunarlight-dom"):
            self.assertIn(f"::notice::vectors-waived: {crate} has no vectors, so its waiver covers nothing", run.stdout)
        ran = (self.bin / "ran").read_text().splitlines()
        self.assertEqual([line.split()[2] for line in ran], ["lunarlight-config"])

    def test_a_crate_past_what_the_tier_takes_is_named_and_not_run(self):
        # 40 and 3 for its build are taken, 20 and 3 more are past 60, and 10
        # and 3 still fit after it.
        for crate, count in [("lunarlight-config", 40), ("lunarlight-large", 20), ("lunarlight-small", 10)]:
            self.write(f"crates/{crate}/tests/vectors.rs", "")
            (self.bin / f"list-{crate}").write_text("".join(f"src/lib.rs:{line}:1: x\n" for line in range(count)))
        run = self.waived("lunarlight-config", "lunarlight-large", "lunarlight-small")
        self.assertEqual(run.returncode, 0, run.stderr)
        ran = (self.bin / "ran").read_text()
        self.assertEqual([line.split()[2] for line in ran.splitlines()], ["lunarlight-config", "lunarlight-small"])
        self.assertIn("::warning::vectors-waived: lunarlight-large's waiver is not asked: its change has 20 mutants",
                      run.stdout)
        self.assertIn("### Waived and not asked", self.summary.read_text())
        self.assertIn("- lunarlight-large (20 mutants)\n", self.summary.read_text())

    def test_a_crate_whose_mutants_cannot_be_listed_fails(self):
        (self.bin / "refused").write_text("1")
        run = self.waived("lunarlight-config")
        self.assertEqual(run.returncode, 1)
        self.assertIn("::error::vectors-waived: cargo-mutants does not list the mutants of lunarlight-config", run.stdout)

    def test_every_crate_listed_is_asked_though_one_before_it_failed(self):
        run = self.waived("lunarlight-clock", "lunarlight-config")
        self.assertEqual(run.returncode, 1)
        self.assertIn("--package lunarlight-config", (self.bin / "ran").read_text())


if __name__ == "__main__":
    unittest.main()
