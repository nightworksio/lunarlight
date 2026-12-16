"""The paragraph cap over the Markdown (paragraphs.py):
python3 -m unittest discover .github/scripts"""
import importlib.util
import pathlib
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("paragraphs", HERE / "paragraphs.py")
paragraphs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(paragraphs)

LINE = "word " * 15


def prose(count: int) -> str:
    return "\n".join([LINE] * count) + "\n"


class Reading(unittest.TestCase):
    def test_a_paragraph_is_its_lines_from_its_first(self):
        self.assertEqual(paragraphs.paragraphs("# A\n\n" + prose(3) + "\n" + prose(2)), [(3, 3), (7, 2)])

    def test_a_long_line_counts_as_the_lines_it_fills(self):
        self.assertEqual(paragraphs.paragraphs("x" * 161 + "\n"), [(1, 3)])

    def test_a_fence_is_passed_over(self):
        self.assertEqual(paragraphs.paragraphs("```\n" + prose(9) + "```\n"), [])
        self.assertEqual(paragraphs.paragraphs("~~~rust\n" + prose(9) + "~~~\n" + prose(1)), [(12, 1)])

    def test_a_list_and_what_is_indented_under_it_are_passed_over(self):
        self.assertEqual(paragraphs.paragraphs("- a\n" + prose(9)), [])
        self.assertEqual(paragraphs.paragraphs("1. a\n\n    " + "\n    ".join([LINE] * 9) + "\n"), [])

    def test_a_table_html_and_a_definition_are_passed_over(self):
        self.assertEqual(paragraphs.paragraphs("| a |\n|---|\n" + "| b |\n" * 9), [])
        self.assertEqual(paragraphs.paragraphs("<p>\n" + prose(9)), [])
        self.assertEqual(paragraphs.paragraphs("[a]: https://example.com\n"), [])

    def test_a_list_under_a_paragraph_ends_it(self):
        self.assertEqual(paragraphs.paragraphs(prose(2) + "- a\n- b\n"), [(1, 2)])

    def test_a_quote_is_read_as_its_prose(self):
        self.assertEqual(paragraphs.paragraphs("> " + "\n> ".join([LINE] * 7) + "\n"), [(1, 7)])

    def test_front_matter_is_passed_over(self):
        self.assertEqual(paragraphs.paragraphs("---\nname: a\n---\n\n" + prose(1)), [(5, 1)])


class TheRepository(unittest.TestCase):
    def test_the_left_out_paths(self):
        for path in ["vectors/redact/README.md", "a/fixtures/b.md", "examples/ci/a.md", ".docs/todo/a.md",
                     "LICENSE.md", "CODE_OF_CONDUCT.md"]:
            self.assertTrue(paragraphs.LEFT_OUT.search(path), path)
        for path in ["README.md", "vectors/README.md", ".docs/spec/l0.md"]:
            self.assertFalse(paragraphs.LEFT_OUT.search(path), path)


if __name__ == "__main__":
    unittest.main()
