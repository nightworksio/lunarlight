"""The modes of the shell scripts git tracks: python3 -m unittest discover .github/scripts

A step that runs a script by its path, as `.github/scripts/release.sh ext`
does, fails with "Permission denied" where git holds the script without
its executable bit, and a script that only a nightly job runs fails there
first. So every tracked `.sh` file that starts with `#!` is executable,
and one that is only ever sourced, such as bindings/php/toolchain.sh,
starts with no `#!`."""
import pathlib
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]


def tracked() -> list[tuple[str, str]]:
    """Each file git tracks, with the mode it holds the file at."""
    listed = subprocess.run(["git", "ls-files", "-s", "-z"], cwd=ROOT, capture_output=True, check=True).stdout
    found = []
    for entry in listed.decode().split("\0"):
        if entry:
            meta, path = entry.split("\t", 1)
            found.append((meta.split()[0], path))
    return found


def starts_with_shebang(path: pathlib.Path) -> bool:
    try:
        with path.open("rb") as file:
            return file.read(2) == b"#!"
    except OSError:
        return False


class Modes(unittest.TestCase):
    def test_every_script_with_a_shebang_is_executable(self):
        held = [path for mode, path in tracked()
                if path.endswith(".sh") and mode == "100644" and starts_with_shebang(ROOT / path)]
        self.assertEqual(held, [], "git holds these without their executable bit; `git update-index --chmod=+x` them")


if __name__ == "__main__":
    unittest.main()
