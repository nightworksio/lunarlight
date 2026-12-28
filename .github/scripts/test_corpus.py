"""corpus.sh fetches the inputs of the targets it is asked for from each
shard's newest corpora a run on main kept, merges them, and fails nothing
where one cannot be had:
python3 -m unittest discover .github/scripts

`gh` is a stand-in here that answers from files, and the script runs in a
copy of its place in a repository."""
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".github/scripts/corpus.sh"
# Answers `gh api <path> [--jq <filter>]` from $ANSWERS/<name>: a listing is
# filtered by the real jq, a zip is written as it is, and a missing file is
# a failed call.
GH = """#!/usr/bin/env bash
path="$2"
case "$path" in
  *artifacts\\?name=*) name="${path#*name=}"; name="${name%%&*}"
    [[ -f "$ANSWERS/$name.json" ]] || exit 1
    jq -r "$4" "$ANSWERS/$name.json" ;;
  */zip) id="${path%/zip}"; id="${id##*/}"
    [[ -f "$ANSWERS/$id.zip" ]] || exit 1
    cat "$ANSWERS/$id.zip" ;;
esac
"""


def artifact(number: int, branch: str = "main", expired: bool = False, fork: bool = False) -> dict:
    return {"id": number, "expired": expired,
            "workflow_run": {"head_branch": branch, "repository_id": 1, "head_repository_id": 2 if fork else 1}}


@unittest.skipUnless(shutil.which("jq") and shutil.which("unzip"), "jq and unzip read the answers")
class Corpus(unittest.TestCase):
    def setUp(self):
        self.place = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.place)
        (self.place / "repo/.github/scripts").mkdir(parents=True)
        shutil.copy(SCRIPT, self.place / "repo/.github/scripts/corpus.sh")
        (self.place / "bin").mkdir()
        (self.place / "bin/gh").write_text(GH)
        (self.place / "bin/gh").chmod(0o755)
        self.answers = self.place / "answers"
        self.answers.mkdir()

    def listed(self, shard: int, *artifacts: dict):
        (self.answers / f"fuzz-corpus-{shard}.json").write_text(json.dumps({"artifacts": list(artifacts)}))

    def kept(self, number: int, files: dict[str, str]):
        with zipfile.ZipFile(self.answers / f"{number}.zip", "w") as archive:
            for name, text in files.items():
                archive.writestr(name, text)

    def run_it(self, shards: str = "2", targets: str = "xml_parse\nyaml_edit\n") -> subprocess.CompletedProcess:
        environment = {**os.environ, "PATH": f"{self.place / 'bin'}:{os.environ['PATH']}",
                       "ANSWERS": str(self.answers), "GITHUB_REPOSITORY": "owner/name", "GH_TOKEN": "none"}
        return subprocess.run(["bash", str(self.place / "repo/.github/scripts/corpus.sh"), shards],
                              input=targets, capture_output=True, text=True, env=environment, check=False)

    def corpus(self) -> dict[str, str]:
        root = self.place / "repo/fuzz/corpus"
        return {str(file.relative_to(root)): file.read_text() for file in sorted(root.rglob("*")) if file.is_file()}

    def test_the_shards_newest_corpora_are_merged(self):
        self.listed(0, artifact(7), artifact(3), artifact(2))
        self.listed(1, artifact(8))
        self.listed(2)
        self.kept(7, {"xml_parse/aa": "one", "yaml_edit/bb": "two"})
        self.kept(3, {"xml_parse/moved": "the night before"})
        self.kept(2, {"xml_parse/old": "older"})
        self.kept(8, {"yaml_edit/bb": "two", "yaml_edit/cc": "three"})
        run = self.run_it()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.corpus(), {"xml_parse/aa": "one", "yaml_edit/bb": "two", "yaml_edit/cc": "three",
                                         "xml_parse/moved": "the night before"})
        self.assertNotIn("::warning::", run.stdout)
        self.assertIn("corpus: 4 inputs to start from", run.stdout)

    def test_only_the_targets_asked_for_are_unpacked(self):
        self.listed(0, artifact(7))
        self.listed(1, artifact(8))
        self.listed(2)
        self.kept(7, {"xml_parse/aa": "one", "xml_parse_more/bb": "another's"})
        self.kept(8, {"yaml_edit/cc": "three"})
        run = self.run_it(targets="xml_parse\n")
        self.assertEqual(self.corpus(), {"xml_parse/aa": "one"})
        # An artifact with none of them is no failure.
        self.assertNotIn("::warning::", run.stdout)
        run = self.run_it(targets="\n")
        self.assertEqual((run.returncode, run.stdout), (0, "corpus: no target was named, so nothing is fetched\n"))

    def test_fewer_shards_than_the_nights_before_lose_no_input(self):
        for shard, name in enumerate(["aa", "bb", "cc", "dd"]):
            self.listed(shard, artifact(shard + 4))
            self.kept(shard + 4, {f"xml_parse/{name}": name})
        self.listed(4)
        run = self.run_it("2")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(sorted(self.corpus()), [f"xml_parse/{name}" for name in ("aa", "bb", "cc", "dd")])

    def test_only_what_a_run_of_this_repository_on_main_kept_is_taken(self):
        self.listed(0, artifact(9, branch="feature"), artifact(8, fork=True), artifact(7, expired=True), artifact(6))
        for number in (9, 8, 7):
            self.kept(number, {"xml_parse/planted": "no"})
        self.kept(6, {"xml_parse/aa": "one"})
        self.listed(1)
        run = self.run_it()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.corpus(), {"xml_parse/aa": "one"})
        self.assertIn("corpus: no night has kept shard 1's inputs", run.stdout)

    def test_a_corpus_that_cannot_be_had_fails_nothing(self):
        # Shard 0 cannot be listed, and shard 1's artifact cannot be fetched.
        self.listed(1, artifact(5))
        run = self.run_it()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.corpus(), {})
        self.assertIn("::warning::corpus: shard 0's artifacts could not be listed", run.stdout)
        self.assertIn("::warning::corpus: shard 1's artifact 5 could not be fetched", run.stdout)
        self.assertIn("corpus: 0 inputs to start from", run.stdout)

    def test_an_entry_that_names_a_place_outside_the_corpus_is_not_written_there(self):
        self.listed(0, artifact(4))
        self.kept(4, {"../../escaped": "no", "xml_parse/aa": "one"})
        self.run_it("1")
        self.assertFalse((self.place / "repo/escaped").exists())
        self.assertFalse((self.place / "escaped").exists())


class Workflow(unittest.TestCase):
    def test_every_shard_a_night_uploads_is_one_a_run_fetches(self):
        workflow = (ROOT / ".github/workflows/fuzz.yml").read_text()
        shards = len(re.search(r"shard: \[([0-9, ]+)\]", workflow).group(1).split(","))
        self.assertIn("          name: fuzz-corpus-${{ matrix.shard }}\n          path: fuzz/corpus\n", workflow)
        self.assertIn('          .github/scripts/fuzz.sh --shard "${SHARD}/${SHARDS}" --list '
                      '| .github/scripts/corpus.sh "$SHARDS"\n', workflow)
        self.assertIn('          .github/scripts/fuzz.sh ${since[@]+"${since[@]}"} --list '
                      f"| .github/scripts/corpus.sh {shards}\n", workflow)
        self.assertEqual(workflow.count("actions: read"), 2)
        self.assertNotIn("actions/cache", workflow.replace("actions/rust-cache", ""))


if __name__ == "__main__":
    unittest.main()
