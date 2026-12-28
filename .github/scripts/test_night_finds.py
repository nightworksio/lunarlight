"""night_finds.py's issues, over finds as fuzz.sh keeps them and an API
answered from here: python3 -m unittest discover .github/scripts"""
import base64
import contextlib
import io
import pathlib
import re
import subprocess
import tempfile
import unittest

import night_finds

ROOT = pathlib.Path(__file__).resolve().parents[2]
NAME = "crash-" + "a" * 40
RUN = "https://github.com/acme/app/actions/runs/7"
WORKSPACE = "/home/runner/work/app/app"
LOG = f"""INFO: Running with entropic power schedule
thread '<unnamed>' (7784) panicked at {WORKSPACE}/crates/x/src/lib.rs:152:13:
assertion `left == right` failed: it reads as it did
  left: "@someone #1 [x](https://evil.example) ``` <!-- \\u{{0}}\x1b[1m"
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==7784== ERROR: libFuzzer: deadly signal
SUMMARY: libFuzzer: deadly signal
"""
TITLE = "toml_edit panics at crates/x/src/lib.rs:152:13"


class Fake:
    def __init__(self, titles: tuple[str, ...] = (), label: bool = True):
        self.issues, self.label = [{"title": title} for title in titles], label
        self.written: list[tuple[str, dict]] = []

    def get(self, path: str):
        found = re.fullmatch(r"issues\?labels=night-find&state=open&per_page=100&page=(\d+)", path)
        assert found, path
        first = (int(found.group(1)) - 1) * 100
        return self.issues[first:first + 100]

    def missing(self, path: str) -> bool:
        assert path == "labels/night-find"
        return not self.label

    def call(self, method: str, path: str, sent: dict):
        assert method == "POST"
        self.written.append((path, sent))
        return {"number": len(self.written)}


class Issues(unittest.TestCase):
    def setUp(self):
        self.finds = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))

    def find(self, target: str = "toml_edit", data: bytes = b"\xff$(id)`id`\n", log: str = LOG, again: str = "yes",
             name: str = NAME) -> None:
        place = self.finds / target
        place.mkdir()
        (place / name).write_bytes(data)
        (place / "log").write_text(log)
        (place / "again").write_text(f"{again}\n")

    def report(self, fake: Fake) -> tuple[int, str]:
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            return night_finds.report(fake, self.finds, WORKSPACE, RUN, "c" * 40), said.getvalue()

    def test_a_find_opens_one_issue_with_its_place_its_input_and_its_run(self):
        self.find()
        fake = Fake()
        self.assertEqual(self.report(fake)[0], 0)
        (path, issue), = fake.written
        self.assertEqual((path, issue["title"], issue["labels"]), ("issues", TITLE, ["night-find"]))
        for part in (RUN, "c" * 40, "failed again", base64.b64encode(b"\xff$(id)`id`\n").decode(),
                     f"just fuzz toml_edit fuzz/artifacts/toml_edit/{NAME} -- -timeout=30\n"):
            self.assertIn(part, issue["body"])

    def test_the_label_is_made_where_it_is_missing_and_nothing_where_there_is_no_find(self):
        fake = Fake(label=False)
        self.assertEqual(self.report(fake), (0, "night_finds.py: the night found nothing\n"))
        self.assertEqual(fake.written, [])
        self.find()
        self.report(fake)
        self.assertEqual([path for path, _ in fake.written], ["labels", "issues"])

    def test_a_crash_with_an_open_issue_is_left_alone_and_another_is_not(self):
        self.find()
        fake = Fake(tuple(f"other {at}" for at in range(100)) + (TITLE,))
        self.assertEqual(self.report(fake)[0], 0)
        self.assertEqual(fake.written, [])
        self.find("json_edit")
        self.find("yaml_edit", log=LOG.replace(":152:", ":153:"))
        self.report(fake)
        self.assertEqual([sent["title"] for _, sent in fake.written],
                         ["json_edit panics at crates/x/src/lib.rs:152:13", "yaml_edit panics at crates/x/src/lib.rs:153:13"])

    def test_nothing_of_an_input_or_of_what_was_said_is_read_as_markup(self):
        self.find()
        fake = Fake()
        self.report(fake)
        text = fake.written[0][1]["body"]
        self.assertEqual(text.count("```"), 4)
        outside = re.sub(r"(?ms)^```\w+\n.*?^```$", "", text)
        for part in ("@", "evil", "#1", "<!--", "$(id)", "\x1b"):
            self.assertNotIn(part, outside)
        shown = re.search(r"(?ms)^```text\n(.*?)^```$", text).group(1)
        self.assertIn("it reads as it did", shown)
        self.assertRegex(shown, r"\A[\n -_a-~]*\Z")
        self.assertNotIn("RUST_BACKTRACE", shown)

    def test_the_command_writes_the_very_bytes_back(self):
        data = bytes(range(256)) * 5 + b"\nINPUT\n"
        self.find(data=data)
        fake = Fake()
        self.report(fake)
        command = re.search(r"(?ms)^```sh\n(.*?)^```$", fake.written[0][1]["body"]).group(1)
        with tempfile.TemporaryDirectory() as directory:
            subprocess.run(["bash", "-euc", f"just() {{ :; }}\n{command}"], cwd=directory, check=True)
            self.assertEqual((pathlib.Path(directory) / f"fuzz/artifacts/toml_edit/{NAME}").read_bytes(), data)

    def test_a_find_no_issue_can_hold_fails_the_job_after_every_other_has_its_issue(self):
        self.find("a", data=b"x" * 60000)
        self.find("b", name="slow-unit-1")
        self.find("c c")
        self.find("toml_edit")
        fake = Fake()
        status, said = self.report(fake)
        self.assertEqual(status, 1)
        self.assertEqual(said.count("::error::"), 3)
        self.assertEqual([sent["title"] for _, sent in fake.written], [TITLE])

    def test_the_largest_input_libfuzzer_makes_is_held(self):
        self.find(data=b"\xff" * 4096, log=LOG.replace("it reads", "y" * 9000))
        self.assertEqual(self.report(Fake())[0], 0)

    def test_an_input_that_held_the_second_time_is_said_to(self):
        self.find(again="no")
        fake = Fake()
        self.report(fake)
        self.assertIn("The input held when it was run a second time", fake.written[0][1]["body"])


