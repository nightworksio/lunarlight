"""line-cap.sh's answer over a repository made for the test:
python3 -m unittest discover .github/scripts"""
import pathlib
import shutil
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "line-cap.sh"


class LineCap(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        self.script = self.root / ".github/scripts/line-cap.sh"
        self.script.parent.mkdir(parents=True)
        shutil.copy(SCRIPT, self.script)

    def cap(self, files: dict[str, int]) -> tuple[int, list[str]]:
        for name, lines in files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("x\n" * lines)
        subprocess.run(["git", "add", "."], cwd=self.root, check=True)
        run = subprocess.run([str(self.script)], capture_output=True, text=True, check=False)
        return run.returncode, sorted(run.stdout.splitlines())

    def test_files_within_the_cap_pass(self):
        self.assertEqual(self.cap({"a.rs": 1000, "empty.md": 0}), (0, []))

    def test_each_file_over_the_cap_is_named_whatever_its_name_holds(self):
        names = ["a.rs", "with space.md", "key=value.md", "deep/b.ts"]
        said = [f"::error file={name}::{name} has 1002 lines; the cap is 1000" for name in names]
        self.assertEqual(self.cap({"fine.rs": 3} | {name: 1002 for name in names}), (1, sorted(said)))

    def test_what_a_tool_writes_is_not_counted(self):
        self.assertEqual(self.cap({"Cargo.lock": 2000, "vectors/glob/a.json": 2000, "logo.svg": 2000,
                                   "crates/x/tables.json": 2000, "crates/x/data/a.txt": 2000}), (0, []))


if __name__ == "__main__":
    unittest.main()
