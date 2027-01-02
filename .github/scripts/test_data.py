"""The data every tool leaves out alike: each component's vectors, which are
hostile on purpose, every fixtures directory, which holds what a test is
handed as it was published, and the projects in examples/ci that kit.yml
holds the kit to, whose twins break its rules on purpose. gitleaks, typos,
SonarCloud, markdownlint, the line cap, the paragraph cap and CodeQL each
leave out exactly that set, written in its own form:
python3 -m unittest discover .github/scripts"""
import pathlib
import re
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
TQ = "'" * 3

# Each fixtures directory there is, and what it holds. The two scanners,
# gitleaks and SonarCloud, name these and no other, so a key saved to a new
# fixtures directory is read until a reviewed line adds it here.
FIXTURES = {
    "crates/lunarlight-check/tests/fixtures": "a project the command is run over",
    "crates/lunarlight-codegen/tests/fixtures": "the layout Prettier writes",
    "crates/lunarlight-crypto-rustcrypto/fixtures": "published ML-DSA and PKCS #12 cases, named in its README",
    "crates/lunarlight-crypto/fixtures": "the RFCs' example keys, named in its README",
    "crates/lunarlight-doctor/tests/fixtures": "SARIF logs to read back",
    "crates/lunarlight-secret/fixtures": "made-up stores a test reads",
    "crates/lunarlight-shots/tests/fixtures": "notes a test reads",
    "crates/lunarlight-sigstore/tests/fixtures": "Sigstore's published bundles, named in its README",
    "crates/lunarlight-testkit/fixtures": "four of crypto's example keys, held to them by test_crates.py",
    "crates/lunarlight-testkit/tests/fixtures": "files the test harness reads",
    "crates/lunarlight-tuf/tests/fixtures": "Sigstore's published TUF repository, named in its README",
    "crates/lunarlight-withheld/fixtures": "made-up paths with and without a key",
}


def read(path: str) -> str:
    return (ROOT / path).read_text()


def named(path: str, pattern: str) -> bool:
    """Whether `pattern`, as SonarCloud reads one, names `path`: `**/` is any
    directories or none, `**` all below, and `*` a part of one name."""
    parts = {"**/": "(?:.*/)?", "**": ".*", "*": "[^/]*"}
    return re.fullmatch("".join(parts.get(part, re.escape(part)) for part in re.split(r"(\*\*/|\*\*|\*)", pattern)),
                        path) is not None


class OneSet(unittest.TestCase):
    def test_the_fixtures_directories_are_those_named(self):
        tracked = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout
        found = {match.group(1) for path in tracked.decode().split("\0")
                 if (match := re.match(r"^(.*?(?:^|/)fixtures)/", path))}
        self.assertEqual(found, set(FIXTURES))

    def test_gitleaks_turns_off_only_the_generic_rules_over_the_set(self):
        config = read(".gitleaks.toml")
        first = config[config.index("[[allowlists]]"):]
        first = first[:first.index("\n\n")]
        self.assertIn('condition = "AND"', first)
        self.assertIn('targetRules = ["generic-api-key", "jwt", "private-key"]', first)
        paths = re.findall(rf"^    {TQ}(.*){TQ},$", first, re.M)
        self.assertEqual(paths, ["^vectors/[^/]+/", *(f"^{path}/" for path in sorted(FIXTURES)), "^examples/ci/"])

    def test_typos_leaves_out_the_set(self):
        excluded = re.findall(r'^\s+"([^"]+)",', read("typos.toml"), re.M)
        self.assertIn("vectors/*/", excluded)
        self.assertIn("**/fixtures/", excluded)
        self.assertIn("examples/ci/", excluded)

    def test_sonarcloud_leaves_out_the_set(self):
        exclusions = re.search(r"^sonar\.exclusions=(.*)$", read(".sonarcloud.properties"), re.M).group(1).split(",")
        named_set = ["vectors/*/**", *(f"{path}/**" for path in sorted(FIXTURES)), "examples/ci/**"]
        self.assertEqual(exclusions[:len(named_set)], named_set)
        self.assertFalse([entry for entry in exclusions[len(named_set):]
                          if "fixtures" in entry or entry.startswith(("vectors", "examples"))])

    def test_markdownlint_leaves_out_the_set_in_ci_and_the_justfile(self):
        self.assertIn("'!vectors/*/**' '!**/fixtures/**' '!examples/ci/**'", read("justfile"))
        self.assertIn("            !vectors/*/**\n            !**/fixtures/**\n            !examples/ci/**\n",
                      read(".github/workflows/ci.yml"))

    def test_the_line_cap_leaves_out_the_set(self):
        self.assertIn("    vectors/*/* | */fixtures/* | examples/ci/*) continue ;;", read(".github/scripts/line-cap.sh"))

    def test_the_paragraph_cap_leaves_out_the_set(self):
        # The vectors' Markdown is their prose, which it reads: each
        # component's README and what its cases are said to be.
        self.assertIn('LEFT_OUT = re.compile(r"^(?:vectors/[^/]+/(?!.*\\.md$)|examples/ci/|',
                      read(".github/scripts/paragraphs.py"))
        self.assertIn('|(?:.*/)?fixtures/)")', read(".github/scripts/paragraphs.py"))

    def test_codeql_leaves_out_the_set(self):
        ignored = re.findall(r'^  - "([^"]+)"$', read(".github/codeql/codeql-config.yml"), re.M)
        for path in ["vectors/**", "**/fixtures/**", "examples/ci/**"]:
            self.assertIn(path, ignored)


class TestCode(unittest.TestCase):
    """What SonarCloud reads as test code, and as nothing else."""

    PROPERTIES = dict(re.findall(r"^sonar\.([a-z.]+)=(.*)$", read(".sonarcloud.properties"), re.M))
    TESTS = PROPERTIES["test.inclusions"].split(",")

    def test_no_test_is_a_source_too(self):
        self.assertEqual(self.PROPERTIES["exclusions"].split(",")[len(FIXTURES) + 2:], self.TESTS)

    def test_each_is_below_a_directory_that_holds_tests(self):
        roots = tuple(f"{root}/" for root in self.PROPERTIES["tests"].split(","))
        self.assertEqual([entry for entry in self.TESTS if not entry.startswith(roots)], [])

    def test_the_tests_of_go_and_python_are_and_their_packages_are_not(self):
        for path, test in [
            ("packages/go/redact/vectors_test.go", True),
            ("packages/go/internal/vectors/vectors.go", True),
            ("packages/go/internal/native/engine.go", False),
            ("packages/python/redact/tests/test_secrets.py", True),
            ("packages/python/testing/lunarlight_testing.py", True),
            ("packages/python/redact/src/lunarlight/redact/__init__.py", False),
        ]:
            with self.subTest(path=path):
                self.assertTrue((ROOT / path).is_file())
                self.assertEqual(any(named(path, entry) for entry in self.TESTS), test)


if __name__ == "__main__":
    unittest.main()
