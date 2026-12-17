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

    def test_a_line_that_only_starts_with_a_tag_is_prose(self):
        for start in ["<https://example.com> ", "<kbd>Ctrl</kbd> ", "<span>a</span> "]:
            self.assertEqual(paragraphs.paragraphs(start + prose(7)), [(1, 8)], start)

    def test_a_block_of_html_is_passed_over_by_commonmark(self):
        self.assertEqual(paragraphs.paragraphs("<div class=\"a\">\n" + prose(9)), [])
        self.assertEqual(paragraphs.paragraphs("</details>\n" + prose(9)), [])
        self.assertEqual(paragraphs.paragraphs("<kbd>\n" + prose(9)), [])
        self.assertEqual(paragraphs.paragraphs("   <p/>\n" + prose(9)), [])
        self.assertEqual(paragraphs.paragraphs("<!--\n" + prose(3) + "\n" + prose(3) + "-->\n"), [])
        self.assertEqual(paragraphs.paragraphs("<pre>\n" + prose(3) + "\n" + prose(3) + "</PRE>\n"), [])
        for start, end in [("<?a", "?>"), ("<!DOCTYPE", ">"), ("<![CDATA[", "]]>")]:
            self.assertEqual(paragraphs.paragraphs(start + "\n\n" + prose(9) + end + "\n"), [], start)

    def test_a_comment_on_its_line_ends_there(self):
        self.assertEqual(paragraphs.paragraphs("<!-- a -->\n" + prose(7)), [(2, 7)])
        self.assertEqual(paragraphs.paragraphs("<!-- a\n-->\n" + prose(7)), [(3, 7)])

    def test_a_block_of_html_under_a_paragraph_ends_it_where_commonmark_says(self):
        self.assertEqual(paragraphs.paragraphs(prose(2) + "<div>\n" + prose(9)), [(1, 2)])
        self.assertEqual(paragraphs.paragraphs(prose(2) + "<!--\n\n" + prose(9) + "-->\n"), [(1, 2)])
        self.assertEqual(paragraphs.paragraphs(prose(2) + "<kbd>\n" + prose(1)), [(1, 4)])

    def test_a_fence_in_a_quote_is_passed_over(self):
        self.assertEqual(paragraphs.paragraphs("> ```\n" + "> " + "\n> ".join([LINE] * 9) + "\n> ```\n"), [])
        self.assertEqual(paragraphs.paragraphs("> > ~~~\n" + "> > " + "\n> > ".join([LINE] * 9) + "\n"), [])

    def test_a_quote_that_ends_ends_its_fence(self):
        self.assertEqual(paragraphs.paragraphs("> ```\n> a\n\n" + prose(7)), [(4, 7)])

    def test_a_fence_closes_on_its_character_and_at_least_its_length(self):
        inner = "```rust\n" + prose(3) + "```\n"
        self.assertEqual(paragraphs.paragraphs("````\n" + inner + prose(3) + "````\n" + prose(1)), [(11, 1)])
        self.assertEqual(paragraphs.paragraphs("```\n~~~\n" + prose(9) + "`````\n" + prose(1)), [(13, 1)])
        self.assertEqual(paragraphs.paragraphs("```\n``` a\n" + prose(9) + "```\n"), [])

    def test_inline_code_of_three_backticks_is_no_fence(self):
        self.assertEqual(paragraphs.paragraphs("```a``` " + prose(7)), [(1, 8)])

    def test_front_matter_is_passed_over(self):
        self.assertEqual(paragraphs.paragraphs("---\nname: a\n---\n\n" + prose(1)), [(5, 1)])


class TheRepository(unittest.TestCase):
    def test_the_left_out_paths(self):
        for path in ["vectors/redact/case.json", "vectors/redact/a.md/b.json", "a/fixtures/b.md",
                     "examples/ci/a.md", ".docs/todo/a.md", "LICENSE.md", "CODE_OF_CONDUCT.md"]:
            self.assertTrue(paragraphs.LEFT_OUT.search(path), path)
        for path in ["README.md", "vectors/README.md", "vectors/redact/README.md",
                     "vectors/mail/conversation/CRATE-ONLY.md", ".docs/spec/l0.md"]:
            self.assertFalse(paragraphs.LEFT_OUT.search(path), path)


if __name__ == "__main__":
    unittest.main()
