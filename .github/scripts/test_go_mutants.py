"""The files each shard of the Go module's mutants takes (go.sh mutants), over
the module's own files and a gremlins that says what it is asked, and the
shards of the Go and the JVM mutants of mutants.yml: python3 -m unittest
discover .github/scripts"""
import math
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
MODULE = "packages/go"
WORKFLOW = (ROOT / ".github/workflows/mutants.yml").read_text()
TOOLS = {"bin/go": 'echo "$PINNED"', "bin/gremlins": '[[ "$1" == --version ]] && echo 1.2.3 || printf "%s\\n" "$@" > "$SAID"',
         ".github/scripts/install-tool.sh": "echo 1.2.3"}
# What gremlins passes over by itself: no test is mutated, and it walks into
# no testdata.
WALKED = re.compile(r"(?!(?:.*/)?testdata/)(?!.*_test\.go$).*\.go")


def shards(language: str) -> int:
    """How many shards mutants.yml runs of the language's mutants."""
    job = re.search(rf"(?ms)^  {language}:\n(.*?)(?=^  \S|\Z)", WORKFLOW).group(1)
    listed = [int(each) for each in re.search(r"(?m)^        shard: \[([0-9, ]+)\]$", job).group(1).split(",")]
    assert listed == list(range(len(listed))), listed
    assert f"    name: {language} ${{{{ matrix.shard }}}}\n" in job
    assert "          SHARD: ${{ matrix.shard }}\n          SHARDS: ${{ strategy.job-total }}\n" in job
    return len(listed)


class Files(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        listed = subprocess.run(["git", "ls-files", "-z", "--", MODULE], cwd=ROOT, capture_output=True, text=True,
                                check=True).stdout.split("\0")
        for name in filter(lambda name: name.endswith((".go", "go.mod", ".gitignore")), listed):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, self.root / name)
        for name, text in TOOLS.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(f"#!/usr/bin/env bash\n{text}\n")
            (self.root / name).chmod(0o755)
        for name in ("go.sh", "steps.sh"):
            shutil.copy2(ROOT / ".github/scripts" / name, self.root / ".github/scripts" / name)
        self.git("init", "-q")
        self.base = self.commit()
        (self.root / MODULE / "internal/native/lunarlight.wasm").write_text("")
        self.pinned = re.search(r"(?m)^toolchain (\S+)$", (self.root / MODULE / "go.mod").read_text()).group(1)
        self.every = [name.removeprefix(f"{MODULE}/") for name in listed if name.endswith(".go")]
        self.mutated = sorted(name for name in self.every
                              if WALKED.fullmatch(name) and not name.startswith("internal/vectors/"))

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false",
                               *arguments], cwd=self.root, capture_output=True, text=True, check=True).stdout.strip()

    def commit(self) -> str:
        self.git("add", "-A")
        self.git("commit", "-qm", "x")
        return self.git("rev-parse", "HEAD")

    def taken(self, shard: int, count: int, base: str = "") -> list[str] | None:
        """The files gremlins mutates in the shard, or None where it is not run."""
        said = self.root / "said"
        said.unlink(missing_ok=True)
        run = subprocess.run([str(self.root / ".github/scripts/go.sh"), "mutants"], capture_output=True, text=True,
                             check=False, env={**os.environ, "SHARD": str(shard), "SHARDS": str(count), "BASE": base,
                                               "SAID": str(said), "PINNED": self.pinned,
                                               "PATH": f"{self.root}/bin:{os.environ['PATH']}"})
        self.assertEqual(run.returncode, 0, run.stderr)
        if not said.exists():
            self.assertIn(f"go: shard {shard} of {count} has no file to mutate", run.stdout)
            return None
        words = said.read_text().splitlines()
        # The whole module, so each path is one from its root.
        self.assertEqual((words[0], words[-1]), ("unleash", "."))
        self.assertEqual([words[at + 1] for at, word in enumerate(words) if word == "--diff"], [base] if base else [])
        left = [re.compile(words[at + 1]) for at, word in enumerate(words) if word == "--exclude-files"]
        # A flag of a list: gremlins would cut one at a comma.
        self.assertFalse(any("," in rule.pattern for rule in left))
        return [name for name in self.every if WALKED.fullmatch(name) and (self.root / MODULE / name).exists()
                and not any(rule.search(name) for rule in left)]

    def dealt(self, count: int, base: str = "") -> list[list[str]]:
        return [self.taken(shard, count, base) or [] for shard in range(count)]

    def test_each_file_of_the_module_is_one_shard_s(self):
        self.assertIn("internal/native/frame.go", self.mutated)
        for count in (shards("go"), 1):
            with self.subTest(count=count):
                self.assertEqual(sorted(name for own in self.dealt(count) for name in own), self.mutated)

    def test_each_file_a_change_touches_is_one_shard_s_and_a_package_s_are_dealt_out(self):
        native = [name for name in self.mutated if name.startswith("internal/native/")]
        changed = sorted([*native, "error.go", "secret/secret.go", "secret/withheld.go"])
        for name in [*changed, "error_test.go", "internal/vectors/vectors.go", "testdata/first/main.go"]:
            with (self.root / MODULE / name).open("a") as file:
                file.write("\n// changed\n")
        (self.root / MODULE / "trace/meter.go").unlink()
        self.commit()
        count = shards("go")
        for each in (count, 1):
            with self.subTest(count=each):
                self.assertEqual(sorted(name for own in self.dealt(each, self.base) for name in own), changed)
        self.assertLessEqual(max(sum(name in native for name in own) for own in self.dealt(count, self.base)),
                             math.ceil(len(native) / count))
        # A shard past the change's files runs nothing.
        self.assertIsNone(self.taken(len(changed), len(changed) + 1, self.base))


class Shards(unittest.TestCase):
    def test_each_language_s_jobs_are_as_many_as_they_are_told(self):
        self.assertEqual((shards("go"), shards("jvm")), (12, 8))


if __name__ == "__main__":
    unittest.main()
