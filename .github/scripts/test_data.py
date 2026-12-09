"""The data every tool leaves out alike: each component's vectors, which are
hostile on purpose, and every fixtures directory, which holds what a test is
handed as it was published. gitleaks, typos, SonarCloud, markdownlint and the
line cap each leave out exactly that set, written in its own form:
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
        self.assertIn(f"paths = [{TQ}^vectors/[^/]+/{TQ}, {TQ}(^|/)fixtures/{TQ}]", read(".gitleaks.toml"))

    def test_typos_leaves_out_the_set(self):
        excluded = re.findall(r'^\s+"([^"]+)",', read("typos.toml"), re.M)
        self.assertIn("vectors/*/", excluded)
        self.assertIn("**/fixtures/", excluded)

    def test_sonarcloud_leaves_out_the_set(self):
        exclusions = re.search(r"^sonar\.exclusions=(.*)$", read(".sonarcloud.properties"), re.M).group(1).split(",")
        self.assertEqual(exclusions[:2], ["vectors/*/**", "**/fixtures/**"])
        self.assertFalse([entry for entry in exclusions[2:] if "fixtures" in entry or entry.startswith("vectors")])

    def test_markdownlint_leaves_out_the_set_in_ci_and_the_justfile(self):
        self.assertIn("'!vectors/*/**' '!**/fixtures/**'", read("justfile"))
        self.assertIn("            !vectors/*/**\n            !**/fixtures/**\n", read(".github/workflows/ci.yml"))

    def test_the_line_cap_leaves_out_the_set(self):
        self.assertIn("    vectors/*/* | */fixtures/*) continue ;;", read(".github/scripts/line-cap.sh"))


if __name__ == "__main__":
    unittest.main()