class Crash(unittest.TestCase):
    def test_a_crash_is_named_by_the_first_place_its_log_names(self):
        for log, named in [
                (LOG, f"panics at {WORKSPACE}/crates/x/src/lib.rs:152:13"),
                ("SUMMARY: AddressSanitizer: heap-buffer-overflow /a/b.rs:3:4 in b::c\n",
                 "ends with AddressSanitizer's heap-buffer-overflow at /a/b.rs:3:4"),
                ("SUMMARY: AddressSanitizer: SEGV (/a/bin+0x12)\n", "ends with AddressSanitizer's SEGV"),
                ("SUMMARY: libFuzzer: timeout\n", "ends with libFuzzer's timeout"),
                ("SUMMARY: libFuzzer: deadly signal\n", "ends with libFuzzer's deadly signal"),
                ("panicked at @someone:1:2:\n", "fails in a way its log does not name"),
                ("", "fails in a way its log does not name")]:
            with self.subTest(log=log):
                self.assertEqual(night_finds.crash(log), named)


class Workflow(unittest.TestCase):
    TEXT = (ROOT / ".github/workflows/fuzz.yml").read_text()

    def test_one_job_may_write_an_issue_and_it_runs_after_every_shard_on_main_alone(self):
        self.assertEqual(self.TEXT.count("issues: write"), 1)
        job = self.TEXT.split("\n  finds:\n", 1)[1].split("\n  changed:\n", 1)[0]
        self.assertIn("    permissions:\n      contents: read\n      issues: write\n    steps:\n", job)
        self.assertIn("    needs: fuzz\n    if: ${{ !cancelled() && github.event_name != 'push' "
                      "&& github.event_name != 'pull_request' && github.ref == 'refs/heads/main' }}\n", job)
        self.assertNotIn("cargo", job)

    def test_only_a_night_on_main_leaves_a_find_to_an_issue(self):
        self.assertIn("FINDS: ${{ github.ref == 'refs/heads/main' && 'fuzz/finds' || '' }}\n", self.TEXT)
        self.assertEqual(self.TEXT.count("--finds"), 1)
        self.assertNotIn("--finds", self.TEXT.split("\n  changed:\n", 1)[1])
        self.assertIn("          name: fuzz-finds-${{ matrix.shard }}\n          path: fuzz/finds\n", self.TEXT)
        self.assertIn("          pattern: fuzz-finds-*\n          merge-multiple: true\n", self.TEXT)


if __name__ == "__main__":
    unittest.main()
