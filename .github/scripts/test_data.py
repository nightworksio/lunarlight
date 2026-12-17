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


if __name__ == "__main__":
    unittest.main()
