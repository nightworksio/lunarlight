"""The waivers vectors-touched.sh reads from commit messages:
python3 -m unittest discover .github/scripts

A waiver names the components it covers, and covers no other; a line of
another form waives nothing, and is reported rather than passed over."""
import pathlib
import subprocess
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "vectors-touched.sh"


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


if __name__ == "__main__":
    unittest.main()
