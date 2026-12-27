"""The data every tool leaves out alike: each component's vectors, which are
hostile on purpose, every fixtures directory, which holds what a test is
handed as it was published, and the projects in examples/ci that kit.yml
holds the kit to, whose twins break its rules on purpose. gitleaks, typos,
SonarCloud, markdownlint, the line cap, the paragraph cap and CodeQL each
leave out exactly that set, written in its own form:
python3 -m unittest discover .github/scripts"""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
TQ = "'" * 3


def read(path: str) -> str:
    return (ROOT / path).read_text()


def named(path: str, pattern: str) -> bool:
    """Whether `pattern`, as SonarCloud reads one, names `path`: `**/` is any
    directories or none, `**` all below, and `*` a part of one name."""
    parts = {"**/": "(?:.*/)?", "**": ".*", "*": "[^/]*"}
    return re.fullmatch("".join(parts.get(part, re.escape(part)) for part in re.split(r"(\*\*/|\*\*|\*)", pattern)),
                        path) is not None


class OneSet(unittest.TestCase):
    def test_gitleaks_allows_the_set(self):
        self.assertIn(f"paths = [{TQ}^vectors/[^/]+/{TQ}, {TQ}(^|/)fixtures/{TQ}, {TQ}^examples/ci/{TQ}]",
                      read(".gitleaks.toml"))

    def test_typos_leaves_out_the_set(self):
        excluded = re.findall(r'^\s+"([^"]+)",', read("typos.toml"), re.M)
        self.assertIn("vectors/*/", excluded)
        self.assertIn("**/fixtures/", excluded)
        self.assertIn("examples/ci/", excluded)

    def test_sonarcloud_leaves_out_the_set(self):
        exclusions = re.search(r"^sonar\.exclusions=(.*)$", read(".sonarcloud.properties"), re.M).group(1).split(",")
        self.assertEqual(exclusions[:3], ["vectors/*/**", "**/fixtures/**", "examples/ci/**"])
        self.assertFalse([entry for entry in exclusions[3:]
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
        self.assertEqual(self.PROPERTIES["exclusions"].split(",")[3:], self.TESTS)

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
