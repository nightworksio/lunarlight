"""Every `curl` of the scripts CI runs: python3 -m unittest discover .github/scripts

A download is held to HTTPS and TLS 1.2 by curl itself, so a redirect to
`http://` is refused before anything is written, whatever hash the script
checks after."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]

# `curl` where it is run: at a line's start, or after a pipe, a `$(` or an
# `=`, and followed by an option or a URL. `needed curl tar` names it.
CALL = re.compile(r"(?:^|[|(=;&])\s*(curl)\s+(?=-|\"|')", re.MULTILINE)


def calls(text: str) -> list[str]:
    """Each `curl` command of `text`, its continued lines joined."""
    joined = re.sub(r"\s*\\\n\s*", " ", text)
    return [joined[found.start(1):joined.find("\n", found.start(1))] for found in CALL.finditer(joined)]


def unheld(command: str) -> list[str]:
    """The options `command` lacks of the two that keep it on HTTPS."""
    return [option for option in ("--proto '=https'", "--tlsv1.2") if option not in command]


class Downloads(unittest.TestCase):
    def test_a_call_with_no_protocol_floor_is_found(self):
        self.assertEqual(unheld('curl --fail --location --output "$a" "$url"'), ["--proto '=https'", "--tlsv1.2"])
        self.assertEqual(unheld("curl --proto '=https' --output a b"), ["--tlsv1.2"])
        self.assertEqual(unheld("curl --proto '=https' --tlsv1.2 b"), [])

    def test_a_continued_call_is_read_whole(self):
        self.assertEqual(calls("x=$(curl --fail \\\n  --proto '=https' u)\nneeded curl tar\n"),
                         ["curl --fail --proto '=https' u)"])

    def test_every_curl_of_the_scripts_keeps_to_https(self):
        scripts = sorted((ROOT / ".github" / "scripts").glob("*.sh"))
        found = [(path.name, command) for path in scripts for command in calls(path.read_text())]
        self.assertTrue(found)
        for name, command in found:
            with self.subTest(script=name, command=command):
                self.assertEqual(unheld(command), [])


if __name__ == "__main__":
    unittest.main()
