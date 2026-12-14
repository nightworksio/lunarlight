"""The names git tracks, which every platform must be able to check out:
python3 -m unittest discover .github/scripts

Windows refuses to write a file whose name it keeps for a device, CON, PRN,
AUX, NUL, COM1 to COM9 and LPT1 to LPT9, in any case and with any
extension after it (`nul.json` is NUL), a name holding one of `<>:"|?*`, a
backslash, which it reads as a separator, or a control character, and a
name that ends in a dot or a space, which it drops. A checkout on Windows
fails on the first such path, so the wheels built there fail before a line
of them is built. Every segment of every tracked path is held to that
here, so a vector named after what it holds cannot take a device's name."""
import pathlib
import re
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]

DEVICES = {"con", "prn", "aux", "nul"} | {f"{port}{n}" for port in ("com", "lpt") for n in range(1, 10)}
FORBIDDEN = re.compile(r'[<>:"|?*\\\x00-\x1f]')


def tracked() -> list[str]:
    """Each path git tracks."""
    listed = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout
    return [path for path in listed.decode().split("\0") if path]


def refused(segment: str) -> str | None:
    """Why Windows refuses `segment` as a file's or directory's name, or
    None where it takes it. A device's name is matched on what comes before
    the first dot, with the spaces before that dot left out, as Windows
    matches it."""
    if segment.split(".", 1)[0].rstrip(" ").lower() in DEVICES:
        return "a device's name"
    if FORBIDDEN.search(segment):
        return "a character Windows refuses in a name"
    if segment.endswith((".", " ")):
        return "a dot or a space at its end"
    return None


class Paths(unittest.TestCase):
    def test_refused_names_what_windows_refuses(self):
        for segment in ("nul", "NUL", "nul.json", "Nul.tar.gz", "nul .json", "con", "PRN.txt", "aux",
                        "com1", "COM9.log", "lpt1", "lpt9.json", "a<b", "a>b", "a:b", 'a"b', "a|b", "a?b",
                        "a*b", "a\\b", "a\tb", "name.", "name "):
            with self.subTest(segment=segment):
                self.assertIsNotNone(refused(segment))

    def test_refused_takes_what_windows_takes(self):
        for segment in ("nul-byte.json", "null.json", "a-nul.json", "console", "auxiliary.rs", "com0", "com10",
                        "lpt", "com", "connect.json", ".github", ".nul", "a.b.c", "name with spaces.md"):
            with self.subTest(segment=segment):
                self.assertIsNone(refused(segment))

    def test_every_tracked_path_checks_out_on_windows(self):
        held = [f"{path}: {why}" for path in tracked() for segment in path.split("/")
                if (why := refused(segment)) is not None]
        self.assertEqual(held, [], "Windows cannot check these out; rename each segment named")


if __name__ == "__main__":
    unittest.main()
