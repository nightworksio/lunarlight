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
        ]
        tests = [
            "crates/lunarlight-gateway/src/discord/tests.rs",
            "crates/lunarlight-redact/src/tests.rs",
            "crates/lunarlight-redact/src/fields/tests/fields.rs",
            "crates/lunarlight-gateway/tests/vectors.rs",
            "vectors/gateway/discord/a.json",
            "packages/ts/gateway/src/discord.ts",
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


if __name__ == "__main__":
    unittest.main()
