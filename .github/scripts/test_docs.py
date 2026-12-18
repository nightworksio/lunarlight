"""The docs' links resolve and their examples are run code (docs.py):
python3 -m unittest discover .github/scripts"""
import importlib.util
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("docs", HERE / "docs.py")
docs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(docs)

DOCTEST = """//! What it does.
//!
//! ```
//! use acme::Thing;
//!
//! let thing = Thing::new();
//! # let hidden = 1;
//! assert_eq!(thing.answer(), 42);
//! # Ok::<(), acme::Error>(())
//! ```
pub fn answer() {}
"""


class Repository:
    """A repository of a few files, in a directory of its own."""

    def __init__(self, files: dict[str, str]):
        self.directory = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.directory.name)
        for path, text in files.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)

    def __enter__(self) -> pathlib.Path:
        return self.root

    def __exit__(self, *_):
        self.directory.cleanup()


def found(files: dict[str, str]) -> list[str]:
    with Repository(files) as root:
        return docs.findings(root)


class Links(unittest.TestCase):
    def test_a_link_to_a_file_or_a_directory_that_is_there_holds(self):
        self.assertEqual(found({
            "README.md": "[a](.docs/a.md) ![b](.docs/b.svg) [c](.docs) [d][d]\n\n[d]: .docs/a.md\n",
            ".docs/a.md": "# A\n\n[up](../README.md) <img src=\"b.svg\"> [web](https://example.com)\n",
            ".docs/b.svg": "<svg/>",
        }), [])

    def test_a_link_to_nothing_is_found(self):
        self.assertEqual(found({"README.md": "# R\n\nSee [the guide](.docs/guide.md).\n"}),
                         ["README.md:3: .docs/guide.md names no file or directory"])

    def test_html_and_a_srcset_are_read(self):
        self.assertEqual(found({"README.md": '<a href="gone.md">x</a>\n<source srcset="a.svg">\n'}), [
            "README.md:1: gone.md names no file or directory",
            "README.md:2: a.svg names no file or directory",
        ])

    def test_a_link_that_leaves_the_repository_is_found(self):
        self.assertEqual(found({"README.md": "[out](../elsewhere.md)\n"}),
                         ["README.md:1: ../elsewhere.md leaves the repository"])

    def test_code_holds_no_links(self):
        self.assertEqual(found({"README.md": "```md\n[a](gone.md)\n```\n\nA `[b](gone.md)` and ``[c](\ngone.md)``.\n"}),
                         [])

    def test_an_anchor_is_a_heading_of_the_page_it_names(self):
        page = "# Top\n\n## The `x` crate\n\n## Again\n\n## Again\n\n<a id=\"here\"></a>\n"
        links = "[a](.docs/p.md#the-x-crate) [b](.docs/p.md#again-1) [c](.docs/p.md#here) [d](#local)\n\n# Local\n"
        self.assertEqual(found({"README.md": links, ".docs/p.md": page}), [])

    def test_an_anchor_that_is_no_heading_is_found(self):
        self.assertEqual(found({"README.md": "[a](.docs/p.md#gone)\n", ".docs/p.md": "# There\n"}),
                         ["README.md:1: .docs/p.md#gone names no heading of .docs/p.md"])

    def test_a_heading_is_its_text_as_github_writes_an_anchor(self):
        self.assertEqual(docs.slug("Install: PHP (PIE)"), "install-php-pie")
        self.assertEqual(docs.slug('<img alt="" src="a.svg"> Why it'), "why-it")
        self.assertEqual(docs.slug("[Moth](moth.md) and `App::new`"), "moth-and-appnew")


class Examples(unittest.TestCase):
    def test_an_example_quoted_from_a_doctest_holds(self):
        page = ("<!-- from: crates/acme/src/lib.rs -->\n\n```rust\nuse acme::Thing;\n\n"
                "let thing = Thing::new();\nassert_eq!(thing.answer(), 42);\n```\n")
        self.assertEqual(found({".docs/components/acme.md": page, "crates/acme/src/lib.rs": DOCTEST}), [])

    def test_a_comment_in_rust_code_is_quoted_as_it_is_written(self):
        source = "/// A helper.\nfn helper() {}\n"
        page = "<!-- from: a.rs -->\n```rust\n/// A helper.\nfn helper() {}\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page, "a.rs": source}), [])

    def test_indentation_is_not_compared(self):
        source = "class T {\n    public function test(): void {\n        $a = new A();\n        $a->go();\n    }\n}\n"
        page = "<!-- from: tests/T.php -->\n```php\n$a = new A();\n$a->go();\n```\n"
        self.assertEqual(found({".docs/start/php.md": page, "tests/T.php": source}), [])

    def test_an_example_that_drifted_is_found(self):
        page = "<!-- from: crates/acme/src/lib.rs -->\n```rust\nlet thing = Thing::old();\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page, "crates/acme/src/lib.rs": DOCTEST}),
                         [".docs/moth/a.md:2: the example is not a run of the lines of crates/acme/src/lib.rs"])

    def test_lines_that_are_not_a_run_are_found(self):
        page = "<!-- from: crates/acme/src/lib.rs -->\n```rust\nuse acme::Thing;\nassert_eq!(thing.answer(), 42);\n```\n"
        self.assertEqual(len(found({".docs/moth/a.md": page, "crates/acme/src/lib.rs": DOCTEST})), 1)

    def test_a_marker_that_names_no_file_is_found(self):
        page = "<!-- from: crates/gone.rs -->\n```rust\nlet a = 1;\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page}), [".docs/moth/a.md:2: crates/gone.rs is no file"])

    def test_an_example_without_a_marker_is_found_where_usage_is_taught(self):
        page = "# A\n\n```ts\nconst a = 1;\n```\n\n```bash\ncargo add acme\n```\n"
        self.assertEqual(found({"README.md": page, ".docs/components/a.md": page, ".docs/spec/a.md": page}), [
            "README.md:3: a ts example names no file it is taken from",
            ".docs/components/a.md:3: a ts example names no file it is taken from",
        ])

    def test_a_marker_holds_only_the_block_after_it(self):
        page = "<!-- from: a.rs -->\n\nSome prose.\n\n```rust\nlet a = 1;\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page, "a.rs": "let a = 1;\n"}),
                         [".docs/moth/a.md:5: a rust example names no file it is taken from"])


class TheRepository(unittest.TestCase):
    def test_every_link_resolves_and_every_example_is_run_code(self):
        self.assertEqual(docs.findings(), [])


if __name__ == "__main__":
    unittest.main()
